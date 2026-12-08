//! Running the sing-box executable.

use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};

use crate::config::CoreVersion;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub const ALL: [LogLevel; 5] = [
        LogLevel::Trace,
        LogLevel::Debug,
        LogLevel::Info,
        LogLevel::Warn,
        LogLevel::Error,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }

    fn parse(token: &str) -> Option<Self> {
        Some(match token {
            "TRACE" => LogLevel::Trace,
            "DEBUG" => LogLevel::Debug,
            "INFO" => LogLevel::Info,
            "WARN" | "WARNING" => LogLevel::Warn,
            "ERROR" | "FATAL" | "PANIC" => LogLevel::Error,
            _ => return None,
        })
    }
}

/// One log entry. Thousands are buffered, so it stays small, and cloning
/// one only bumps a reference count.
#[derive(Debug, Clone)]
pub struct LogLine {
    /// Local time of day, in seconds.
    pub time: u32,
    pub level: LogLevel,
    pub message: Arc<str>,
}

/// Longest message kept; sing-box can put whole DNS answers on one line.
const MAX_MESSAGE: usize = 1024;

impl LogLine {
    pub fn new(time: u32, level: LogLevel, message: &str) -> Self {
        let mut end = message.len().min(MAX_MESSAGE);
        while !message.is_char_boundary(end) {
            end -= 1;
        }
        Self {
            time,
            level,
            message: message[..end].into(),
        }
    }

    pub fn app(level: LogLevel, message: impl AsRef<str>) -> Self {
        Self::new(now_clock(), level, message.as_ref())
    }

    /// `HH:MM:SS`.
    pub fn clock(&self) -> String {
        format!(
            "{:02}:{:02}:{:02}",
            self.time / 3600,
            self.time / 60 % 60,
            self.time % 60
        )
    }
}

fn now_clock() -> u32 {
    use chrono::Timelike as _;
    chrono::Local::now().num_seconds_from_midnight()
}

/// `12:00:01` or `12:00:01.123` → seconds since midnight.
fn parse_clock(s: &str) -> Option<u32> {
    let mut it = s.split(':');
    let h: u32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let sec: u32 = it.next()?.split('.').next()?.parse().ok()?;
    (h < 24 && m < 60 && sec < 61).then_some(h * 3600 + m * 60 + sec)
}

/// Parses `+0800 2026-10-26 12:00:00 INFO [123 0ms] router: ...`.
pub fn parse_log_line(raw: &str) -> LogLine {
    let tokens: Vec<&str> = raw.split_whitespace().take(5).collect();
    for (i, t) in tokens.iter().enumerate() {
        if let Some(level) = LogLevel::parse(t.split('[').next().unwrap_or(t)) {
            let time = i
                .checked_sub(1)
                .and_then(|p| parse_clock(tokens[p]))
                .unwrap_or_else(now_clock);
            let idx = raw.find(t).map(|p| p + t.len()).unwrap_or(0);
            let mut message = raw[idx..].trim();
            // Drop the "[connection-id duration]" prefix.
            if message.starts_with('[') {
                if let Some(end) = message.find(']') {
                    message = message[end + 1..].trim();
                }
            }
            return LogLine::new(time, level, message);
        }
    }
    LogLine::app(LogLevel::Info, raw.trim())
}

fn command(core: &Path) -> Command {
    let mut cmd = Command::new(core);
    #[cfg(windows)]
    cmd.creation_flags(crate::sys::CREATE_NO_WINDOW);
    cmd.stdin(Stdio::null());
    cmd
}

pub async fn detect_version_full(core: &Path) -> Result<(CoreVersion, String)> {
    let mut cmd = command(core);
    cmd.arg("version").kill_on_drop(true);
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .context("core version check timed out")?
        .with_context(|| format!("run {}", core.display()))?;
    anyhow::ensure!(
        out.status.success(),
        "{} version exited with {}",
        core.display(),
        out.status
    );
    let text = String::from_utf8_lossy(&out.stdout);
    CoreVersion::parse_full(&text).with_context(|| format!("unrecognized version output: {text}"))
}

pub async fn detect_version(core: &Path) -> Result<CoreVersion> {
    detect_version_full(core).await.map(|(v, _)| v)
}

/// Validates a config; returns the core's error message on failure.
pub async fn check_config(core: &Path, config: &Path, workdir: &Path) -> Result<()> {
    let out = command(core)
        .arg("check")
        .arg("-c")
        .arg(config)
        .arg("-D")
        .arg(workdir)
        .arg("--disable-color")
        .output()
        .await
        .context("run sing-box check")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err
            .lines()
            .map(|l| parse_log_line(l).message)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        bail!(
            "{}",
            if msg.is_empty() {
                "configuration check failed".into()
            } else {
                msg
            }
        );
    }
    Ok(())
}

pub fn spawn_core(core: &Path, config: &Path, workdir: &Path) -> Result<Child> {
    let mut cmd = command(core);
    cmd.arg("run")
        .arg("-c")
        .arg(config)
        .arg("-D")
        .arg(workdir)
        .arg("--disable-color")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // Linux: the kernel kills the core if the app dies (the Windows job
    // object does the same; macOS relies on the stale-pid cleanup).
    #[cfg(target_os = "linux")]
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    cmd.spawn()
        .with_context(|| format!("start {}", core.display()))
}

/// Stops the core. On Unix it gets SIGTERM first, so a TUN core can remove
/// its routes and rules (and a privileged core, which the kernel no longer
/// signals on the app's death, is still asked); SIGKILL follows after 3 s.
pub async fn terminate(child: &mut Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        unsafe {
            libc::kill(pid as i32, libc::SIGTERM);
        }
        if tokio::time::timeout(std::time::Duration::from_secs(3), child.wait())
            .await
            .is_ok()
        {
            return;
        }
    }
    let _ = child.kill().await;
}

/// Forwards each output line of the child to `sink`.
pub fn pipe_lines<R>(reader: R, sink: impl Fn(LogLine) + Send + 'static)
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if !line.trim().is_empty() {
                sink(parse_log_line(&line));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sing_box_lines() {
        let l = parse_log_line(
            "+0800 2026-10-26 12:00:01 INFO [3514528287 0ms] inbound/mixed[mixed-in]: inbound connection to www.google.com:443",
        );
        assert_eq!(l.level, LogLevel::Info);
        assert_eq!(l.clock(), "12:00:01");
        assert_eq!(
            &*l.message,
            "inbound/mixed[mixed-in]: inbound connection to www.google.com:443"
        );
        let l = parse_log_line("FATAL[0000] start service: bind: address already in use");
        assert_eq!(l.level, LogLevel::Error);
        assert_eq!(&*l.message, "start service: bind: address already in use");
        let l = parse_log_line("ERROR router: rule-set not found");
        assert_eq!(l.level, LogLevel::Error);
    }
}
