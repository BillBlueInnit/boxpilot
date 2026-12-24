//! Windows privacy controls and on-demand diagnostics. No background probes.
mod guard;

use super::Engine;
pub(super) use guard::AppGuards;

use std::borrow::Cow;
use std::collections::HashSet;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use anyhow::{Result, ensure};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;

use crate::{clash_api::ConnectionsSnapshot, fetch::bounded_body};

#[derive(Debug, Default, PartialEq)]
pub enum DnsVerdict {
    NoAnomaly,
    Split,
    #[default]
    Inconclusive,
}

#[derive(Debug, Default)]
pub struct DnsReport {
    pub verdict: DnsVerdict,
    pub operators: Vec<String>,
}

#[derive(Debug)]
pub struct Report {
    pub checked_at: chrono::DateTime<chrono::Local>,
    pub ipv4: Option<IpAddr>,
    pub ipv6: Option<IpAddr>,
    pub dns: DnsReport,
    pub audit: Option<Audit>,
    pub system_proxy_matches: bool,
    pub generation: u64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Audit {
    pub total: usize,
    pub direct: usize,
    pub unidentified: usize,
}

impl From<ConnectionsSnapshot> for Audit {
    fn from(snapshot: ConnectionsSnapshot) -> Self {
        let mut audit = Self::default();
        for connection in snapshot.connections.into_iter().flatten() {
            audit.total += 1;
            audit.direct += usize::from(
                connection
                    .outbound()
                    .eq_ignore_ascii_case(crate::config::TAG_DIRECT),
            );
            audit.unidentified += usize::from(connection.process().is_empty());
        }
        audit
    }
}

impl Engine {
    pub fn protected_apps(&self) -> Vec<PathBuf> {
        self.app_guards.paths()
    }

    pub fn protect_app(&self, path: &Path) -> Result<()> {
        anyhow::ensure!(!self.is_isolated(), "Unavailable in isolated mode");
        self.app_guards.add(path, &self.core_path())
    }

    pub fn release_app(&self, path: &Path) -> Result<()> {
        self.app_guards.remove(path)
    }

    pub fn privacy_generation(&self) -> u64 {
        self.active.load(Ordering::SeqCst)
    }

    /// HTTP checks always use the local mixed listener and obey the user's routing rules.
    /// DNS challenge names deliberately exercise the Windows resolver.
    pub async fn check_privacy(&self) -> Result<Report> {
        let generation = self.privacy_generation();
        ensure!(
            generation != 0 && self.status().is_running(),
            "core offline"
        );
        let settings = self.settings();
        let port = settings.mixed_port;
        let api =
            crate::clash_api::ClashApi::new(settings.clash_api_port, &settings.clash_api_secret);
        ensure!(!api.version().await?.is_empty(), "core offline");
        let client = Client::builder()
            .proxy(reqwest::Proxy::all(format!("http://127.0.0.1:{port}"))?)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .build()?;
        let (ipv4, ipv6, dns, audit) = tokio::join!(
            exit_ip(&client, false),
            exit_ip(&client, true),
            tokio::time::timeout(Duration::from_secs(24), check_dns(&client)),
            tokio::time::timeout(Duration::from_secs(5), api.connections()),
        );
        ensure!(
            self.privacy_generation() == generation
                && self.status().is_running()
                && self.settings().mixed_port == port,
            "core changed"
        );
        let proxy = crate::sys::system_proxy_state();
        Ok(Report {
            checked_at: chrono::Local::now(),
            ipv4: ipv4.ok(),
            ipv6: ipv6.ok(),
            dns: dns.ok().and_then(Result::ok).unwrap_or_default(),
            audit: audit.ok().and_then(Result::ok).map(Audit::from),
            system_proxy_matches: proxy.enabled && proxy.server == format!("127.0.0.1:{port}"),
            generation,
        })
    }
}

async fn exit_ip(client: &Client, v6: bool) -> Result<IpAddr> {
    let url = if v6 {
        "https://api6.ipify.org"
    } else {
        "https://api.ipify.org"
    };
    let response = client.get(url).send().await?.error_for_status()?;
    let bytes = bounded_body(response, 128).await?;
    parse_ip(&bytes, v6)
}

fn parse_ip(bytes: &[u8], v6: bool) -> Result<IpAddr> {
    let ip: IpAddr = std::str::from_utf8(bytes)?.trim().parse()?;
    ensure!(ip.is_ipv6() == v6, "unexpected IP family");
    Ok(ip)
}

#[derive(Deserialize)]
struct Challenge {
    #[serde(rename = "testId")]
    id: String,
    hostnames: Vec<String>,
}

impl Challenge {
    fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_empty()
                && self.id.len() <= 59
                && self
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "invalid DNS test identifier"
        );
        ensure!(
            (2..=32).contains(&self.hostnames.len()),
            "invalid challenge length"
        );
        let mut families = HashSet::new();
        let mut seen = HashSet::new();
        for name in &self.hostnames {
            let suffix = name
                .strip_suffix(".t.dnsleak.dev")
                .and_then(|s| s.strip_prefix(&self.id))
                .unwrap_or_default()
                .as_bytes();
            ensure!(
                matches!(suffix, [b'-', b'a' | b'q', b'0'..=b'9', b'0'..=b'9'])
                    && seen.insert(name),
                "unexpected DNS challenge name"
            );
            families.insert(suffix[1]);
        }
        ensure!(families.len() == 2, "missing DNS challenge family");
        Ok(())
    }
}

#[derive(Deserialize)]
struct DnsResult {
    lookups: usize,
    verdict: Verdict,
    groups: Vec<ResolverGroup>,
    #[serde(default)]
    truncated: bool,
}

#[derive(Deserialize)]
struct Verdict {
    status: String,
}

#[derive(Deserialize)]
struct ResolverGroup {
    label: String,
}

impl DnsResult {
    fn report(self, expected: usize) -> DnsReport {
        let verdict = match self.verdict.status.as_str() {
            "split" | "leak" => DnsVerdict::Split,
            "no_leak" if !self.truncated && self.lookups == expected && !self.groups.is_empty() => {
                DnsVerdict::NoAnomaly
            }
            _ => DnsVerdict::Inconclusive,
        };
        let operators = self
            .groups
            .into_iter()
            .take(8)
            .map(|g| {
                g.label
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(80)
                    .collect()
            })
            .collect();
        DnsReport { verdict, operators }
    }
}

async fn dns_json<T: serde::de::DeserializeOwned>(client: &Client, path: &str) -> Result<T> {
    let response = client
        .get(format!("https://dnsleak.dev/api/{path}"))
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await?
        .error_for_status()?;
    Ok(serde_json::from_slice(
        &bounded_body(response, 128 * 1024).await?,
    )?)
}

async fn check_dns(client: &Client) -> Result<DnsReport> {
    let challenge: Challenge = dns_json(client, "new").await?;
    challenge.validate()?;
    let expected = challenge.hostnames.len();
    futures_util::stream::iter(challenge.hostnames)
        .for_each_concurrent(4, |host| async move {
            // An absolute DNS name avoids appending the machine's private search suffix.
            let _ = tokio::net::lookup_host((format!("{host}."), 443)).await;
        })
        .await;
    let path = format!("result/{}", challenge.id);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let mut result: DnsResult = dns_json(client, &path).await?;
    if result.lookups < expected {
        tokio::time::sleep(Duration::from_secs(2)).await;
        result = dns_json(client, &path).await?;
    }
    Ok(result.report(expected))
}

/// Restrict masking to log sinks. Connection details stay available in the live UI.
pub fn redact_log(line: &str) -> Cow<'_, str> {
    static PRIVATE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"(?ix)
            [a-z][a-z0-9+.-]*://\S+
            | \b(?:authorization|proxy-authorization|cookie|set-cookie)\s*:\s*[^\r\n]*
            | \b(?:access_token|token|password|passwd|secret|api[_-]?key|uuid)\b["']?\s*[:=]\s*(?:"[^"]*"|'[^']*'|[^\s,;]+)
            | \b[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\b
            | \b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b
            | (?:[0-9a-f]{1,4}:){3,7}[0-9a-f]{1,4}
            | (?:[0-9a-f]{1,4}:)*[0-9a-f]{0,4}::[0-9a-f:]*
            | \b(?:bearer|basic)\s+[a-z0-9_./+=~-]+
            | [a-z]:\\users\\[^\\\r\n]+
            | \b(?:[a-z0-9_-]+\.)+[a-z]{2,63}\b
        "#).expect("privacy log patterns")
    });
    PRIVATE.replace_all(line, "[redacted]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dns_names_are_limited_to_the_current_test_and_both_families() {
        let mut challenge = Challenge {
            id: "abcd".into(),
            hostnames: vec![
                "abcd-a01.t.dnsleak.dev".into(),
                "abcd-q01.t.dnsleak.dev".into(),
            ],
        };
        assert!(challenge.validate().is_ok());
        for invalid in [
            "abcd-q01.t.dnsleak.dev.example",
            "abcd-a02.t.dnsleak.dev",
            "another-q01.t.dnsleak.dev",
            "127.0.0.1",
            "abcd-a01.t.dnsleak.dev",
        ] {
            challenge.hostnames[1] = invalid.into();
            assert!(challenge.validate().is_err());
        }
    }

    #[test]
    fn partial_or_unknown_dns_results_are_not_a_pass() {
        let report = |status: &str, count: usize, truncated: bool| {
            DnsResult {
                verdict: Verdict {
                    status: status.into(),
                },
                groups: vec![ResolverGroup {
                    label: "Example".into(),
                }],
                lookups: count,
                truncated,
            }
            .report(12)
            .verdict
        };
        assert_eq!(report("no_leak", 12, false), DnsVerdict::NoAnomaly);
        assert_eq!(report("split", 12, false), DnsVerdict::Split);
        assert_eq!(report("no_leak", 11, false), DnsVerdict::Inconclusive);
        assert_eq!(report("no_leak", 12, true), DnsVerdict::Inconclusive);
        assert_eq!(report("unknown", 12, false), DnsVerdict::Inconclusive);
    }

    #[test]
    fn ip_checks_verify_the_family_and_reject_html() {
        assert!(parse_ip(b"192.0.2.1\n", false).is_ok());
        assert!(parse_ip(b"2001:db8::1", true).is_ok());
        assert!(parse_ip(b"192.0.2.1", true).is_err());
        assert!(parse_ip(b"<html>unavailable</html>", false).is_err());
    }

    #[test]
    fn audit_counts_direct_and_unidentified_connections_independently() {
        let snapshot: ConnectionsSnapshot = serde_json::from_value(serde_json::json!({
            "connections":[
                {"id":"1","chains":["direct"],"metadata":{"process":"example.exe"}},
                {"id":"2","chains":["Node","Proxy"]},
                {"id":"3","chains":["DIRECT","Group"]}
            ]
        }))
        .unwrap();
        assert_eq!(
            Audit::from(snapshot),
            Audit {
                total: 3,
                direct: 2,
                unidentified: 2
            }
        );
    }

    #[test]
    fn sensitive_logs_are_masked_without_changing_timestamps() {
        for secret in [
            r"C:\Users\sample",
            "Bearer sample",
            "https://a.example/a?token=s",
            "192.0.2.1",
            "[2001:db8::1]",
            "host.example",
            "Authorization: Bearer sample",
            "password=sample",
            "f29e1661-22eb-4e17-9a89-b14fa495d413",
        ] {
            let original = format!("12:14:59 error {secret}");
            let masked = redact_log(&original);
            assert!(masked.starts_with("12:14:59 error "));
            assert!(!masked.contains(secret) && !masked.contains("sample"));
        }
    }

    #[tokio::test]
    async fn stopped_core_skips_all_external_requests() {
        let root = tempfile::tempdir().unwrap();
        let (engine, _) = Engine::with_paths(
            tokio::runtime::Handle::current(),
            crate::store::Paths::at(root.path().into()),
        )
        .unwrap();
        assert!(engine.check_privacy().await.is_err());
        assert!(engine.protected_apps().is_empty());
        engine.push_core_log("INFO connecting to secret.example:443");
        assert!(
            !engine
                .logs()
                .last()
                .unwrap()
                .message
                .contains("secret.example")
        );
    }
}
