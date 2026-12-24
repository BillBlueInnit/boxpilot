use super::*;

impl Engine {
    pub fn refresh_proxies(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let _ = this.refresh_proxies_async().await;
        });
    }

    pub(super) async fn refresh_proxies_async(self: &Arc<Self>) -> Result<()> {
        if !self.status().is_running() {
            return Ok(());
        }
        let proxies = self.api().proxies().await?;
        self.with(|s| {
            let meta = &s.meta;
            let groups = meta
                .groups
                .iter()
                .filter_map(|g| proxies.get(g))
                .map(|p| ProxyGroup {
                    name: p.name.clone(),
                    // Auto (and a rule-set group set to pick) is a selector for
                    // sing-box, but BoxPilot picks for it.
                    kind: if meta.priority_groups.contains_key(&p.name)
                        || p.name == crate::config::TAG_AUTO
                        || meta.rule_groups.get(&p.name).is_some_and(|id| {
                            s.providers.iter().any(|x| x.id == *id && x.pick.is_some())
                        })
                        || meta.custom_rule_groups.get(&p.name).is_some_and(|id| {
                            s.custom_groups
                                .iter()
                                .any(|x| x.id == *id && x.pick.is_some())
                        }) {
                        "URLTest".to_string()
                    } else {
                        p.kind.clone()
                    },
                    now: p.now.clone().unwrap_or_default(),
                    members: p
                        .all
                        .iter()
                        .flatten()
                        .map(|m| ProxyMember {
                            name: m.clone(),
                            protocol: meta
                                .types
                                .get(m)
                                .cloned()
                                .or_else(|| proxies.get(m).map(|x| x.kind.to_ascii_lowercase()))
                                .unwrap_or_default(),
                            is_group: meta.groups.contains(m),
                        })
                        .collect(),
                })
                .collect();
            s.groups = groups;
            for (name, p) in &proxies {
                if let Some(d) = p.last_delay().filter(|d| *d > 0) {
                    s.delays.entry(name.clone()).or_insert(Some(d));
                }
            }
        });
        self.emit(Event::Proxies);
        self.watch_current_exit();
        Ok(())
    }

    /// Checks where the node in use really leaves, once per node it switches to
    /// (cached for hours), so the country shown for it is the measured one.
    fn watch_current_exit(self: &Arc<Self>) {
        let tag = self.with(|s| {
            let leaf = current_node(&s.groups)?;
            if s.exit_watched.as_deref() == Some(leaf.as_str()) {
                return None;
            }
            s.exit_watched = Some(leaf.clone());
            Some(leaf)
        });
        if let Some(tag) = tag {
            let this = self.clone();
            self.rt
                .spawn(async move { this.check_exits(vec![tag]).await });
        }
    }

    pub fn select_proxy(self: &Arc<Self>, group: &str, name: &str) {
        let this = self.clone();
        let (group, name) = (group.to_string(), name.to_string());
        // Optimistic update so the UI reacts instantly.
        self.with(|s| {
            if let Some(g) = s.groups.iter_mut().find(|g| g.name == group) {
                g.now = name.clone();
            }
        });
        self.emit(Event::Proxies);
        self.rt.spawn(async move {
            if let Err(e) = this.api().select(&group, &name).await {
                this.notice(
                    NoticeKind::Error,
                    Msg::new("notice.select_failed")
                        .arg(&name)
                        .arg(format!("{e:#}")),
                );
            }
            let _ = this.refresh_proxies_async().await;
        });
    }

    /// Measures latency of the given outbounds concurrently.
    pub fn test_delays(self: &Arc<Self>, names: Vec<String>) {
        if !self.status().is_running() {
            self.notice(NoticeKind::Warning, Msg::new("notice.start_core_first"));
            return;
        }
        let this = self.clone();
        self.rt.spawn(async move {
            this.measure_delays(names).await;
            let _ = this.refresh_proxies_async().await;
        });
    }

    /// URL-test latency through the core, 32 at a time; the badges show
    /// "testing" and fill in as results arrive.
    pub(super) async fn measure_delays(&self, names: Vec<String>) {
        let names: Vec<String> = self.with(|s| {
            names
                .into_iter()
                .filter(|n| s.testing.insert(n.clone()))
                .collect()
        });
        if names.is_empty() {
            return;
        }
        self.emit(Event::Delays);
        let api = self.api();
        let url = self.settings().urltest_url;
        futures_util::stream::iter(names)
            .for_each_concurrent(32, |name| {
                let (api, url) = (api.clone(), url.clone());
                async move {
                    let d = api.delay(&name, &url, DELAY_TIMEOUT_MS).await.ok();
                    self.with(|s| {
                        s.testing.remove(&name);
                        s.delays.insert(name, d);
                    });
                    self.emit(Event::Delays);
                }
            })
            .await;
    }
}
