use super::*;

impl Engine {
    pub(super) fn apply_sysproxy(&self) {
        if self.isolated {
            return;
        }
        // Mobile routes traffic through its VPN; there is no system proxy to set.
        if self.host.is_some() {
            return;
        }
        if let Err(e) = sys::proxy::reconcile(&self.sysproxy_marker(), || {
            self.with(|s| {
                (s.settings.system_proxy
                    && s.status.is_running()
                    && self.active.load(Ordering::SeqCst) != 0)
                    .then(|| {
                        (
                            format!("127.0.0.1:{}", s.settings.mixed_port),
                            s.settings.sysproxy_bypass.clone(),
                        )
                    })
            })
        }) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.sysproxy_failed").arg(format!("{e:#}")),
            );
        }
    }

    pub(super) fn clear_sysproxy(&self) {
        if self.isolated {
            return;
        }
        if self.host.is_none()
            && let Err(e) = sys::proxy::restore(&self.sysproxy_marker())
        {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.sysproxy_failed").arg(format!("{e:#}")),
            );
        }
    }

    pub(super) fn sysproxy_marker(&self) -> PathBuf {
        self.store.paths.run_dir.join("sysproxy.applied")
    }

    /// Where the DNS settings TUN replaced are kept until they go back, so a
    /// crash or power loss can still restore them at the next start.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fn dns_marker(&self) -> PathBuf {
        self.store.paths.run_dir.join("dns.saved")
    }

    /// macOS with TUN: point every network service's DNS at TUN, so queries
    /// reach the core even when the DNS server is on the local network (a
    /// home router), whose route is more specific than TUN's. Other systems
    /// route those queries into TUN by themselves.
    pub(super) fn sync_tun_dns(&self) {
        #[cfg(target_os = "macos")]
        {
            if self.isolated {
                return;
            }
            let want = self.host.is_none()
                && self.with(|s| s.settings.tun_enabled && s.status.is_running());
            let marker = self.dns_marker();
            if !want {
                self.restore_dns();
                return;
            }
            if marker.is_file() {
                return;
            }
            let previous = match sys::dns_settings() {
                Ok(p) if !p.is_empty() => p,
                Ok(_) => return,
                Err(e) => {
                    self.log_app(LogLevel::Warn, format!("TUN DNS: {e:#}"));
                    return;
                }
            };
            let upstream: Vec<String> = sys::system_dns_servers()
                .into_iter()
                .map(|ip| ip.to_string())
                .filter(|ip| ip != crate::config::TUN_DNS)
                .collect();
            let saved = serde_json::json!({ "services": previous, "upstream": upstream });
            // Saved before the change, so it can always be undone.
            if let Err(e) = crate::store::write_atomic(&marker, saved.to_string().as_bytes()) {
                self.log_app(LogLevel::Warn, format!("TUN DNS: {e:#}"));
                return;
            }
            let tun: Vec<(String, Vec<String>)> = previous
                .iter()
                .map(|(svc, _)| (svc.clone(), vec![crate::config::TUN_DNS.to_string()]))
                .collect();
            match sys::set_dns_settings(&tun) {
                Ok(()) => self.log_app(LogLevel::Info, "DNS goes through TUN"),
                Err(e) => {
                    self.restore_dns();
                    self.notice(
                        NoticeKind::Error,
                        Msg::new("notice.tun_dns_failed").arg(format!("{e:#}")),
                    );
                }
            }
        }
    }

    /// Puts back the DNS settings TUN replaced, if it replaced any.
    pub(super) fn restore_dns(&self) {
        #[cfg(target_os = "macos")]
        {
            if self.isolated {
                return;
            }
            let marker = self.dns_marker();
            let result = (|| -> Result<()> {
                let bytes = match std::fs::read(&marker) {
                    Ok(bytes) => bytes,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                    Err(e) => return Err(e.into()),
                };
                let saved: Value = serde_json::from_slice(&bytes)?;
                let previous = serde_json::from_value::<Vec<(String, Vec<String>)>>(
                    saved["services"].clone(),
                )?;
                let now = sys::dns_settings()?;
                let (restore, missing) = sys::dns_restore_plan(&previous, &now);
                if !restore.is_empty() {
                    sys::set_dns_settings(&restore)?;
                }
                anyhow::ensure!(
                    missing.is_empty(),
                    "DNS restoration pending for {}",
                    missing.join(", ")
                );
                std::fs::remove_file(&marker)?;
                self.log_app(LogLevel::Info, "DNS settings restored");
                Ok(())
            })();
            match result {
                Ok(()) => {}
                Err(e) => self.notice(
                    NoticeKind::Error,
                    Msg::new("notice.tun_dns_failed").arg(format!("{e:#}")),
                ),
            }
        }
    }

    /// The network's own DNS server: the one saved when TUN took DNS over,
    /// else what the system uses now.
    #[cfg(target_os = "macos")]
    pub(super) fn upstream_dns(&self) -> Option<IpAddr> {
        let saved = std::fs::read(self.dns_marker())
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let from_saved = saved
            .as_ref()
            .and_then(|v| v["upstream"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str()?.parse::<IpAddr>().ok());
        let tun_dns: IpAddr = crate::config::TUN_DNS.parse().unwrap();
        let mut candidates: Vec<IpAddr> = from_saved
            .chain(sys::system_dns_servers())
            .filter(|ip| *ip != tun_dns)
            .collect();
        candidates.sort_by_key(|ip| !ip.is_ipv4());
        candidates.into_iter().next()
    }

    /// Registers the login item. With "run as administrator" and an elevated
    /// process, a highest-privilege scheduled task avoids a UAC prompt at login;
    /// otherwise the Run key is used (the app then asks for elevation itself).
    pub(super) fn apply_launch_at_login(&self, enabled: bool) {
        if self.isolated {
            return;
        }
        if self.host.is_some() {
            return;
        }
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let use_task = enabled && self.settings().run_as_admin && sys::is_elevated();
        let result = (|| -> Result<()> {
            if use_task {
                sys::set_elevated_login_task(APP_NAME, Some((&exe, "--autostart")))?;
                sys::set_launch_at_login(APP_NAME, None)?;
            } else {
                let cmd = format!("\"{exe}\" --autostart");
                sys::set_launch_at_login(APP_NAME, enabled.then_some(cmd.as_str()))?;
                if sys::elevated_login_task_exists(APP_NAME)
                    && let Err(e) = sys::set_elevated_login_task(APP_NAME, None)
                {
                    log::warn!("could not remove the elevated login task: {e:#}");
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.login_failed").arg(format!("{e:#}")),
            );
        }
    }
}
