use super::*;

impl Engine {
    /// Applies a settings change, persisting it and reloading only what is needed.
    pub fn update_settings(self: &Arc<Self>, f: impl FnOnce(&mut Settings)) {
        if let Err(e) = self.try_settings(|s| {
            f(s);
            Ok(())
        }) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
    }
    pub(super) fn try_settings(
        self: &Arc<Self>,
        f: impl FnOnce(&mut Settings) -> Result<()>,
    ) -> Result<()> {
        let commit = crate::lock(&self.settings_commit);
        let old = self.settings();
        let mut new = old.clone();
        f(&mut new)?;
        if self.isolated {
            new.system_proxy = false;
            new.tun_enabled = false;
            new.run_as_admin = false;
            new.launch_at_login = false;
            new.clear_proxy_at_login = false;
            new.allow_lan = false;
            new.mixed_port = old.mixed_port;
            new.clash_api_port = old.clash_api_port;
            new.probe_port = old.probe_port;
            new.core_path.clear();
        }
        // Only the rule editor and file watcher own the live rule text.
        new.custom_rules.clone_from(&old.custom_rules);
        if old == new {
            return Ok(());
        }
        self.store.save_settings(&new)?;
        self.with(|s| s.settings = new.clone());
        drop(commit);
        self.emit(Event::Settings);
        if old.routing != new.routing
            || old.auto_strategy != new.auto_strategy
            || old.auto_region != new.auto_region
            || old.auto_excluded != new.auto_excluded
            || old.auto_test_nodes != new.auto_test_nodes
            || old.urltest_interval_min != new.urltest_interval_min
        {
            // Applied through the Clash API right away; the core keeps running.
            self.wake_auto.notify_one();
        }
        let this = self.clone();
        self.rt.spawn(async move {
            if old.launch_at_login != new.launch_at_login || old.run_as_admin != new.run_as_admin {
                this.apply_launch_at_login(new.launch_at_login);
            }
            if old.core_path != new.core_path {
                this.with(|s| {
                    s.core_version = None;
                    s.core_version_full = None;
                });
                this.refresh_core_version().await;
            }
            if !this.status().is_running() {
                // A previous cleanup may have failed while Windows was shutting down.
                if old.system_proxy && !new.system_proxy {
                    this.apply_sysproxy();
                }
                return;
            }
            if old.mode != new.mode
                && let Err(e) = this.api().set_mode(new.mode.as_str()).await
            {
                this.notice(
                    NoticeKind::Error,
                    Msg::new("notice.mode_failed").arg(format!("{e:#}")),
                );
            }
            let version = this.core_version().unwrap_or(CoreVersion::MIN_SUPPORTED);
            let mut old_cmp = old.clone();
            old_cmp.mode = new.mode;
            let config_changed = this.render_config(&old_cmp, version).config
                != this.render_config(&new, version).config;
            if config_changed {
                this.request_reload();
            } else if old.system_proxy != new.system_proxy
                || old.sysproxy_bypass != new.sysproxy_bypass
            {
                this.apply_sysproxy();
            }
        });
        Ok(())
    }

    pub fn set_mode(self: &Arc<Self>, mode: ProxyMode) {
        self.update_settings(|s| s.mode = mode);
    }
}
