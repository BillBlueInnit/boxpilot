use super::*;

impl Engine {
    pub fn rule_providers(&self) -> Vec<RuleProvider> {
        self.with(|s| s.providers.clone())
    }

    fn save_providers(&self) {
        let _save = crate::lock(&self.list_save);
        let providers = self.rule_providers();
        if let Err(e) = self.store.save_rule_providers(&providers) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
        self.emit(Event::RuleProviders);
    }

    /// Adds or replaces a rule provider and fetches it.
    pub fn save_rule_provider(self: &Arc<Self>, mut p: RuleProvider) -> String {
        if p.id.is_empty() {
            p.id = new_id();
        }
        let id = p.id.clone();
        if let Err(e) = self.try_save_rule_provider(p) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
        id
    }

    pub fn try_save_rule_provider(self: &Arc<Self>, mut p: RuleProvider) -> Result<String> {
        if p.id.is_empty() {
            p.id = new_id();
        }
        let id = p.id.clone();
        let offline_remote = self.isolated && !self.status().is_running() && p.is_remote();
        let refetch = {
            let _save = crate::lock(&self.list_save);
            self.with(|s| -> Result<bool> {
                let mut next = s.providers.clone();
                let refetch = match next.iter_mut().find(|x| x.id == id) {
                    Some(slot) => {
                        let changed = slot.source != p.source
                            || slot.format != p.format
                            || slot.stored.is_none();
                        *slot = p;
                        changed
                    }
                    None => {
                        next.push(p);
                        true
                    }
                };
                next.sort_by_key(RuleProvider::priority_class);
                self.store.save_rule_providers(&next)?;
                s.providers = next;
                Ok(refetch)
            })?
        };
        self.emit(Event::RuleProviders);
        // An inline preset is usable immediately. Do not wait for an
        // optional download to change the rendered config a second time.
        self.request_reload();
        if refetch && !offline_remote {
            let this = self.clone();
            let id2 = id.clone();
            self.rt.spawn(async move {
                this.update_providers(vec![id2], false).await;
            });
        }
        self.wake_scheduler.notify_one();
        Ok(id)
    }

    /// Updates a rule-set's routing target and whether it uses an independent node group
    /// in a single save + debounced reload.
    pub fn set_rule_provider_target(self: &Arc<Self>, id: &str, target: String, own_group: bool) {
        if let Some(mut p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) {
            p.target = target;
            p.own_group = own_group && p.can_own_group();
            self.save_rule_provider(p);
        }
    }

    /// The Proxies-page group tag currently allocated to a rule-set, if it has one.
    pub fn rule_group_tag_for(&self, provider_id: &str) -> Option<String> {
        self.with(|s| {
            s.meta
                .rule_groups
                .iter()
                .find(|(_, id)| id.as_str() == provider_id)
                .map(|(tag, _)| tag.clone())
        })
    }

    /// Whether a curated service preset is currently present in rule providers.
    pub fn has_service_preset(&self, preset_id: &str) -> bool {
        self.with(|s| {
            s.providers
                .iter()
                .any(|p| p.preset.as_deref() == Some(preset_id))
        })
    }

    /// Adds a curated service from [`rules::SERVICE_PRESETS`] if not already present.
    pub fn add_service_preset(self: &Arc<Self>, preset_id: &str) -> Option<String> {
        let preset = rules::service_preset(preset_id)?;
        if let Some(existing) = self.with(|s| {
            s.providers
                .iter()
                .find(|p| p.preset.as_deref() == Some(preset_id))
                .map(|p| p.id.clone())
        }) {
            return Some(existing);
        }
        let geosite_url = self.settings().geosite_url;
        let mut p = preset.to_provider(&geosite_url, None);
        p.user_added = true;
        self.try_save_rule_provider(p)
            .map_err(|e| {
                self.notice(
                    NoticeKind::Error,
                    Msg::new("notice.save_failed").arg(format!("{e:#}")),
                );
            })
            .ok()
    }

    /// Removes a curated service preset from rule providers.
    pub fn remove_service_preset(self: &Arc<Self>, preset_id: &str) {
        let ids: Vec<String> = self.with(|s| {
            s.providers
                .iter()
                .filter(|p| p.preset.as_deref() == Some(preset_id))
                .map(|p| p.id.clone())
                .collect()
        });
        if !ids.is_empty() {
            self.remove_rule_providers(&ids);
        }
    }

    /// Applies a one-click routing profile: replaces only preset-managed rule-sets
    /// and fallback switches, preserving all custom rules and manually added rule-sets.
    pub fn apply_rule_profile(self: &Arc<Self>, profile: rules::RuleProfile) {
        if let Err(e) = self.try_apply_rule_profile(profile) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
    }

    /// Commit the base settings and provider list before retiring any old files.
    /// A synchronous write failure is returned directly to the editor.
    pub fn try_apply_rule_profile(self: &Arc<Self>, profile: rules::RuleProfile) -> Result<()> {
        let settings_guard = crate::lock(&self.settings_commit);
        let providers_guard = crate::lock(&self.list_save);
        let spec = profile.spec();
        let before = self.settings();
        let mut next = before.clone();
        next.bypass_cn = spec.bypass_cn;
        next.block_ads = spec.block_ads;
        next.final_direct = spec.final_direct;
        let previous = self.rule_providers();
        let geosite_url = &next.geosite_url;
        let (proposed, to_remove, to_fetch) = {
            let (old_presets, kept): (Vec<_>, Vec<_>) = previous
                .iter()
                .cloned()
                .partition(|p| p.preset.is_some() && !p.user_added);
            // Keep cached files & ids for presets that remain in the new profile.
            let mut reused_by_preset: HashMap<String, RuleProvider> = old_presets
                .into_iter()
                .filter_map(|p| p.preset.clone().map(|k| (k, p)))
                .collect();
            let mut next_presets = Vec::new();
            let mut fetch = Vec::new();
            for &(pid, own_group) in spec.services {
                if kept.iter().any(|p| p.preset.as_deref() == Some(pid)) {
                    continue;
                }
                let Some(sp) = rules::service_preset(pid) else {
                    continue;
                };
                if let Some(mut existing) = reused_by_preset.remove(pid) {
                    existing.enabled = true;
                    existing.target = sp.default_target.to_string();
                    existing.own_group = own_group && existing.can_own_group();
                    if existing.stored.is_none() {
                        fetch.push(existing.id.clone());
                    }
                    next_presets.push(existing);
                } else {
                    let p = sp.to_provider(geosite_url, Some(own_group));
                    fetch.push(p.id.clone());
                    next_presets.push(p);
                }
            }
            let removed: Vec<RuleProvider> = reused_by_preset.into_values().collect();
            next_presets.extend(kept);
            next_presets.sort_by_key(RuleProvider::priority_class);
            (next_presets, removed, fetch)
        };
        let changed = next != before;
        if changed {
            self.store.require_write(&self.paths().settings_file())?;
        }
        self.store.save_rule_providers(&proposed)?;
        if changed && let Err(error) = self.store.save_settings(&next) {
            self.store
                .save_rule_providers(&previous)
                .with_context(|| format!("could not roll back rule sets after {error:#}"))?;
            return Err(error);
        }
        self.with(|s| {
            s.providers = proposed;
            s.settings = next;
        });
        drop(providers_guard);
        drop(settings_guard);
        self.emit(Event::RuleProviders);
        if changed {
            self.emit(Event::Settings);
        }
        for p in &to_remove {
            if let Some(f) = crate::config::provider_file(&self.rules_dir(), p) {
                let _ = std::fs::remove_file(f);
            }
        }
        self.wake_scheduler.notify_one();
        // Removing a preset can change routing even if no settings changed
        // and there are no new downloads.
        self.request_reload();
        if !to_fetch.is_empty() && (!self.isolated || self.status().is_running()) {
            let this = self.clone();
            self.rt.spawn(async move {
                this.update_providers(to_fetch, true).await;
                this.request_reload();
            });
        }
        Ok(())
    }

    /// Which one-click profile currently matches settings and enabled preset rule-sets.
    pub fn active_rule_profile(&self) -> Option<rules::RuleProfile> {
        let s = self.settings();
        self.with(|st| {
            rules::RuleProfile::ALL.into_iter().find(|profile| {
                let spec = profile.spec();
                s.bypass_cn == spec.bypass_cn
                    && s.block_ads == spec.block_ads
                    && s.final_direct == spec.final_direct
                    && spec.services.iter().all(|(id, _)| {
                        st.providers
                            .iter()
                            .any(|p| p.enabled && p.preset.as_deref() == Some(id))
                    })
                    && st
                        .providers
                        .iter()
                        .filter(|p| p.enabled && !p.user_added)
                        .filter_map(|p| p.preset.as_deref())
                        .all(|id| spec.services.iter().any(|(pid, _)| *pid == id))
            })
        })
    }

    /// Simulates which rule layer and target a domain, URL, IP or process name hits.
    pub fn test_rule_match(&self, query: &str) -> Option<rules::RuleMatchResult> {
        let settings = self.settings();
        let custom_groups = self.custom_rule_groups();
        let providers = self.rule_providers();
        let rules_dir = self.rules_dir();
        let geo_path = self.geoip_file();
        let mut matched = rules::match_rule_query(
            query,
            &settings,
            &custom_groups,
            &providers,
            &rules_dir,
            |ip| {
                geo::lookup(&geo_path, &[ip])
                    .ok()
                    .and_then(|m| m.get(&ip).cloned())
                    .is_some_and(|c| c == "CN")
            },
        )?;
        if let rules::RuleMatchLayer::Priority { id } = &matched.layer
            && let Some(rule) = settings.routing.rules.iter().find(|r| &r.id == id)
        {
            let nodes = self.routing_nodes();
            use crate::routing::Output;
            match rule.output {
                Output::Proxy | Output::Group => {
                    let (key, target) = if rule.output == Output::Proxy {
                        ("auto".to_owned(), Some("proxy".to_owned()))
                    } else if let Some(id) = rule.pool_id.strip_prefix("rule:") {
                        (
                            rule.pool_id.clone(),
                            providers
                                .iter()
                                .find(|p| {
                                    p.id == id
                                        && p.enabled
                                        && p.own_group
                                        && p.can_own_group()
                                        && (p.is_ai()
                                            || crate::config::provider_file(&rules_dir, p)
                                                .is_some_and(|f| f.is_file()))
                                })
                                .map(|p| p.name.clone()),
                        )
                    } else {
                        (
                            format!("custom:{}", rule.pool_id),
                            custom_groups
                                .iter()
                                .find(|g| {
                                    g.id == rule.pool_id
                                        && g.enabled
                                        && g.own_group
                                        && g.can_own_group()
                                })
                                .map(|g| g.name.clone()),
                        )
                    };
                    let pool = settings.routing.pools.get(&key);
                    matched.target = target
                        .filter(|_| {
                            nodes.iter().any(|n| {
                                settings.routing.owner(&n.key).is_none()
                                    && pool.is_none_or(|p| p.accepts(n))
                            })
                        })
                        .unwrap_or_else(|| "reject".into());
                }
                Output::Fixed => {
                    matched.target = nodes
                        .iter()
                        .find(|n| n.key == rule.fixed)
                        .map_or_else(|| "reject".into(), |n| n.name.clone())
                }
                Output::Auto => {
                    let current = self.with(|s| {
                        s.groups
                            .iter()
                            .find(|g| s.meta.priority_groups.get(&g.name) == Some(id))
                            .map(|g| g.now.clone())
                    });
                    matched.target = if !nodes.iter().any(|n| settings.routing.eligible(rule, n)) {
                        "reject".into()
                    } else {
                        current
                            .or_else(|| settings.routing.named_pools.get(&rule.pool_id).cloned())
                            .unwrap_or_else(|| "Auto".into())
                    };
                }
                _ => {}
            }
        }
        if !settings.routing.is_empty()
            && !matches!(matched.layer, rules::RuleMatchLayer::Priority { .. })
        {
            let nodes = self.routing_nodes();
            let shared = |n: &&crate::routing::Candidate| settings.routing.owner(&n.key).is_none();
            let pool_key = match &matched.layer {
                rules::RuleMatchLayer::RuleSet { id, .. }
                    if !providers
                        .iter()
                        .any(|p| p.id == *id && p.own_group && p.can_own_group()) =>
                {
                    String::new()
                }
                rules::RuleMatchLayer::CustomGroup { id, .. } => format!("custom:{id}"),
                rules::RuleMatchLayer::RuleSet { id, .. } => format!("rule:{id}"),
                _ if matched.target.eq_ignore_ascii_case("auto")
                    || matched.target.eq_ignore_ascii_case("proxy") =>
                {
                    "auto".to_owned()
                }
                _ => providers
                    .iter()
                    .find(|p| p.enabled && p.own_group && p.name == matched.target)
                    .map(|p| format!("rule:{}", p.id))
                    .unwrap_or_default(),
            };
            let blocked = nodes
                .iter()
                .any(|n| n.name == matched.target && settings.routing.owner(&n.key).is_some())
                || settings
                    .routing
                    .pools
                    .get(&pool_key)
                    .is_some_and(|pool| !nodes.iter().filter(shared).any(|n| pool.accepts(n)))
                || (pool_key == "auto" && !nodes.is_empty() && nodes.iter().all(|n| !shared(&n)));
            if blocked {
                matched.target = "reject".into();
            }
        }
        Some(matched)
    }

    /// The rule-set behind a group tag on the Proxies page, if it is one.
    pub fn rule_group(&self, tag: &str) -> Option<RuleProvider> {
        self.with(|s| {
            let id = s.meta.rule_groups.get(tag)?;
            s.providers.iter().find(|p| p.id == *id).cloned()
        })
    }

    /// The text file to edit for a rule-set: a local source as itself, a
    /// downloaded one as the stored copy. `None` for binary (.srs) rule-sets
    /// and ones not downloaded yet. The flag tells a local source.
    pub fn rule_provider_text_file(&self, id: &str) -> Option<(PathBuf, bool)> {
        let p = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned())?;
        if !p.is_remote() {
            let path = PathBuf::from(p.source.trim());
            let binary = p.format == rules::RuleFormat::SingBoxBinary
                || path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("srs"));
            return (!binary && path.is_file()).then_some((path, true));
        }
        if p.stored != Some(rules::RuleFormat::SingBoxSource) {
            return None;
        }
        crate::config::provider_file(&self.rules_dir(), &p)
            .filter(|f| f.is_file())
            .map(|f| (f, false))
    }

    /// Applies each save of a rule-set file open in an editor, for a couple of
    /// hours. A local source is converted again; the core reloads a stored
    /// copy by itself.
    pub fn watch_rule_provider_edits(
        self: &Arc<Self>,
        id: &str,
        path: PathBuf,
        local_source: bool,
    ) {
        if !self.with(|s| s.editing.insert(id.to_string())) {
            return;
        }
        let (this, id) = (self.clone(), id.to_string());
        self.rt.spawn(async move {
            let modified = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let mut last = modified();
            let until = Instant::now() + Duration::from_secs(2 * 3600);
            while Instant::now() < until && this.with(|s| s.providers.iter().any(|p| p.id == id)) {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let now = modified();
                if now == last {
                    continue;
                }
                last = now;
                if local_source {
                    this.update_providers(vec![id.clone()], false).await;
                } else {
                    // A broken save shows on the rule-set's row.
                    let checked = std::fs::read(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|b| {
                            rules::convert_rules("", rules::RuleFormat::SingBoxSource, &b)
                        });
                    this.with(|s| {
                        if let Some(p) = s.providers.iter_mut().find(|p| p.id == id) {
                            match &checked {
                                Ok(c) => {
                                    p.rule_count = c.rule_count;
                                    p.last_error = None;
                                }
                                Err(e) => p.last_error = Some(e.clone()),
                            }
                            p.last_update = Some(now_unix());
                        }
                    });
                    this.save_providers();
                }
                this.log_app(
                    LogLevel::Info,
                    format!("rule-set file saved: {}", path.display()),
                );
            }
            this.with(|s| s.editing.remove(&id));
        });
    }

    /// Gives a rule-set's matches a node group of their own (a config change).
    pub fn set_rule_provider_group(self: &Arc<Self>, id: &str, own: bool) {
        if let Some(mut p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) {
            p.own_group = own;
            self.save_rule_provider(p);
        }
    }

    /// How a rule-set's group picks its node. Applied through the Clash API,
    /// like Auto, so the core keeps running.
    pub fn set_rule_group_pick(
        self: &Arc<Self>,
        id: &str,
        pick: Option<AutoStrategy>,
        region: &str,
    ) {
        let changed = self.with(|s| {
            let p = s.providers.iter_mut().find(|x| x.id == id)?;
            let changed = p.pick != pick || p.region != region;
            p.pick = pick;
            p.region = region.to_string();
            Some(changed)
        });
        if changed == Some(true) {
            self.save_providers();
            self.wake_auto.notify_one();
            if !self.status().is_running() {
                return;
            }
            let this = self.clone();
            self.rt.spawn(async move {
                let _ = this.refresh_proxies_async().await;
            });
        }
    }

    pub fn set_rule_provider_enabled(self: &Arc<Self>, id: &str, enabled: bool) {
        if let Some(mut p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) {
            p.enabled = enabled;
            self.save_rule_provider(p);
        }
    }

    pub fn remove_rule_provider(self: &Arc<Self>, id: &str) {
        let removed = self.with(|s| {
            let i = s.providers.iter().position(|x| x.id == id)?;
            Some(s.providers.remove(i))
        });
        if let Some(p) = removed
            && let Some(f) = crate::config::provider_file(&self.rules_dir(), &p)
        {
            let _ = std::fs::remove_file(f);
        }
        self.save_providers();
        self.request_reload();
    }

    /// Removes several rule-sets with a single core reload.
    pub fn remove_rule_providers(self: &Arc<Self>, ids: &[String]) {
        let removed: Vec<RuleProvider> = self.with(|s| {
            let (gone, kept) = std::mem::take(&mut s.providers)
                .into_iter()
                .partition(|p| ids.contains(&p.id));
            s.providers = kept;
            gone
        });
        for p in &removed {
            if let Some(f) = crate::config::provider_file(&self.rules_dir(), p) {
                let _ = std::fs::remove_file(f);
            }
        }
        self.save_providers();
        self.request_reload();
    }

    /// Enables or disables several rule-sets with a single core reload.
    pub fn set_rule_providers_enabled(self: &Arc<Self>, ids: &[String], enabled: bool) {
        // Keep automatic refreshes out of an offline preview, also for bulk edits.
        let offline = self.isolated && !self.status().is_running();
        let missing: Vec<String> = self.with(|s| {
            let mut missing = Vec::new();
            for p in s.providers.iter_mut().filter(|p| ids.contains(&p.id)) {
                p.enabled = enabled;
                if enabled && p.stored.is_none() && !(offline && p.is_remote()) {
                    missing.push(p.id.clone());
                }
            }
            missing
        });
        self.save_providers();
        self.wake_scheduler.notify_one();
        self.request_reload();
        if !missing.is_empty() {
            let this = self.clone();
            self.rt.spawn(async move {
                this.update_providers(missing, true).await;
            });
        }
    }

    /// Refreshes the given rule-sets and reports one summary.
    pub fn update_rule_providers(self: &Arc<Self>, ids: &[String]) {
        let ids = ids.to_vec();
        let this = self.clone();
        self.rt.spawn(async move {
            let total = ids.len();
            let ok = this.update_providers(ids, true).await;
            let kind = if ok == total {
                NoticeKind::Success
            } else {
                NoticeKind::Warning
            };
            this.notice(kind, Msg::new("notice.rules_batch").arg(ok).arg(total - ok));
        });
    }

    /// Moves a provider up (negative) or down; earlier providers take priority.
    pub fn move_rule_provider(self: &Arc<Self>, id: &str, delta: isize) {
        self.with(|s| {
            if let Some(i) = s.providers.iter().position(|x| x.id == id) {
                let j = (i as isize + delta).clamp(0, s.providers.len() as isize - 1) as usize;
                if s.providers[i].priority_class() != s.providers[j].priority_class() {
                    return;
                }
                let item = s.providers.remove(i);
                s.providers.insert(j, item);
            }
        });
        self.save_providers();
        self.request_reload();
    }

    pub fn update_rule_provider(self: &Arc<Self>, id: &str) {
        let this = self.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            this.update_providers(vec![id], false).await;
        });
    }

    pub fn update_all_rule_providers(self: &Arc<Self>) {
        let ids: Vec<String> = self.with(|s| {
            s.providers
                .iter()
                .filter(|p| p.enabled)
                .map(|p| p.id.clone())
                .collect()
        });
        let this = self.clone();
        self.rt.spawn(async move {
            let total = ids.len();
            let ok = this.update_providers(ids, true).await;
            let kind = if ok == total {
                NoticeKind::Success
            } else {
                NoticeKind::Warning
            };
            this.notice(kind, Msg::new("notice.rules_batch").arg(ok).arg(total - ok));
        });
    }

    /// Imports the `ruleset=` lines of an ACL4SSR / subconverter `.ini` (from a
    /// URL or pasted text). Returns how many rule-sets were added.
    pub async fn import_acl_ini(self: &Arc<Self>, source: &str) -> Result<usize> {
        let source = source.trim();
        let text = if source.starts_with("http://") || source.starts_with("https://") {
            let data = self.download(source).await?;
            String::from_utf8_lossy(&data).into_owned()
        } else {
            source.to_string()
        };
        let settings = self.settings();
        let sets = rules::parse_acl_ini(&text, &settings.geosite_url, &settings.geoip_url);
        if sets.is_empty() {
            bail!("no `ruleset=` lines found");
        }
        let ids: Vec<String> = self.with(|s| {
            let mut ids = Vec::new();
            for r in &sets {
                // Already imported: its action may have been changed since.
                if s.providers.iter().any(|p| p.source == r.source) {
                    continue;
                }
                // A template brings dozens of rule-sets; the user turns on the ones they want.
                let p = RuleProvider {
                    id: new_id(),
                    name: r.name.clone(),
                    source: r.source.clone(),
                    format: r.format,
                    target: r.target.clone(),
                    enabled: false,
                    ..Default::default()
                };
                ids.push(p.id.clone());
                s.providers.push(p);
            }
            s.providers.sort_by_key(RuleProvider::priority_class);
            ids
        });
        self.save_providers();
        let n = ids.len();
        let this = self.clone();
        self.rt.spawn(async move {
            let ok = this.update_providers(ids.clone(), true).await;
            let failed = ids.len() - ok;
            let kind = if failed == 0 {
                NoticeKind::Success
            } else {
                NoticeKind::Warning
            };
            this.notice(kind, Msg::new("notice.rules_batch").arg(ok).arg(failed));
        });
        Ok(n)
    }

    async fn fetch_provider(&self, p: &RuleProvider) -> Result<rules::Converted> {
        let data = if p.is_remote() {
            self.download(p.source.trim()).await?
        } else {
            std::fs::read(p.source.trim()).with_context(|| format!("read {}", p.source.trim()))?
        };
        rules::convert_rules(&p.source, p.format, &data).map_err(|e| anyhow!(e))
    }

    /// Returns how many providers were updated successfully.
    pub(super) async fn update_providers(self: &Arc<Self>, ids: Vec<String>, quiet: bool) -> usize {
        let mut ok = 0;
        let before = self.current_config_json();
        let dir = self.rules_dir();
        let _ = std::fs::create_dir_all(&dir);
        for id in ids {
            let Some(p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) else {
                continue;
            };
            if !self.with(|s| s.updating.insert(id.clone())) {
                continue;
            }
            self.emit(Event::RuleProviders);
            let now = now_unix();
            let result = self.fetch_provider(&p).await.and_then(|conv| {
                let _save = crate::lock(&self.list_save);
                self.with(|s| -> Result<()> {
                    let mut next = s.providers.clone();
                    let x = next
                        .iter_mut()
                        .find(|x| x.id == id)
                        .context("rule provider removed")?;
                    anyhow::ensure!(
                        x.source == p.source && x.format == p.format,
                        "rule provider changed during download"
                    );
                    let old = crate::config::provider_file(&dir, x);
                    x.last_attempt = Some(now);
                    x.stored = Some(conv.format);
                    x.last_update = Some(now);
                    x.last_error = None;
                    x.rule_count = conv.rule_count;
                    let path =
                        crate::config::provider_file(&dir, x).context("missing rule-set format")?;
                    self.store.save_rule_providers(&next)?;
                    if let Err(e) = crate::store::write_atomic(&path, &conv.bytes) {
                        self.store
                            .save_rule_providers(&s.providers)
                            .with_context(|| format!("restore rule provider index after {e:#}"))?;
                        return Err(e);
                    }
                    s.providers = next;
                    if let Some(old) = old.filter(|old| *old != path) {
                        let _ = std::fs::remove_file(old);
                    }
                    Ok(())
                })?;
                Ok(conv)
            });
            let name = p.name.clone();
            match result {
                Ok(conv) => {
                    if conv.skipped > 0 {
                        self.log_app(
                            LogLevel::Warn,
                            format!("{name}: skipped {} rules sing-box cannot use", conv.skipped),
                        );
                    }
                    self.log_app(
                        LogLevel::Info,
                        format!("rule-set {name}: {} rules", conv.rule_count),
                    );
                    ok += 1;
                    if !quiet {
                        self.notice(
                            NoticeKind::Success,
                            Msg::new("notice.rules_updated")
                                .arg(&name)
                                .arg(conv.rule_count),
                        );
                    }
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    self.with(|s| {
                        if let Some(x) = s.providers.iter_mut().find(|x| x.id == id) {
                            x.last_attempt = Some(now);
                            x.last_error = Some(msg.clone());
                        }
                    });
                    self.save_providers();
                    self.log_app(LogLevel::Error, format!("rule-set {name}: {msg}"));
                    if !quiet {
                        self.notice(
                            NoticeKind::Error,
                            Msg::new("notice.rules_failed").arg(&name).arg(&msg),
                        );
                    }
                }
            }
            self.with(|s| s.updating.remove(&id));
            self.emit(Event::RuleProviders);
        }
        // A changed file of an existing local rule-set is picked up by sing-box
        // itself; only a different configuration needs a reload.
        if self.current_config_json() != before {
            self.request_reload();
        }
        ok
    }
}
