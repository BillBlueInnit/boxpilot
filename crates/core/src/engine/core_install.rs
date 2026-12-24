use super::*;

impl Engine {
    pub async fn refresh_core_version(&self) {
        let core = self.core_path();
        let detected = if let Some(host) = &self.host {
            let v = host.version();
            Some((v, v.to_string()))
        } else if core.is_file() {
            process::detect_version_full(&core).await.ok()
        } else {
            None
        };
        self.with(|s| {
            s.core_version = detected.as_ref().map(|(v, _)| *v);
            s.core_version_full = detected.map(|(_, full)| full);
        });
        self.emit(Event::CoreInfo);
    }

    fn set_download(&self, d: CoreDownloadState) {
        self.with(|s| s.download = d);
        self.emit(Event::CoreDownload);
    }

    fn download_routes(&self) -> Vec<Route> {
        if self.status().is_running() {
            vec![Route::Proxy(self.mixed_proxy_url()), Route::Direct]
        } else {
            vec![Route::Direct]
        }
    }

    async fn find_release(&self) -> Result<(Release, Route)> {
        let prerelease = self.settings().core_prerelease;
        let mut last = anyhow!("no route");
        for route in self.download_routes() {
            let client = fetch::client(&route, Duration::from_secs(20), "BoxPilot")?;
            match core_download::latest_release(&client, prerelease).await {
                Ok(r) => return Ok((r, route)),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// Looks up the newest sing-box release on GitHub.
    pub fn check_core_update(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let Ok(_guard) = this.core_install.try_lock() else {
                return;
            };
            this.set_download(CoreDownloadState::Checking);
            this.refresh_core_version().await;
            match this.find_release().await {
                Ok((r, _)) => {
                    let installed = this.core_version_display();
                    let state = match installed.as_deref() {
                        Some(inst) => {
                            let up_to_date = match CoreVersion::compare_semver(inst, &r.version) {
                                Some(ord) => ord != std::cmp::Ordering::Less,
                                None => inst.eq_ignore_ascii_case(&r.version),
                            };
                            if up_to_date {
                                CoreDownloadState::UpToDate(inst.to_string())
                            } else {
                                CoreDownloadState::Available(r.version.clone())
                            }
                        }
                        None => CoreDownloadState::Available(r.version.clone()),
                    };
                    this.with(|s| s.latest_release = Some(r));
                    this.set_download(state);
                }
                Err(e) => this.set_download(CoreDownloadState::Failed(format!("{e:#}"))),
            }
        });
    }

    /// Downloads and installs the newest core (restarting the running one).
    pub fn install_core(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let Ok(_guard) = this.core_install.try_lock() else {
                return;
            };
            if let Err(e) = this.install_core_async().await {
                let msg = format!("{e:#}");
                this.log_app(LogLevel::Error, format!("core download failed: {msg}"));
                this.set_download(CoreDownloadState::Failed(msg.clone()));
                this.notice(
                    NoticeKind::Error,
                    Msg::new("notice.core_download_failed").arg(&msg),
                );
            }
        });
    }

    async fn install_core_async(self: &Arc<Self>) -> Result<()> {
        anyhow::ensure!(self.host.is_none(), "the embedded core cannot be replaced");
        self.set_download(CoreDownloadState::Checking);
        let (release, route) = self.find_release().await?;
        let mirror = self.settings().github_mirror;
        let client = fetch::client(&route, Duration::from_secs(600), "BoxPilot")?;
        self.log_app(
            LogLevel::Info,
            format!("downloading {} via {}", release.asset_name, route.label()),
        );
        let mut last_emit = Instant::now();
        let data = core_download::download_to_file(&client, &release, &mirror, |done, total| {
            if last_emit.elapsed() > Duration::from_millis(100) || done == total {
                last_emit = Instant::now();
                self.set_download(CoreDownloadState::Downloading { done, total });
            }
        })
        .await?;
        self.set_download(CoreDownloadState::Installing);
        let dest = self.paths().core_dir.clone();
        let stage_dir = dest.clone();
        let name = release.asset_name.clone();
        let staged = tokio::task::spawn_blocking(move || {
            core_download::stage_archive(&name, data, &stage_dir)
        })
        .await??;
        let candidate = staged.path().join(core_download::transaction::BINARY);
        let (version, full) = process::detect_version_full(&candidate).await?;
        anyhow::ensure!(
            full == release.version.trim_start_matches('v'),
            "downloaded core reports {full}, expected {}",
            release.version
        );
        anyhow::ensure!(
            version >= CoreVersion::MIN_SUPPORTED,
            "unsupported downloaded core {full}"
        );
        let mut slot = self.proc.lock().await;
        let was_running = slot.is_some();
        let old_path = self.settings().core_path;
        let tx = core_download::transaction::Transaction::prepare(&dest, staged.path(), &old_path)?;
        let start_new = was_running || (self.settings().auto_start_core && self.total_nodes() > 0);
        if was_running {
            self.stop_locked(&mut slot, true).await;
        }
        let result = async {
            tx.replace(staged.path())?;
            if start_new {
                let installed = self.paths().default_core_path();
                self.start_with_core(&mut slot, Some((&installed, version)))
                    .await?;
            }
            let _commit = crate::lock(&self.settings_commit);
            let mut settings = self.settings();
            anyhow::ensure!(
                settings.core_path == old_path,
                "core selection changed during installation"
            );
            if !old_path.is_empty() {
                settings.core_path.clear();
                self.store.save_settings(&settings)?;
                self.with(|s| s.settings.core_path.clear());
            }
            tx.commit()
        }
        .await;
        if let Err(err) = result {
            if slot.is_some() {
                self.stop_locked(&mut slot, false).await;
            }
            tx.rollback(|previous| self.restore_core_selection(previous))
                .with_context(|| {
                    format!("install failed ({err:#}); could not restore previous core")
                })?;
            self.refresh_core_version().await;
            if was_running {
                self.start_locked(&mut slot).await.with_context(|| {
                    format!(
                        "install failed ({err:#}); previous core restored but could not restart"
                    )
                })?;
            }
            return Err(err);
        }
        self.with(|s| {
            s.core_version = Some(version);
            s.core_version_full = Some(full.clone());
        });
        self.emit(Event::CoreInfo);
        self.emit(Event::Settings);
        self.set_download(CoreDownloadState::UpToDate(full.clone()));
        self.notice(
            NoticeKind::Success,
            Msg::new("notice.core_installed").arg(&full),
        );
        Ok(())
    }

    pub(super) fn restore_core_selection(&self, previous: &str) -> Result<()> {
        if previous.is_empty() {
            return Ok(());
        }
        let _commit = crate::lock(&self.settings_commit);
        let mut settings = self.settings();
        if settings.core_path.is_empty() {
            settings.core_path = previous.into();
            self.store.save_settings(&settings)?;
            self.with(|s| s.settings.core_path = previous.into());
            self.emit(Event::Settings);
        }
        Ok(())
    }
}
