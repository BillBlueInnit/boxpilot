use super::*;

impl Engine {
    /// None for manual selectors. Excluding a node leaves it available to
    /// every other group and to explicit manual selection.
    pub fn auto_exclusions(&self, tag: &str) -> Option<BTreeSet<String>> {
        self.with(|st| st.picker(tag).map(|p| p.excluded))
    }

    /// Refuse to exclude the last leaf, even when the UI is filtering cards.
    pub fn set_auto_excluded(self: &Arc<Self>, tag: &str, node: &str, exclude: bool) -> bool {
        let mut allowed = false;
        self.update_settings(|s| {
            let key = self.with(|st| {
                let picker = st.picker(tag)?;
                let group = st.groups.iter().find(|g| g.name == tag)?;
                let mut leaves = group
                    .members
                    .iter()
                    .filter(|m| !m.is_group && m.name != "direct");
                if !leaves.clone().any(|m| m.name == node)
                    || (exclude
                        && !leaves.any(|m| m.name != node && !picker.excluded.contains(&m.name)))
                {
                    return None;
                }
                Some(picker.key)
            });
            let Some(key) = key else { return };
            allowed = true;
            if exclude {
                s.auto_excluded
                    .entry(key)
                    .or_default()
                    .insert(node.to_owned());
            } else if let Some(nodes) = s.auto_excluded.get_mut(&key) {
                nodes.remove(node);
                if nodes.is_empty() {
                    s.auto_excluded.remove(&key);
                }
            }
        });
        allowed
    }

    /// Countries among the nodes, most nodes first, for the region filter.
    pub fn country_counts(&self) -> Vec<(String, usize)> {
        self.country_counts_for("")
    }

    pub fn country_counts_for(&self, tag: &str) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, usize)> = self.with(|s| {
            let picker = s.picker(tag);
            let mut m: HashMap<String, usize> = HashMap::new();
            for (node, c) in &s.countries {
                if picker.as_ref().is_some_and(|p| {
                    p.excluded.contains(node)
                        || p.allowed
                            .as_ref()
                            .is_some_and(|members| !members.contains(node))
                }) {
                    continue;
                }
                *m.entry(c.code.clone()).or_default() += 1;
            }
            m.into_iter().collect()
        });
        counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        counts
    }

    /// Keeps Auto, and every rule-set group set to pick, on a good node. On
    /// the test interval it measures every node (or only the candidates when
    /// automatic tests are off); between rounds it checks the nodes in use
    /// every two minutes; and it re-picks at once when a mode or region
    /// changes or the core starts. Picks go through the Clash API, so none of
    /// this restarts the core.
    pub(super) async fn auto_loop(self: Arc<Self>) {
        let mut last_test: Option<Instant> = None;
        let mut last_bandwidth: HashMap<String, Instant> = HashMap::new();
        loop {
            let s = self.settings();
            let mut wait = Duration::from_secs(600);
            if self.status().is_running() {
                let proxies = self.api().proxies().await.unwrap_or_default();
                let members = proxies
                    .get(crate::config::TAG_AUTO)
                    .and_then(|p| p.all.clone())
                    .unwrap_or_default();
                let pickers = self.pickers();
                if !members.is_empty()
                    || pickers
                        .iter()
                        .any(|p| p.allowed.as_ref().is_some_and(|a| !a.is_empty()))
                {
                    // Don't keep using an excluded node during a long speed
                    // test or when every latency probe times out.
                    for p in &pickers {
                        let current = proxies.get(&p.tag).and_then(|g| g.now.as_ref());
                        if current.is_some_and(|n| p.excluded.contains(n)) {
                            last_bandwidth.remove(&p.tag);
                            if let Some(next) = self.auto_candidates(&members, p).first()
                                && self.picker_current(p)
                            {
                                if let Err(e) = self.api().select(&p.tag, next).await {
                                    self.notice(
                                        NoticeKind::Error,
                                        Msg::new("notice.select_failed")
                                            .arg(next)
                                            .arg(format!("{e:#}")),
                                    );
                                } else {
                                    let _ = self.refresh_proxies_async().await;
                                }
                            }
                        }
                    }
                    drop(proxies);
                    let candidates = || {
                        let mut all: Vec<String> = Vec::new();
                        for p in &pickers {
                            for c in self.auto_candidates(&members, p) {
                                if !all.contains(&c) {
                                    all.push(c);
                                }
                            }
                        }
                        all
                    };
                    let every = Duration::from_secs(u64::from(s.urltest_interval_min.max(1)) * 60);
                    if last_test.is_none_or(|t| t.elapsed() >= every) {
                        let names = if s.auto_test_nodes {
                            let mut names = members.clone();
                            for name in candidates() {
                                if !names.contains(&name) {
                                    names.push(name);
                                }
                            }
                            names
                        } else {
                            candidates()
                        };
                        self.measure_delays(names).await;
                        last_test = Some(Instant::now());
                    } else {
                        let mut alive = true;
                        for p in &pickers {
                            alive &= self
                                .auto_current_alive(&p.tag, &self.auto_candidates(&members, p))
                                .await;
                        }
                        if !alive {
                            self.measure_delays(candidates()).await;
                        }
                    }
                    for p in &pickers {
                        let last = last_bandwidth.get(&p.tag).copied();
                        if let Some(at) = self.pick_auto(p, &members, last).await {
                            last_bandwidth.insert(p.tag.clone(), at);
                        }
                    }
                    let _ = self.refresh_proxies_async().await;
                    let left =
                        every.saturating_sub(last_test.map_or(Duration::ZERO, |t| t.elapsed()));
                    wait = left.clamp(Duration::from_secs(5), Duration::from_secs(120));
                }
            } else {
                last_test = None;
            }
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = self.wake_auto.notified() => {}
            }
        }
    }

    /// The groups BoxPilot picks for: Auto, then each custom rule group and rule-set group set to pick.
    fn pickers(&self) -> Vec<Picker> {
        self.with(|st| {
            std::iter::once(crate::config::TAG_AUTO)
                .chain(st.meta.priority_groups.keys().map(String::as_str))
                .chain(st.meta.custom_rule_groups.keys().map(String::as_str))
                .chain(st.meta.rule_groups.keys().map(String::as_str))
                // A known empty pool is disabled. Unrestricted groups must still
                // honour exclusions before the first UI snapshot is available.
                .filter(|tag| {
                    st.meta
                        .restricted_members
                        .get(*tag)
                        .is_none_or(|v| !v.is_empty())
                })
                .filter_map(|tag| st.picker(tag))
                .collect()
        })
    }

    pub(super) fn picker_current(&self, picker: &Picker) -> bool {
        self.with(|st| st.picker(&picker.tag).as_ref() == Some(picker))
    }

    /// The regional fallback must never bring excluded nodes back.
    pub(super) fn auto_candidates(&self, members: &[String], picker: &Picker) -> Vec<String> {
        let region = picker.region.trim();
        let allowed = picker
            .allowed
            .as_deref()
            .unwrap_or(members)
            .iter()
            .filter(|n| !picker.excluded.contains(*n));
        if region.is_empty() {
            return allowed.cloned().collect();
        }
        let picked: Vec<String> = self.with(|st| {
            allowed
                .clone()
                .filter(|m| {
                    st.countries
                        .get(*m)
                        .is_some_and(|c| c.code.eq_ignore_ascii_case(region))
                })
                .cloned()
                .collect()
        });
        if picked.is_empty() {
            allowed.cloned().collect()
        } else {
            picked
        }
    }

    /// Whether the group's node still answers. A group on something other
    /// than a node (a rule-set group starting on Proxy) needs a pick.
    async fn auto_current_alive(&self, tag: &str, members: &[String]) -> bool {
        let api = self.api();
        let Some(now) = api
            .proxies()
            .await
            .ok()
            .and_then(|p| p.get(tag).and_then(|g| g.now.clone()))
        else {
            return false;
        };
        if !members.contains(&now) {
            return false;
        }
        let d = api
            .delay(&now, &self.settings().urltest_url, DELAY_TIMEOUT_MS)
            .await
            .ok();
        self.with(|s| s.delays.insert(now, d));
        self.emit(Event::Delays);
        d.is_some()
    }

    /// Chooses a group's node from the latest measurements, per mode.
    /// Returns when it ran speed tests (the bandwidth mode's clock).
    async fn pick_auto(
        self: &Arc<Self>,
        picker: &Picker,
        members: &[String],
        last_bandwidth: Option<Instant>,
    ) -> Option<Instant> {
        let api = self.api();
        let candidates = self.auto_candidates(members, picker);
        let now = api
            .proxies()
            .await
            .ok()
            .and_then(|p| p.get(&picker.tag).and_then(|g| g.now.clone()));
        let delay = |name: &str| self.with(|st| st.delays.get(name).copied().flatten());
        // Reachable candidates, in list order.
        let alive: Vec<(String, u32)> = candidates
            .iter()
            .filter_map(|m| delay(m).map(|d| (m.clone(), d)))
            .collect();
        let Some(best) = alive.iter().min_by_key(|(_, d)| *d).cloned() else {
            // Nothing answered: leave the current node rather than guess.
            return None;
        };
        let mut tested = None;
        let current = now
            .clone()
            .filter(|n| candidates.contains(n))
            .and_then(|n| delay(&n).map(|d| (n, d)));
        // Moving costs nothing for open connections (they stay), but only a
        // clear gain is worth reshuffling new ones.
        let keep_within = |tolerance: u32| {
            current
                .clone()
                .filter(|(_, d)| *d <= best.1 + tolerance)
                .map(|(n, _)| n)
        };
        let pick = match picker.strategy {
            AutoStrategy::Quickest => keep_within(50).unwrap_or_else(|| best.0.clone()),
            AutoStrategy::Steady => keep_within(300).unwrap_or_else(|| best.0.clone()),
            AutoStrategy::Ordered => alive[0].0.clone(),
            AutoStrategy::Bandwidth => {
                // Speed tests cost data (about 25 MB a round): every 6 hours,
                // or when the node in use is gone or outside the region.
                let stale =
                    last_bandwidth.is_none_or(|t| t.elapsed() >= Duration::from_secs(6 * 3600));
                match current.clone() {
                    Some((n, _)) if !stale => n,
                    _ => {
                        let mut ranked = alive.clone();
                        ranked.sort_by_key(|(_, d)| *d);
                        let mut fastest: Option<(String, u64)> = None;
                        for (m, _) in ranked.iter().take(3) {
                            if !self.picker_current(picker) {
                                return None;
                            }
                            let r = self.speed_test_one(m, speed::AUTO_BYTES).await;
                            self.with(|st| {
                                st.speeds.insert(m.clone(), r);
                                st.real_delays.insert(m.clone(), r.latency_ms);
                            });
                            self.emit(Event::Proxies);
                            if let Some(bps) = r
                                .bytes_per_sec
                                .filter(|b| fastest.as_ref().is_none_or(|(_, top)| b > top))
                            {
                                fastest = Some((m.clone(), bps));
                            }
                        }
                        tested = Some(Instant::now());
                        fastest.map(|(m, _)| m).unwrap_or_else(|| best.0.clone())
                    }
                }
            }
        };
        // A test may have been in flight when the user changed this group.
        if !self.picker_current(picker) {
            return None;
        }
        if now.as_deref() != Some(pick.as_str()) && api.select(&picker.tag, &pick).await.is_ok() {
            self.log_app(
                LogLevel::Info,
                format!("{} ({:?}) → {pick}", picker.tag, picker.strategy),
            );
        }
        tested
    }
}
