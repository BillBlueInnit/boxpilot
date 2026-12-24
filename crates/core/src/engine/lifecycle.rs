use super::*;

impl Engine {
    /// Runs once after the UI is up: cleans stale state, auto-starts the core,
    /// refreshes subscriptions flagged "update on start" and starts the scheduler.
    pub fn startup(self: &Arc<Self>) {
        self.startup_with_login(false);
    }

    /// The desktop app passes true only for its registered --autostart invocation.
    pub fn startup_with_login(self: &Arc<Self>, from_login: bool) {
        if self.host.is_none() {
            self.rt.spawn(self.clone().custom_rules_loop());
        }
        self.rt.spawn(self.clone().auto_loop());
        let this = self.clone();
        self.rt.spawn(async move {
            let s = this.settings();
            if this.host.is_none() && !this.isolated {
                this.clean_up_after_crash(from_login, &s);
            }
            if this.host.is_none() && s.launch_at_login {
                this.apply_launch_at_login(true);
            }
            this.refresh_core_version().await;

            let had_nodes = this.total_nodes() > 0;
            let autostart =
                s.auto_start_core && this.host.as_ref().is_none_or(|h| h.can_autostart());
            if autostart && had_nodes && this.core_installed() {
                let _ = this.start_async().await;
            }
            let ids: Vec<String> = this.with(|st| {
                st.subs
                    .iter()
                    .filter(|x| {
                        x.enabled && x.is_remote() && (x.update_on_start || x.last_update.is_none())
                    })
                    .map(|x| x.id.clone())
                    .collect()
            });
            if !ids.is_empty() {
                this.log_app(
                    LogLevel::Info,
                    format!("updating {} subscription(s) on startup", ids.len()),
                );
                this.update_many(ids, true).await;
            }
            if autostart
                && !this.status().is_running()
                && !had_nodes
                && this.total_nodes() > 0
                && this.core_installed()
            {
                let _ = this.start_async().await;
            }
            if !this.status().is_running() {
                // Otherwise the core start already did it.
                this.refresh_countries();
            }
            this.scheduler().await;
        });
    }

    /// Desktop: what a crashed session left behind.
    fn clean_up_after_crash(&self, from_login: bool, settings: &Settings) {
        // A core from a crashed session would hold the ports; stop it.
        if let Some(pid) = std::fs::read_to_string(self.pid_file())
            .ok()
            .and_then(|p| p.trim().parse().ok())
        {
            sys::kill_stale_core(pid);
            let _ = std::fs::remove_file(self.pid_file());
        }
        if let Err(err) = core_download::transaction::recover(&self.paths().core_dir, |old| {
            self.restore_core_selection(old)
        }) {
            self.log_app(
                LogLevel::Error,
                format!("could not recover previous core: {err:#}"),
            );
        }
        // Restore any owned changes first; only the explicit Windows login
        // preference may then disable a proxy we did not install.
        if let Err(e) =
            sys::proxy::restore_at_startup(&self.sysproxy_marker(), from_login, settings)
        {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.sysproxy_failed").arg(format!("{e:#}")),
            );
        }
        // Likewise the DNS settings TUN took over on macOS.
        self.restore_dns();
    }

    /// Stops the core and restores the system proxy. Blocks; call on quit.
    pub fn shutdown_blocking(&self) {
        let fut = async {
            let mut slot = self.proc.lock().await;
            self.stop_locked(&mut slot, false).await;
        };
        if Handle::try_current().is_ok() {
            tokio::task::block_in_place(|| self.rt.block_on(fut));
        } else {
            self.rt.block_on(fut);
        }
    }

    pub fn start(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let _ = this.start_async().await;
        });
    }

    /// Back to a fresh install for the chosen parts: stops the core (restoring
    /// the system proxy), removes login start when settings go, and deletes
    /// the files. Nothing is saved afterwards; the caller restarts the app.
    pub fn reset_blocking(&self, scope: ResetScope) {
        {
            let _writer = self.subscription_writer();
            let _settings = crate::lock(&self.settings_commit);
            self.store.freeze();
        }
        self.shutdown_blocking();
        let paths = &self.store.paths;
        let remove = |path: PathBuf| {
            let result = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            if let Err(e) = result.or_else(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    Ok(())
                } else {
                    Err(e)
                }
            }) {
                log::warn!("reset: could not remove {}: {e}", path.display());
            }
        };
        if scope.settings && self.host.is_none() && !self.isolated {
            if let Err(e) = sys::set_launch_at_login(APP_NAME, None) {
                log::warn!("reset: could not remove login start: {e:#}");
            }
            if sys::elevated_login_task_exists(APP_NAME)
                && let Err(e) = sys::set_elevated_login_task(APP_NAME, None)
            {
                log::warn!("reset: could not remove the elevated login task: {e:#}");
            }
        }
        if scope.settings {
            remove(paths.settings_file());
            remove(paths.root.join("settings.broken.json"));
            remove(paths.custom_rules_file());
            remove(paths.group_edit_file());
            remove(paths.custom_rule_groups_file());
        }
        if scope.subscriptions {
            remove(paths.subs_file());
            remove(paths.subs_dir.clone());
        }
        if scope.rule_sets {
            // Text groups and their recovery record belong to the user's
            // custom rules, independent of downloaded service providers.
            remove(paths.rules_file());
            remove(paths.rules_dir());
        }
        if scope.caches {
            if self.sysproxy_marker().exists() || self.dns_marker().exists() {
                // Keep outstanding recovery records across a cache reset.
                if let Ok(entries) = std::fs::read_dir(&paths.run_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path != self.sysproxy_marker() && path != self.dns_marker() {
                            remove(path);
                        }
                    }
                }
            } else {
                remove(paths.run_dir.clone());
            }
            remove(paths.root.join("geoip"));
        }
        log::info!("reset: {scope:?}");
    }

    pub fn stop(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let mut slot = this.proc.lock().await;
            this.stop_locked(&mut slot, false).await;
        });
    }

    pub fn restart(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let _ = this.restart_async().await;
        });
    }

    pub async fn start_async(self: &Arc<Self>) -> Result<()> {
        let mut slot = self.proc.lock().await;
        self.start_locked(&mut slot).await
    }

    pub async fn restart_async(self: &Arc<Self>) -> Result<()> {
        let mut slot = self.proc.lock().await;
        if slot.is_some() {
            self.log_app(LogLevel::Info, "reloading core");
            self.stop_locked(&mut slot, true).await;
        }
        self.start_locked(&mut slot).await
    }

    pub(super) async fn start_locked(self: &Arc<Self>, slot: &mut Option<Running>) -> Result<()> {
        self.start_with_core(slot, None).await
    }

    pub(super) async fn start_with_core(
        self: &Arc<Self>,
        slot: &mut Option<Running>,
        candidate: Option<(&Path, CoreVersion)>,
    ) -> Result<()> {
        if slot.is_some() {
            return Ok(());
        }
        self.set_status(CoreStatus::Starting);
        match self.launch(slot, candidate).await {
            Ok(()) => Ok(()),
            Err(e) => {
                let msg = format!("{e:#}");
                self.log_app(LogLevel::Error, format!("start failed: {msg}"));
                self.clear_sysproxy();
                self.restore_dns();
                self.set_status(CoreStatus::Failed(CoreFailure::from_error(&e)));
                Err(e)
            }
        }
    }

    pub(super) async fn launch(
        self: &Arc<Self>,
        slot: &mut Option<Running>,
        candidate: Option<(&Path, CoreVersion)>,
    ) -> Result<()> {
        let settings = self.settings();
        let (version, built, generation) = match self.host.clone() {
            Some(host) => {
                let version = host.version();
                self.with(|s| {
                    s.core_version = Some(version);
                    s.core_version_full = Some(version.to_string());
                });
                let built = self.prepare_config(&settings, version).await?;
                // Errors from an earlier run must not explain this one.
                self.with(|s| s.last_error = None);
                let (exit_tx, mut exit_rx) = oneshot::channel();
                *crate::lock(&self.host_exit) = Some(exit_tx);
                host.start(serde_json::to_string(&built.config)?)
                    .await
                    .context("could not start the core")?;
                let ready = self.wait_ready(|| exit_rx.try_recv().ok()).await;
                if let Err(e) = ready {
                    host.stop().await;
                    return Err(e);
                }
                let (generation, kill_rx) = self.next_run(slot);
                self.rt.spawn(
                    self.clone()
                        .watch_hosted(host, exit_rx, kill_rx, generation),
                );
                (version, built, generation)
            }
            None => {
                let core = candidate
                    .map(|(path, _)| path.to_owned())
                    .unwrap_or_else(|| self.core_path());
                if !core.is_file() {
                    bail!(CoreFailure::Missing);
                }
                let version = match candidate.map(|(_, v)| v).or_else(|| self.core_version()) {
                    Some(v) => v,
                    None => {
                        let (v, full) = process::detect_version_full(&core).await?;
                        self.with(|s| {
                            s.core_version = Some(v);
                            s.core_version_full = Some(full);
                        });
                        self.emit(Event::CoreInfo);
                        v
                    }
                };
                if version < CoreVersion::MIN_SUPPORTED {
                    bail!(
                        "sing-box {version} is too old; {} or newer is required",
                        CoreVersion::MIN_SUPPORTED
                    );
                }
                if settings.tun_enabled && !(sys::is_elevated() || sys::core_tun_privileged(&core))
                {
                    bail!(CoreFailure::TunPermission);
                }
                let built = self.prepare_config(&settings, version).await?;
                let run_dir = self.store.paths.run_dir.clone();
                let cfg_path = self.store.paths.config_file();
                process::check_config(&core, &cfg_path, &run_dir)
                    .await
                    .context("invalid configuration")?;

                let mut child = process::spawn_core(&core, &cfg_path, &run_dir)?;
                if let Some(pid) = child.id() {
                    let _ = std::fs::write(self.pid_file(), pid.to_string());
                }
                #[cfg(windows)]
                if let (Some(job), Some(h)) = (&self.job, child.raw_handle()) {
                    job.assign(h);
                }
                // Errors from an earlier run must not explain this one.
                self.with(|s| s.last_error = None);
                for pipe in [
                    child
                        .stdout
                        .take()
                        .map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
                    child
                        .stderr
                        .take()
                        .map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
                ]
                .into_iter()
                .flatten()
                {
                    let this = Arc::downgrade(self);
                    process::pipe_lines(pipe, move |line| {
                        if let Some(e) = this.upgrade() {
                            e.push_log(line);
                        }
                    });
                }

                let ready = self
                    .wait_ready(|| match child.try_wait() {
                        Ok(Some(status)) => Some(status.to_string()),
                        Ok(None) => None,
                        Err(e) => Some(e.to_string()),
                    })
                    .await;
                if let Err(e) = ready {
                    process::terminate(&mut child).await;
                    return Err(e);
                }
                let (generation, kill_rx) = self.next_run(slot);
                self.rt
                    .spawn(self.clone().watch(child, kill_rx, generation));
                (version, built, generation)
            }
        };

        if let Err(e) = self.api().set_mode(settings.mode.as_str()).await {
            self.log_app(LogLevel::Warn, format!("could not set mode: {e:#}"));
        }
        self.set_status(CoreStatus::Running);
        self.log_app(
            LogLevel::Info,
            format!("sing-box {version} running with {} nodes", built.node_count),
        );
        self.apply_sysproxy();
        self.sync_tun_dns();
        self.spawn_traffic(generation);
        if self.host.is_some() {
            self.spawn_core_logs(generation);
        }
        self.wake_auto.notify_one();
        self.spawn_rule_set_maintenance(
            generation,
            built.rule_sets,
            !built.missing_rule_sets.is_empty(),
        );
        let _ = self.refresh_proxies_async().await;
        // Exit checks go through the core, so they run once it is up.
        self.refresh_countries();
        Ok(())
    }

    /// Waits for the Clash API to answer; `exited` reports a core that died meanwhile.
    async fn wait_ready(&self, mut exited: impl FnMut() -> Option<String>) -> Result<()> {
        let api = self.api();
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = exited() {
                tokio::time::sleep(Duration::from_millis(200)).await;
                bail!("sing-box exited ({status}) {}", self.last_core_error());
            }
            if api.version().await.is_ok() {
                return Ok(());
            }
            if Instant::now() > deadline {
                bail!(
                    "sing-box did not become ready in time. {}",
                    self.last_core_error()
                );
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }

    /// Records a newly running core in `slot`: its generation and stop channel.
    fn next_run(
        &self,
        slot: &mut Option<Running>,
    ) -> (u64, oneshot::Receiver<oneshot::Sender<()>>) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (kill_tx, kill_rx) = oneshot::channel();
        *slot = Some(Running {
            kill: kill_tx,
            generation,
        });
        self.active.store(generation, Ordering::SeqCst);
        (generation, kill_rx)
    }

    async fn watch(
        self: Arc<Self>,
        mut child: Child,
        mut kill_rx: oneshot::Receiver<oneshot::Sender<()>>,
        generation: u64,
    ) {
        tokio::select! {
            status = child.wait() => {
                // Release a pending stop request before taking the lock.
                drop(kill_rx);
                let code = status.map(|s| s.to_string()).unwrap_or_else(|e| e.to_string());
                self.exited_unexpectedly(generation, code).await;
            }
            req = &mut kill_rx => {
                process::terminate(&mut child).await;
                let _ = std::fs::remove_file(self.pid_file());
                if let Ok(done) = req {
                    let _ = done.send(());
                }
            }
        }
    }

    async fn watch_hosted(
        self: Arc<Self>,
        host: Arc<dyn CoreHost>,
        mut exit_rx: oneshot::Receiver<String>,
        mut kill_rx: oneshot::Receiver<oneshot::Sender<()>>,
        generation: u64,
    ) {
        tokio::select! {
            reason = &mut exit_rx => {
                drop(kill_rx);
                let reason = reason.unwrap_or_else(|_| "stopped".into());
                self.exited_unexpectedly(generation, reason).await;
            }
            req = &mut kill_rx => {
                // Our own stop: the host's exit report is expected, not a crash.
                crate::lock(&self.host_exit).take();
                host.stop().await;
                if let Ok(done) = req {
                    let _ = done.send(());
                }
            }
        }
    }

    async fn exited_unexpectedly(self: &Arc<Self>, generation: u64, code: String) {
        let mut slot = self.proc.lock().await;
        if slot.as_ref().map(|r| r.generation) != Some(generation) {
            return;
        }
        *slot = None;
        self.active.store(0, Ordering::SeqCst);
        self.clear_sysproxy();
        self.restore_dns();
        tokio::time::sleep(Duration::from_millis(200)).await;
        let msg = format!(
            "sing-box exited unexpectedly ({code}). {}",
            self.last_core_error()
        );
        self.log_app(LogLevel::Error, &msg);
        self.set_status(CoreStatus::Failed(CoreFailure::Other(msg.clone())));
        self.notice(NoticeKind::Error, Msg::new("notice.core_exited").arg(msg));
        // Bring it back, but at most 3 times in 10 minutes. A revoked VPN is the
        // user's (or another VPN app's) decision, so an embedded core stays down.
        if self.host.is_some() {
            return;
        }
        let recent = self.with(|s| {
            s.crashes.retain(|t| t.elapsed() < Duration::from_secs(600));
            s.crashes.push(Instant::now());
            s.crashes.len()
        });
        if recent <= 3 {
            let this = self.clone();
            self.rt.spawn(async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                if matches!(this.status(), CoreStatus::Failed(_)) {
                    this.log_app(LogLevel::Info, "restarting the core after it exited");
                    // Not awaited here: the start future spawns this watcher.
                    this.start();
                }
            });
        }
    }

    pub(super) async fn stop_locked(&self, slot: &mut Option<Running>, keep_sysproxy: bool) {
        if slot.is_some() {
            self.set_status(CoreStatus::Stopping);
        }
        if !keep_sysproxy {
            self.clear_sysproxy();
            self.restore_dns();
        }
        if let Some(r) = slot.take() {
            self.active.store(0, Ordering::SeqCst);
            let (tx, rx) = oneshot::channel();
            if r.kill.send(tx).is_ok() {
                let _ = tokio::time::timeout(Duration::from_secs(5), rx).await;
            }
            self.with(|s| s.groups.clear());
            self.emit(Event::Proxies);
        }
        self.set_status(CoreStatus::Stopped);
    }

    fn spawn_traffic(self: &Arc<Self>, generation: u64) {
        let this = self.clone();
        self.rt.spawn(async move {
            let api = this.api();
            while this.active.load(Ordering::SeqCst) == generation {
                let _ = api
                    .stream_traffic(|t| {
                        if this.active.load(Ordering::SeqCst) != generation {
                            return false;
                        }
                        this.with(|s| s.traffic = t);
                        this.emit(Event::Traffic(t));
                        true
                    })
                    .await;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }

    /// The embedded core's log, read through the Clash API. With recording off only
    /// errors are read, so a failure can still be explained.
    fn spawn_core_logs(self: &Arc<Self>, generation: u64) {
        let this = self.clone();
        self.rt.spawn(async move {
            let api = this.api();
            while this.active.load(Ordering::SeqCst) == generation {
                let s = this.settings();
                let level = if !s.record_logs {
                    "error"
                } else {
                    match s.log_level.as_str() {
                        "trace" | "debug" => "debug",
                        "warn" | "warning" => "warning",
                        "error" | "fatal" | "panic" => "error",
                        _ => "info",
                    }
                };
                let _ = api
                    .stream_logs(level, |entry| {
                        if this.active.load(Ordering::SeqCst) != generation {
                            return false;
                        }
                        let level = match entry.level.as_str() {
                            "debug" => LogLevel::Debug,
                            "warning" => LogLevel::Warn,
                            "error" => LogLevel::Error,
                            _ => LogLevel::Info,
                        };
                        // Drop the "[connection-id duration]" prefix, as for the desktop's stdout.
                        let mut msg = entry.payload.trim();
                        if msg.starts_with('[')
                            && let Some(end) = msg.find(']')
                        {
                            msg = msg[end + 1..].trim_start();
                        }
                        this.push_core_line(LogLine::app(level, msg));
                        // A changed level or recording switch takes effect on the next stream.
                        this.settings().record_logs == s.record_logs
                            && this.settings().log_level == s.log_level
                    })
                    .await;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }
}
