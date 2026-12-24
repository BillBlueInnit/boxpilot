//! Desktop preference writes and app releases are independent of core reloads.
use crate::preferences::{DesktopSettings, Preferences, UpdateMode};
use crate::update;
use anyhow::{Result, anyhow};
use boxpilot_core::{Engine, Msg, NoticeKind, fetch, model::now_unix, process::LogLevel};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

pub enum DesktopEvent {
    Preferences,
    Update,
    Notice(NoticeKind, Msg),
}

/// The app-update state shown in Settings.
#[derive(Debug, Clone, Default)]
pub struct UpdateInfo {
    pub checking: bool,
    pub installing: bool,
    /// A newer release, once found.
    pub latest: Option<update::Release>,
    /// Version swapped in, waiting for a restart.
    pub installed: Option<String>,
    pub error: Option<String>,
}

pub struct Desktop {
    engine: Arc<Engine>,
    preferences: Mutex<Preferences>,
    info: Mutex<UpdateInfo>,
    events: mpsc::UnboundedSender<DesktopEvent>,
}

impl Desktop {
    pub fn new(
        engine: Arc<Engine>,
        preferences: Preferences,
    ) -> (Arc<Self>, mpsc::UnboundedReceiver<DesktopEvent>) {
        let (events, receiver) = mpsc::unbounded_channel();
        let desktop = Arc::new(Self {
            engine,
            preferences: Mutex::new(preferences),
            info: Mutex::new(UpdateInfo::default()),
            events,
        });
        if let Some(reason) = &desktop.preferences.lock().unwrap().error {
            desktop.notice(
                NoticeKind::Error,
                Msg::new("notice.storage_recovery").arg(reason),
            );
        }
        (desktop, receiver)
    }

    fn emit(&self, event: DesktopEvent) {
        let _ = self.events.send(event);
    }

    fn notice(&self, kind: NoticeKind, msg: Msg) {
        self.emit(DesktopEvent::Notice(kind, msg));
    }

    pub fn settings(&self) -> DesktopSettings {
        self.preferences.lock().unwrap().current.clone()
    }

    pub fn update_settings(&self, edit: impl FnOnce(&mut DesktopSettings)) {
        let result = self.preferences.lock().unwrap().edit(edit);
        match result {
            Ok(true) => self.emit(DesktopEvent::Preferences),
            Ok(false) => (),
            Err(e) => self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            ),
        }
    }

    pub fn reset(&self) -> Result<()> {
        self.preferences.lock().unwrap().reset()
    }

    fn with_info<R>(&self, f: impl FnOnce(&mut UpdateInfo) -> R) -> R {
        f(&mut self.info.lock().unwrap())
    }

    pub fn update_info(&self) -> UpdateInfo {
        self.info.lock().unwrap().clone()
    }

    /// Asks GitHub for the latest release. A manual check also reports
    /// "up to date" and failures.
    pub fn check_for_update(self: &Arc<Self>, manual: bool) {
        if self.engine.is_isolated() {
            return;
        }
        let this = self.clone();
        self.engine
            .runtime()
            .spawn(async move { this.check_update_async(manual).await });
    }

    async fn check_update_async(self: &Arc<Self>, manual: bool) {
        if self.with_info(|s| std::mem::replace(&mut s.checking, true)) {
            return;
        }
        self.emit(DesktopEvent::Update);
        let mut result = Err(anyhow!("no route"));
        for route in self.engine.routes() {
            let Ok(client) = fetch::client(&route, Duration::from_secs(20), "BoxPilot") else {
                continue;
            };
            result = update::latest(&client).await;
            if result.is_ok() {
                break;
            }
        }
        let latest = match result {
            Ok(latest) => latest,
            Err(e) => {
                self.with_info(|s| {
                    s.checking = false;
                    s.error = Some(format!("{e:#}"));
                });
                self.emit(DesktopEvent::Update);
                if manual {
                    self.notice(
                        NoticeKind::Warning,
                        Msg::new("notice.update_failed").arg(format!("{e:#}")),
                    );
                }
                return;
            }
        };
        self.update_settings(|s| s.last_update_check = now_unix());
        let newer = latest.filter(update::Release::is_newer);
        self.with_info(|s| {
            s.checking = false;
            s.error = None;
            s.latest = newer.clone();
        });
        self.emit(DesktopEvent::Update);
        let Some(release) = newer else {
            if manual {
                self.notice(NoticeKind::Success, Msg::new("notice.update_latest"));
            }
            return;
        };
        if self.with_info(|s| s.installed.as_deref() == Some(release.version.as_str())) {
            return;
        }
        if !manual && release.asset.is_some() && self.settings().update_mode == UpdateMode::Auto {
            self.install_update_async().await;
        } else {
            self.notice(
                NoticeKind::Info,
                Msg::new("notice.update_available").arg(&release.version),
            );
        }
    }

    /// Downloads the latest release for this platform and swaps it in.
    pub fn install_update(self: &Arc<Self>) {
        if self.engine.is_isolated() {
            return;
        }
        let this = self.clone();
        self.engine
            .runtime()
            .spawn(async move { this.install_update_async().await });
    }

    async fn install_update_async(self: &Arc<Self>) {
        let Some(release) = self.with_info(|s| s.latest.clone()) else {
            return;
        };
        let Some(asset) = release.asset.clone() else {
            return;
        };
        if self.with_info(|s| std::mem::replace(&mut s.installing, true)) {
            return;
        }
        self.emit(DesktopEvent::Update);
        self.engine.log_app(
            LogLevel::Info,
            format!("downloading BoxPilot {}", release.version),
        );
        let result: Result<PathBuf> = async {
            let file = self
                .engine
                .download_archive(&asset.url, asset.size, asset.digest.as_deref())
                .await?;
            let version = release.version.clone();
            tokio::task::spawn_blocking(move || {
                update::install_archive(file, &asset.name, &version)
            })
            .await?
        }
        .await;
        self.with_info(|s| {
            s.installing = false;
            match &result {
                Ok(_) => {
                    s.installed = Some(release.version.clone());
                    s.error = None;
                }
                Err(e) => s.error = Some(format!("{e:#}")),
            }
        });
        self.emit(DesktopEvent::Update);
        match result {
            Ok(path) => {
                self.engine.log_app(
                    LogLevel::Info,
                    format!(
                        "BoxPilot {} installed at {}",
                        release.version,
                        path.display()
                    ),
                );
                self.notice(
                    NoticeKind::Success,
                    Msg::new("notice.update_installed").arg(&release.version),
                );
            }
            Err(e) => {
                self.engine
                    .log_app(LogLevel::Warn, format!("update failed: {e:#}"));
                self.notice(
                    NoticeKind::Error,
                    Msg::new("notice.update_failed").arg(format!("{e:#}")),
                );
            }
        }
    }

    /// Checks once a day unless updates are off.
    pub async fn update_loop(self: Arc<Self>) {
        update::cleanup();
        tokio::time::sleep(Duration::from_secs(15)).await;
        loop {
            let s = self.settings();
            if s.update_mode != UpdateMode::Off && now_unix() - s.last_update_check >= 86400 {
                self.check_update_async(false).await;
            }
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boxpilot_core::store::Paths;
    use tokio::runtime::Handle;

    #[tokio::test]
    async fn changing_column_widths_never_publishes_engine_events() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().into());
        let (engine, mut events) = Engine::with_paths(Handle::current(), paths.clone()).unwrap();
        let (desktop, mut updates) = Desktop::new(engine.clone(), Preferences::load(&paths));
        let before = std::fs::read(paths.settings_file()).unwrap();
        desktop.update_settings(|s| s.conn_columns = vec![123.0]);
        assert!(matches!(updates.try_recv(), Ok(DesktopEvent::Preferences)));
        assert!(events.try_recv().is_err());
        assert_eq!(std::fs::read(paths.settings_file()).unwrap(), before);
        assert_eq!(Preferences::load(&paths).current.conn_columns, vec![123.0]);
    }
}
