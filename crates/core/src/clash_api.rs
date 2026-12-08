//! Client for sing-box's Clash-compatible controller API.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Result, bail};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::json;

#[derive(Clone)]
pub struct ClashApi {
    base: String,
    secret: String,
    http: reqwest::Client,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DelayHistory {
    pub delay: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProxyInfo {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub all: Option<Vec<String>>,
    #[serde(default)]
    pub history: Vec<DelayHistory>,
}

impl ProxyInfo {
    pub fn is_group(&self) -> bool {
        self.all.is_some()
    }

    pub fn last_delay(&self) -> Option<u32> {
        self.history.last().map(|h| h.delay)
    }
}

#[derive(Debug, Clone, Deserialize)]
struct ProxiesResponse {
    proxies: HashMap<String, ProxyInfo>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConnMetadata {
    #[serde(default)]
    pub network: String,
    #[serde(default, rename = "type")]
    pub inbound: String,
    #[serde(default, rename = "sourceIP")]
    pub source_ip: String,
    #[serde(default)]
    pub source_port: String,
    #[serde(default, rename = "destinationIP")]
    pub destination_ip: String,
    #[serde(default)]
    pub destination_port: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub process_path: String,
    #[serde(default)]
    pub process: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: String,
    #[serde(default)]
    pub metadata: ConnMetadata,
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub chains: Vec<String>,
    #[serde(default)]
    pub rule: String,
    #[serde(default)]
    pub rule_payload: String,
}

impl Connection {
    pub fn target(&self) -> String {
        let host = if self.metadata.host.is_empty() {
            &self.metadata.destination_ip
        } else {
            &self.metadata.host
        };
        if self.metadata.destination_port.is_empty() {
            host.clone()
        } else {
            format!("{host}:{}", self.metadata.destination_port)
        }
    }

    pub fn process(&self) -> &str {
        let raw = if !self.metadata.process_path.is_empty() {
            self.metadata.process_path.as_str()
        } else {
            self.metadata.process.as_str()
        };
        let base = raw.rsplit(['\\', '/']).next().unwrap_or(raw).trim();
        // sing-box's Clash API appends `" (username)"` or `" (uid)"` on Unix;
        // strip that tag so both the Process column and right-click PROCESS-NAME
        // rules get the clean executable name (while preserving macOS helper
        // suffixes like `"Google Chrome Helper (Renderer)"`).
        if let Some((head, tail)) = base.rsplit_once(" (") {
            if let Some(tag) = tail.strip_suffix(')') {
                let is_uid = !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_digit());
                let is_unix_user = !tag.is_empty()
                    && tag.bytes().all(|b| {
                        b.is_ascii_lowercase()
                            || b.is_ascii_digit()
                            || matches!(b, b'_' | b'-' | b'.')
                    });
                if (is_uid || is_unix_user) && !head.is_empty() {
                    return head;
                }
            }
        }
        base
    }

    /// Outbound actually used (last element of the chain).
    pub fn outbound(&self) -> &str {
        self.chains.first().map(String::as_str).unwrap_or("")
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionsSnapshot {
    #[serde(default)]
    pub download_total: u64,
    #[serde(default)]
    pub upload_total: u64,
    #[serde(default)]
    pub connections: Option<Vec<Connection>>,
    #[serde(default)]
    pub memory: u64,
}

#[derive(Debug, Clone, Copy, Deserialize, Default)]
pub struct Traffic {
    pub up: u64,
    pub down: u64,
}

impl ClashApi {
    pub fn new(port: u16, secret: &str) -> Self {
        Self {
            base: format!("http://127.0.0.1:{port}"),
            secret: secret.to_string(),
            http: reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("http client"),
        }
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let mut r = self.http.request(method, format!("{}{}", self.base, path));
        if !self.secret.is_empty() {
            r = r.bearer_auth(&self.secret);
        }
        r
    }

    pub async fn version(&self) -> Result<String> {
        let v: serde_json::Value = self
            .req(reqwest::Method::GET, "/version")
            .timeout(Duration::from_secs(2))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(v["version"].as_str().unwrap_or_default().to_string())
    }

    pub async fn proxies(&self) -> Result<HashMap<String, ProxyInfo>> {
        let r: ProxiesResponse = self
            .req(reqwest::Method::GET, "/proxies")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(r.proxies)
    }

    pub async fn select(&self, group: &str, name: &str) -> Result<()> {
        let resp = self
            .req(reqwest::Method::PUT, &format!("/proxies/{}", enc(group)))
            .json(&json!({ "name": name }))
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("select failed: HTTP {}", resp.status());
        }
        Ok(())
    }

    /// Returns the delay in ms, or an error for timeouts / failures.
    pub async fn delay(&self, name: &str, url: &str, timeout_ms: u32) -> Result<u32> {
        let resp = self
            .req(
                reqwest::Method::GET,
                &format!("/proxies/{}/delay", enc(name)),
            )
            .query(&[("url", url), ("timeout", &timeout_ms.to_string())])
            .timeout(Duration::from_millis(timeout_ms as u64 + 3000))
            .send()
            .await?;
        let status = resp.status();
        let v: serde_json::Value = resp.json().await.unwrap_or_default();
        if !status.is_success() {
            bail!("{}", v["message"].as_str().unwrap_or("timeout"));
        }
        match v["delay"].as_u64() {
            Some(d) if d > 0 => Ok(d as u32),
            _ => bail!("timeout"),
        }
    }

    pub async fn connections(&self) -> Result<ConnectionsSnapshot> {
        #[allow(unused_mut)]
        let mut snap: ConnectionsSnapshot = self
            .req(reqwest::Method::GET, "/connections")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        #[cfg(target_os = "macos")]
        if let Some(conns) = snap.connections.as_mut() {
            if conns
                .iter()
                .any(|c| c.process().is_empty() && !c.metadata.source_port.is_empty())
            {
                crate::sys::fill_macos_connection_processes(conns);
            }
        }
        Ok(snap)
    }

    pub async fn close_connection(&self, id: &str) -> Result<()> {
        self.req(
            reqwest::Method::DELETE,
            &format!("/connections/{}", enc(id)),
        )
        .send()
        .await?;
        Ok(())
    }

    pub async fn close_all_connections(&self) -> Result<()> {
        self.req(reqwest::Method::DELETE, "/connections")
            .send()
            .await?;
        Ok(())
    }

    pub async fn set_mode(&self, mode: &str) -> Result<()> {
        let resp = self
            .req(reqwest::Method::PATCH, "/configs")
            .json(&json!({ "mode": mode }))
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("set mode failed: HTTP {}", resp.status());
        }
        Ok(())
    }

    /// Streams `/traffic` (one sample per second) until the stream ends or `on_sample` returns false.
    pub async fn stream_traffic(&self, mut on_sample: impl FnMut(Traffic) -> bool) -> Result<()> {
        self.stream_lines("/traffic", |line| {
            match serde_json::from_slice::<Traffic>(line) {
                Ok(t) => on_sample(t),
                Err(_) => true,
            }
        })
        .await
    }

    /// Streams `/logs` at `level` (`debug`, `info`, `warning` or `error`) until the
    /// stream ends or `on_line` returns false. The embedded core has no stdout to read.
    pub async fn stream_logs(
        &self,
        level: &str,
        mut on_line: impl FnMut(LogEntry) -> bool,
    ) -> Result<()> {
        self.stream_lines(
            &format!("/logs?level={level}"),
            |line| match serde_json::from_slice::<LogEntry>(line) {
                Ok(entry) => on_line(entry),
                Err(_) => true,
            },
        )
        .await
    }

    /// Reads a long-lived response line by line.
    async fn stream_lines(&self, path: &str, mut on_line: impl FnMut(&[u8]) -> bool) -> Result<()> {
        let resp = self
            .http
            .get(format!("{}{path}", self.base))
            .bearer_auth(&self.secret)
            .timeout(Duration::from_secs(60 * 60 * 24 * 365))
            .send()
            .await?
            .error_for_status()?;
        let mut stream = resp.bytes_stream();
        let mut partial = Vec::new();
        while let Some(chunk) = stream.next().await {
            if !visit_lines(&chunk?, &mut partial, &mut on_line) {
                break;
            }
        }
        Ok(())
    }
}

/// Borrows complete lines from the chunk and buffers only lines split across chunks.
fn visit_lines(
    chunk: &[u8],
    partial: &mut Vec<u8>,
    on_line: &mut impl FnMut(&[u8]) -> bool,
) -> bool {
    for part in chunk.split_inclusive(|&b| b == b'\n') {
        if !part.ends_with(b"\n") {
            partial.extend_from_slice(part);
        } else if partial.is_empty() {
            if !on_line(part) {
                return false;
            }
        } else {
            partial.extend_from_slice(part);
            let keep_reading = on_line(partial);
            partial.clear();
            if !keep_reading {
                return false;
            }
        }
    }
    true
}

/// One line of `/logs`.
#[derive(Debug, Clone, Deserialize)]
pub struct LogEntry {
    /// `debug`, `info`, `warning` or `error`.
    #[serde(rename = "type")]
    pub level: String,
    pub payload: String,
}

fn enc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_lines_are_independent_of_chunk_boundaries() {
        let mut partial = Vec::new();
        let mut lines = Vec::new();
        for chunk in [b"on".as_slice(), b"", b"e\r", b"\ntwo\n\nthree\nfour"] {
            assert!(visit_lines(chunk, &mut partial, &mut |line| {
                lines.push(line.to_vec());
                true
            }));
        }
        assert_eq!(lines, [b"one\r\n".as_slice(), b"two\n", b"\n", b"three\n"]);
        assert_eq!(partial, b"four");
    }

    #[test]
    fn stream_callback_can_stop_mid_chunk() {
        for prefix in [b"".as_slice(), b"partial "] {
            let mut partial = prefix.to_vec();
            let mut calls = 0;
            assert!(!visit_lines(b"line\nunused\n", &mut partial, &mut |_| {
                calls += 1;
                false
            }));
            assert_eq!(calls, 1);
        }
    }

    fn conn_with(process_path: &str, process: &str) -> Connection {
        Connection {
            id: "1".into(),
            metadata: ConnMetadata {
                process_path: process_path.into(),
                process: process.into(),
                ..Default::default()
            },
            upload: 0,
            download: 0,
            start: String::new(),
            chains: vec![],
            rule: String::new(),
            rule_payload: String::new(),
        }
    }

    #[test]
    fn extracts_clean_process_name_across_platforms() {
        assert_eq!(
            conn_with(r"C:\Program Files\Chrome\chrome.exe", "").process(),
            "chrome.exe"
        );
        assert_eq!(
            conn_with("/Applications/Safari.app/Contents/MacOS/Safari (billb)", "").process(),
            "Safari"
        );
        assert_eq!(
            conn_with("/Applications/Safari.app/Contents/MacOS/Safari (501)", "").process(),
            "Safari"
        );
        assert_eq!(
            conn_with("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome Helper (Renderer) (billb)", "").process(),
            "Google Chrome Helper (Renderer)"
        );
        assert_eq!(conn_with("", "curl").process(), "curl");
        assert_eq!(conn_with("", "").process(), "");
    }
}
