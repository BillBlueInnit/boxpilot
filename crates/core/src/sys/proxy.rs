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
    // Broadcast the completed batch, never a partially restored endpoint.
    #[cfg(windows)]
    super::imp::notify_wininet();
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
    // Never restore an enable flag if its endpoint could not be inspected.
    // Leave the whole journal available for the next attempt.
    anyhow::ensure!(errors.is_empty(), "{}", errors.join(", "));
    // Preserve a manually selected endpoint together with its enable/mode field.
    restore.retain(|(key, _)| {
        !key.endpoint_scope()
            .is_some_and(|group| external.contains(group))
    });
    if !restore.is_empty() {
        write(&restore)?;
    }
    Ok(())
}

fn load_journal(marker: &Path, registry: Option<Vec<u8>>) -> Result<Option<Vec<u8>>> {
    if registry.is_some() {
        return Ok(registry);
    }
    match std::fs::read(marker) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn restore_locked(marker: &Path) -> Result<()> {
    #[cfg(windows)]
    let registry = super::imp::registry_journal()?;
    #[cfg(windows)]
    let mirrored = registry.is_some();
    #[cfg(not(windows))]
    let registry = None;
    let Some(data) = load_journal(marker, registry)? else {
        return Ok(());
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
    if let Err(e) = std::fs::remove_file(marker)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e.into());
    }
    #[cfg(windows)]
    if mirrored {
        super::imp::remove_registry_journal()?;
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn login_cleanup(
    from_login: bool,
    settings: &crate::model::Settings,
    managed: impl FnOnce() -> Result<bool>,
    enabled: impl FnOnce() -> Result<bool>,
    disable: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if from_login
        && settings.launch_at_login
        && settings.clear_proxy_at_login
        && !managed()?
        && enabled()?
    {
        disable()?;
    }
    Ok(())
}

pub(crate) fn restore_at_startup(
    marker: &Path,
    _from_login: bool,
    _settings: &crate::model::Settings,
) -> Result<()> {
    let _guard = crate::lock(&LOCK);
    restore_locked(marker)?;
    #[cfg(windows)]
    login_cleanup(
        _from_login,
        _settings,
        super::imp::manual_proxy_managed,
        || Ok(read_proxy(&ProxyKey::ProxyEnable)?.as_deref() == Some("1")),
        super::clear_system_proxy,
    )?;
    Ok(())
}

pub(crate) fn restore(marker: &Path) -> Result<()> {
    let _guard = crate::lock(&LOCK);
    restore_locked(marker)
}

pub(crate) fn reconcile(
    marker: &Path,
    desired: impl FnOnce() -> Option<(String, String)>,
) -> Result<()> {
    let _guard = crate::lock(&LOCK);
    restore_locked(marker)?;
    // Sample *after* taking the lock: an older queued "on" must not undo "off".
    let Some((server, bypass)) = desired() else {
        return Ok(());
    };
    let entries = proxy_changes(&server, &bypass)?;
    let data = serde_json::to_string(&entries)?;
    crate::store::write_atomic(marker, data.as_bytes())?;
    #[cfg(windows)]
    super::imp::save_registry_journal(&data)?;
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

#[cfg(all(test, windows))]
mod windows_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn login_cleanup_requires_explicit_opt_in_and_an_unmanaged_manual_proxy() {
        let mut settings: crate::model::Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.clear_proxy_at_login);
        for login in [false, true] {
            for registered in [false, true] {
                settings.launch_at_login = registered;
                for opt_in in [false, true] {
                    settings.clear_proxy_at_login = opt_in;
                    for managed in [false, true] {
                        for enabled in [false, true] {
                            let mut writes = 0;
                            login_cleanup(
                                login,
                                &settings,
                                || {
                                    assert!(login && registered && opt_in);
                                    Ok(managed)
                                },
                                || {
                                    assert!(!managed);
                                    Ok(enabled)
                                },
                                || {
                                    writes += 1;
                                    Ok(())
                                },
                            )
                            .unwrap();
                            assert_eq!(
                                writes,
                                i32::from(login && registered && opt_in && !managed && enabled)
                            );
                        }
                    }
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_reboot_restores_enable_and_server_together() {
        use ProxyKey::*;
        let entries = [
            Change {
                key: ProxyServer,
                before: None,
                applied: Some("127.0.0.1:7890".into()),
            },
            Change {
                key: ProxyEnable,
                before: Some("0".into()),
                applied: Some("1".into()),
            },
        ];
        for server in ["127.0.0.1:7890", "other:8000"] {
            let mut restored = false;
            restore_entries(
                &entries,
                |key| {
                    Ok(Some(
                        match key {
                            ProxyEnable => "1",
                            ProxyServer => server,
                            ProxyOverride => unreachable!(),
                        }
                        .into(),
                    ))
                },
                |values| {
                    assert!(matches!(
                        values,
                        [(ProxyEnable, Some("0")), (ProxyServer, None)]
                    ));
                    restored = true;
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(restored, server == "127.0.0.1:7890");
        }
    }

    #[test]
    fn reboot_without_marker_recovers_before_reapplying() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sysproxy.applied");
        let ours = "127.0.0.1:7890";
        for before in [None, Some("corporate:8080"), Some(ours)] {
            let entries = [Change {
                key: super::super::imp::test_proxy_key(),
                before: before.map(str::to_owned),
                applied: Some(ours.into()),
            }];
            let data = serde_json::to_vec(&entries).unwrap();
            // Power loss: file absent, but the registry and recovery copy survived.
            let journal = load_journal(&path, Some(data.clone())).unwrap().unwrap();
            let recovered: Vec<Change> = serde_json::from_slice(&journal).unwrap();
            let state = RefCell::new(Some(ours.to_owned()));
            let restore = |changes: &[Change]| {
                restore_entries(
                    changes,
                    |_| Ok(state.borrow().clone()),
                    |values| {
                        *state.borrow_mut() = values[0].1.map(str::to_owned);
                        Ok(())
                    },
                )
                .unwrap();
            };
            restore(&recovered);
            assert_eq!(state.borrow().as_deref(), before);
            // Restart, enable and disable again. The original baseline survives.
            let again = [Change {
                key: super::super::imp::test_proxy_key(),
                before: state.replace(Some(ours.into())),
                applied: Some(ours.into()),
            }];
            restore(&again);
            assert_eq!(state.borrow().as_deref(), before);
            std::fs::write(&path, &data).unwrap();
            assert_eq!(load_journal(&path, None).unwrap(), Some(data));
            std::fs::remove_file(&path).unwrap();
            assert!(load_journal(&path, None).unwrap().is_none());
        }
    }

    #[test]
    fn failed_endpoint_read_never_restores_enable_in_isolation() {
        let entries = ["endpoint", "enabled"].map(|v| Change {
            key: super::super::imp::test_proxy_key(),
            before: None,
            applied: Some(v.into()),
        });
        let mut reads = [
            Ok(Some("enabled".to_owned())),
            Err(anyhow::anyhow!("denied")),
        ]
        .into_iter();
        assert!(
            restore_entries(
                &entries,
                |_| reads.next().unwrap(),
                |_| panic!("partial restore")
            )
            .is_err()
        );
    }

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
