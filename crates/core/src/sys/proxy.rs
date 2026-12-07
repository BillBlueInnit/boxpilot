//! Journal the settings we change before taking over the desktop proxy.
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[cfg(target_os = "macos")]
use super::imp::write_batch;
use super::imp::{ProxyKey, proxy_changes, read_proxy};

#[cfg(not(target_os = "macos"))]
fn write_batch(changes: &[(&ProxyKey, Option<&str>)]) -> Result<()> {
    let mut errors = Vec::new();
    for &(key, value) in changes {
        if let Err(err) = super::imp::write_proxy(key, value) {
            errors.push(format!("{key:?}: {err:#}"));
        }
    }
    anyhow::ensure!(errors.is_empty(), "{}", errors.join(", "));
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub(super) struct Change {
    pub(super) key: ProxyKey,
    pub(super) before: Option<String>,
    pub(super) applied: Option<String>,
}

impl Change {
    pub(super) fn new(key: ProxyKey, applied: String) -> Result<Self> {
        let before = read_proxy(&key)?;
        Ok(Self {
            key,
            before,
            applied: Some(applied),
        })
    }
}

static LOCK: Mutex<()> = Mutex::new(());

fn restore_entries(
    entries: &[Change],
    mut read: impl FnMut(&ProxyKey) -> Result<Option<String>>,
    mut write: impl FnMut(&[(&ProxyKey, Option<&str>)]) -> Result<()>,
) -> Result<()> {
    let mut errors = Vec::new();
    let mut restore = Vec::new();
    let mut external = std::collections::HashSet::new();
    for entry in entries.iter().rev() {
        match read(&entry.key) {
            Ok(current) if current == entry.applied && entry.before != entry.applied => {
                restore.push((&entry.key, entry.before.as_deref()))
            }
            Ok(current) if current != entry.applied && current != entry.before => {
                if let Some(group) = entry.key.endpoint_scope() {
                    external.insert(group);
                }
            }
            Ok(_) => {}
            Err(err) => errors.push(format!("{:?}: {err:#}", entry.key)),
        }
    }
    // Preserve a manually selected endpoint together with its enable/mode field.
    restore.retain(|(key, _)| {
        !key.endpoint_scope()
            .is_some_and(|group| external.contains(group))
    });
    if !restore.is_empty()
        && let Err(err) = write(&restore)
    {
        errors.push(format!("{err:#}"));
    }
    if !errors.is_empty() {
        bail!("{}", errors.join(", "));
    }
    Ok(())
}

fn restore_locked(marker: &Path) -> Result<()> {
    let data = match std::fs::read(marker) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if let Ok(entries) = serde_json::from_slice::<Vec<Change>>(&data) {
        restore_entries(&entries, read_proxy, write_batch)?;
    } else {
        // Previous versions saved just the loopback endpoint.
        let endpoint = std::str::from_utf8(&data)?.trim();
        let addr: std::net::SocketAddr =
            endpoint.parse().context("invalid proxy recovery record")?;
        anyhow::ensure!(addr.ip().is_loopback(), "invalid proxy recovery endpoint");
        let state = super::system_proxy_state();
        if state.enabled && state.server == endpoint {
            super::clear_system_proxy()?;
        }
    }
    std::fs::remove_file(marker)?;
    Ok(())
}

pub(crate) fn restore(marker: &Path) -> Result<()> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    restore_locked(marker)
}

pub(crate) fn apply(marker: &Path, server: &str, bypass: &str) -> Result<()> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    restore_locked(marker)?;
    let entries = proxy_changes(server, bypass)?;
    crate::store::write_atomic(marker, &serde_json::to_vec(&entries)?)?;
    let changes: Vec<_> = entries
        .iter()
        .filter(|e| e.before != e.applied)
        .map(|e| (&e.key, e.applied.as_deref()))
        .collect();
    if !changes.is_empty()
        && let Err(err) = write_batch(&changes)
    {
        if let Err(recovery) = restore_locked(marker) {
            bail!("{err:#}; proxy recovery pending: {recovery:#}");
        }
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn restore_skips_external_changes_and_retries_failure() {
        let entries = [Change {
            key: super::super::imp::test_proxy_key(),
            before: Some("previous".into()),
            applied: Some("ours".into()),
        }];
        let state = RefCell::new(Some("external".to_owned()));
        let read = |_: &ProxyKey| Ok(state.borrow().clone());
        restore_entries(&entries, read, |_| panic!("external change")).unwrap();
        *state.borrow_mut() = Some("ours".into());
        assert!(restore_entries(&entries, read, |_| bail!("refused")).is_err());
        restore_entries(&entries, read, |values| {
            *state.borrow_mut() = values[0].1.map(str::to_owned);
            Ok(())
        })
        .unwrap();
        assert_eq!(state.into_inner().as_deref(), Some("previous"));
    }
}
