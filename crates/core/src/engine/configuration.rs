use super::*;

impl Engine {
    /// Renders the configuration (fetching missing rule-sets first) and writes it to disk.
    pub(super) async fn prepare_config(
        &self,
        settings: &Settings,
        version: CoreVersion,
    ) -> Result<BuiltConfig> {
        let mut built = self.render_config(settings, version);
        if !built.missing_rule_sets.is_empty() {
            let n = self
                .download_rule_sets(&built.missing_rule_sets, &[Route::Direct])
                .await;
            if n > 0 {
                built = self.render_config(settings, version);
            }
            if !built.missing_rule_sets.is_empty() {
                let tags: Vec<&str> = built
                    .missing_rule_sets
                    .iter()
                    .map(|r| r.tag.as_str())
                    .collect();
                self.log_app(
                    LogLevel::Warn,
                    format!(
                        "starting without rule-sets {} (will retry through the proxy)",
                        tags.join(", ")
                    ),
                );
            }
        }
        for w in &built.warnings {
            self.log_app(LogLevel::Warn, format!("custom rules: {w}"));
        }
        let unsupported = self.with(|s| s.meta.unsupported);
        if unsupported > 0 {
            self.log_app(
                LogLevel::Warn,
                format!(
                    "left out {unsupported} node(s) whose protocol this core build does not include"
                ),
            );
        }
        let cfg_path = self.store.paths.config_file();
        crate::store::write_atomic(&cfg_path, &serde_json::to_vec_pretty(&built.config)?)?;
        Ok(built)
    }

    pub(super) fn rules_dir(&self) -> PathBuf {
        self.store.paths.rules_dir()
    }

    /// Downloads rule-sets into the local cache, trying each route in order.
    /// Returns how many were saved.
    async fn download_rule_sets(&self, specs: &[RuleSetSpec], routes: &[Route]) -> usize {
        let dir = self.rules_dir();
        let _ = std::fs::create_dir_all(&dir);
        let mirror = self.settings().github_mirror.trim().to_string();
        let results: Vec<bool> = futures_util::stream::iter(specs.iter().cloned())
            .map(|spec| {
                let dir = dir.clone();
                let mirror = mirror.clone();
                async move {
                    let url = if !mirror.is_empty()
                        && (spec.url.starts_with("https://raw.githubusercontent.com/")
                            || spec.url.starts_with("https://github.com/"))
                    {
                        format!("{mirror}{}", spec.url)
                    } else {
                        spec.url.clone()
                    };
                    for route in routes {
                        let Ok(client) = fetch::client(route, Duration::from_secs(20), "BoxPilot")
                        else {
                            continue;
                        };
                        let resp = match client
                            .get(&url)
                            .send()
                            .await
                            .and_then(|r| r.error_for_status())
                        {
                            Ok(r) => r,
                            Err(e) => {
                                log::warn!(
                                    "rule-set {} via {}: {}",
                                    spec.tag,
                                    route.label(),
                                    e.without_url()
                                );
                                continue;
                            }
                        };
                        match fetch::bounded_body(resp, 64 * 1024 * 1024).await {
                            Ok(b) if !b.is_empty() => {
                                let path = rule_set_file(&dir, &spec.tag);
                                if crate::store::write_atomic(&path, &b).is_ok() {
                                    return true;
                                }
                            }
                            _ => {}
                        }
                    }
                    false
                }
            })
            .buffer_unordered(4)
            .collect()
            .await;
        let n = results.iter().filter(|ok| **ok).count();
        if n > 0 {
            self.log_app(LogLevel::Info, format!("downloaded {n} rule-set(s)"));
        }
        n
    }

    /// While the core runs: fetch rule-sets that were missing at start (through the
    /// proxy, then reload) and refresh cached ones older than three days. sing-box
    /// reloads local rule-set files by itself when they change.
    pub(super) fn spawn_rule_set_maintenance(
        self: &Arc<Self>,
        generation: u64,
        wanted: Vec<RuleSetSpec>,
        had_missing: bool,
    ) {
        let this = self.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let alive = |this: &Arc<Self>| this.active.load(Ordering::SeqCst) == generation;
            if !alive(&this) {
                return;
            }
            let dir = this.rules_dir();
            let proxy = Route::Proxy(this.mixed_proxy_url());
            let routes = if this.settings().ruleset_via_proxy {
                vec![proxy, Route::Direct]
            } else {
                vec![Route::Direct, proxy]
            };
            if had_missing {
                let missing: Vec<RuleSetSpec> = wanted
                    .iter()
                    .filter(|r| !rule_set_file(&dir, &r.tag).is_file())
                    .cloned()
                    .collect();
                if this.download_rule_sets(&missing, &routes).await > 0 && alive(&this) {
                    this.request_reload();
                    return;
                }
            }
            let stale_after = Duration::from_secs(3 * 86400);
            let stale: Vec<RuleSetSpec> = wanted
                .into_iter()
                .filter(|r| {
                    std::fs::metadata(rule_set_file(&dir, &r.tag))
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age > stale_after)
                })
                .collect();
            if !stale.is_empty() && alive(&this) {
                this.download_rule_sets(&stale, &routes).await;
            }
        });
    }

    pub(super) fn render_config(&self, settings: &Settings, version: CoreVersion) -> BuiltConfig {
        // An embedded core always runs as the platform's VPN.
        let mobile;
        let settings = if self.host.is_some() {
            mobile = Settings {
                tun_enabled: true,
                ..settings.clone()
            };
            &mobile
        } else {
            settings
        };
        let rules_dir = self.rules_dir();
        let mut skipped = 0usize;
        let built = self.with(|st| {
            let supported: HashMap<&str, Vec<Node>> = match &self.host {
                Some(host) => st
                    .nodes
                    .iter()
                    .map(|(id, nodes)| {
                        let kept: Vec<Node> = nodes
                            .iter()
                            .filter(|n| host.supports(&n.protocol))
                            .cloned()
                            .collect();
                        skipped += nodes.len() - kept.len();
                        (id.as_str(), kept)
                    })
                    .collect(),
                None => HashMap::new(),
            };
            let groups = st
                .subs
                .iter()
                .filter(|s| s.enabled)
                .map(|s| NodeGroup {
                    name: if s.name.is_empty() {
                        "Subscription"
                    } else {
                        &s.name
                    },
                    nodes: match &self.host {
                        Some(_) => supported
                            .get(s.id.as_str())
                            .map(Vec::as_slice)
                            .unwrap_or(&[]),
                        None => st.nodes.get(&s.id).map(Vec::as_slice).unwrap_or(&[]),
                    },
                })
                .collect();
            build_config_with_countries(
                &BuildInput {
                    settings,
                    groups,
                    version,
                    rule_set_dir: Some(&rules_dir),
                    providers: &st.providers,
                    custom_groups: &st.custom_groups,
                },
                &st.countries,
            )
        });
        // Portable builds may be run without installing the Linux package.
        // Keep native DNS on resolved hosts without the device hook: queries
        // bound to a physical interface can otherwise bypass TUN entirely.
        #[cfg(target_os = "linux")]
        let built = {
            let mut built = built;
            if settings.tun_enabled
                && version.at_least(1, 14)
                && Path::new("/run/systemd/resolve/stub-resolv.conf").exists()
                && !sys::tun_dns_hook_installed()
                && let Some(inbounds) = built.config["inbounds"].as_array_mut()
            {
                for tun in inbounds.iter_mut().filter(|i| i["type"] == "tun") {
                    tun["dns_mode"] = serde_json::json!("hijack");
                }
            }
            built
        };
        // With TUN, macOS asks the core for DNS (see `sync_tun_dns`); the
        // core's own system-resolver lookups go to the network's DNS server.
        #[cfg(target_os = "macos")]
        let built = {
            let mut built = built;
            if self.host.is_none()
                && settings.tun_enabled
                && let Some(upstream) = self.upstream_dns()
            {
                crate::config::use_upstream_for_local_dns(&mut built.config, upstream);
            }
            built
        };
        let mut meta = BuildMeta {
            unsupported: skipped,
            priority_groups: built
                .priority_groups
                .iter()
                .map(|(id, t)| (t.clone(), id.clone()))
                .collect(),
            restricted_members: built.restricted_members.clone(),
            rule_groups: built
                .provider_groups
                .iter()
                .map(|(id, tag)| (tag.clone(), id.clone()))
                .collect(),
            custom_rule_groups: built
                .custom_rule_groups
                .iter()
                .map(|(id, tag)| (tag.clone(), id.clone()))
                .collect(),
            ..BuildMeta::default()
        };
        for ob in built
            .config
            .get("outbounds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .chain(
                built
                    .config
                    .get("endpoints")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten(),
            )
        {
            let tag = ob["tag"].as_str().unwrap_or_default().to_string();
            let ty = ob["type"].as_str().unwrap_or_default().to_string();
            if (ty == "selector" || ty == "urltest") && !crate::config::is_probe_tag(&tag) {
                meta.groups.push(tag.clone());
            }
            meta.types.insert(tag, ty);
        }
        self.with(|s| s.meta = meta);
        built
    }

    /// The configuration that would be used right now (for "export config").
    pub fn preview_config(&self) -> Value {
        let settings = self.settings();
        let version = self.core_version().unwrap_or(CoreVersion {
            major: 1,
            minor: 14,
            patch: 0,
        });
        self.render_config(&settings, version).config
    }

    pub(super) fn current_config_json(&self) -> Value {
        let settings = self.settings();
        let version = self.core_version().unwrap_or(CoreVersion::MIN_SUPPORTED);
        self.render_config(&settings, version).config
    }

    /// Reloads the core once changes settle: a burst (toggling several
    /// subscriptions, updates finishing together) costs one reload, and none
    /// when the config ends up as it was. Every reload drops all connections.
    pub(super) fn request_reload(self: &Arc<Self>) {
        let ticket = self.reload_ticket.fetch_add(1, Ordering::SeqCst) + 1;
        let this = self.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(RELOAD_DEBOUNCE).await;
            if this.reload_ticket.load(Ordering::SeqCst) == ticket {
                this.reload_if_config_changed().await;
            }
        });
    }

    async fn reload_if_config_changed(self: &Arc<Self>) {
        // The mode is switched live through the API, so the start-up default
        // in the file may differ without the core needing a reload.
        let comparable = |mut v: Value| {
            if let Some(api) = v
                .pointer_mut("/experimental/clash_api")
                .and_then(Value::as_object_mut)
            {
                api.remove("default_mode");
            }
            v
        };
        // Rendering is cheap; compare against the config the core runs with.
        let running = std::fs::read(self.store.paths.config_file())
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map(comparable);
        if running != Some(comparable(self.current_config_json())) {
            self.reload_if_running().await;
        }
    }

    async fn reload_if_running(self: &Arc<Self>) {
        if self.status().is_running() {
            let _ = self.restart_async().await;
        }
    }
}
