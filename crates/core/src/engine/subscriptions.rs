use super::*;

impl Engine {
    /// Adds a subscription. `local_content` makes it a local (pasted) one.
    pub fn add_subscription(
        self: &Arc<Self>,
        mut sub: Subscription,
        local_content: Option<String>,
    ) -> Result<String> {
        sub.id = new_id();
        let content = local_content
            .map(|raw| -> Result<_> {
                let nodes = self.process_content(&sub, &raw)?;
                sub.node_count = nodes.len();
                sub.last_update = Some(now_unix());
                Ok((raw, nodes))
            })
            .transpose()?;
        let id = sub.id.clone();
        let remote = sub.is_remote();
        sub.cache_generation = None;
        {
            let _writer = self.subscription_writer();
            self.commit_subscription(sub, content)?;
        }
        if remote {
            self.update_subscription(&id);
        } else {
            let this = self.clone();
            self.rt
                .spawn(async move { this.after_nodes_changed().await });
        }
        self.wake_scheduler.notify_one();
        Ok(id)
    }

    /// Adds nodes from share links (or any subscription format) to the Local
    /// nodes group. Returns how many were added and the entries skipped.
    pub fn add_local_nodes(self: &Arc<Self>, text: &str) -> Result<(usize, Vec<String>)> {
        let parsed = parse_subscription(text).map_err(|e| anyhow!(e))?;
        if parsed.nodes.is_empty() {
            bail!(
                "{}",
                parsed
                    .skipped
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "no supported nodes found".into())
            );
        }
        let added = parsed.nodes.len();
        let _writer = self.subscription_writer();
        let mut nodes = self.nodes(LOCAL_NODES_ID);
        nodes.extend(parsed.nodes);
        self.save_local_nodes(nodes)?;
        Ok((added, parsed.skipped))
    }

    pub fn remove_local_node(self: &Arc<Self>, index: usize) -> Result<()> {
        let _writer = self.subscription_writer();
        let mut nodes = self.nodes(LOCAL_NODES_ID);
        if index >= nodes.len() {
            return Ok(());
        }
        nodes.remove(index);
        if nodes.is_empty() {
            self.remove_subscriptions_locked(&[LOCAL_NODES_ID.to_owned()])?;
        } else {
            self.save_local_nodes(nodes)?;
        }
        Ok(())
    }

    fn save_local_nodes(self: &Arc<Self>, nodes: Vec<Node>) -> Result<()> {
        let mut sub = self.local_group().unwrap_or_else(|| Subscription {
            id: LOCAL_NODES_ID.into(),
            name: LOCAL_NODES_NAME.into(),
            auto_update: false,
            update_on_start: false,
            ..Default::default()
        });
        sub.node_count = nodes.len();
        sub.last_update = Some(now_unix());
        self.commit_subscription(sub, Some((String::new(), nodes)))?;
        let this = self.clone();
        self.rt
            .spawn(async move { this.after_nodes_changed().await });
        Ok(())
    }

    /// The share link of the node behind an outbound tag of the running config.
    pub fn share_link_for(&self, tag: &str) -> Result<String> {
        let config = self.preview_config();
        let ob = config
            .get("outbounds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .chain(
                config
                    .get("endpoints")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten(),
            )
            .find(|o| o.get("tag").and_then(Value::as_str) == Some(tag))
            .ok_or_else(|| anyhow!("node not found"))?;
        crate::convert::outbound_share_link(tag, ob).map_err(|e| anyhow!(e))
    }

    /// Saves edits to an existing subscription.
    pub fn save_subscription(
        self: &Arc<Self>,
        sub: Subscription,
        local_content: Option<String>,
    ) -> Result<()> {
        let _commit = self.subscription_writer();
        self.save_subscription_locked(sub, local_content)
    }

    fn save_subscription_locked(
        self: &Arc<Self>,
        sub: Subscription,
        local_content: Option<String>,
    ) -> Result<()> {
        let old = self
            .subscription(&sub.id)
            .ok_or_else(|| anyhow!("subscription not found"))?;
        let mut sub = sub;
        sub.cache_generation = old.cache_generation;
        sub.node_count = old.node_count;
        sub.last_update = old.last_update;
        sub.last_attempt = old.last_attempt;
        sub.last_error = old.last_error.clone();
        sub.info = old.info.clone();
        sub.web_page = old.web_page.clone();
        let mut refetch = sub.is_remote()
            && (old.url != sub.url
                || old.user_agent != sub.user_agent
                || old.update_via != sub.update_via
                || old.last_update.is_none());
        let refilter = !refetch && (old.include != sub.include || old.exclude != sub.exclude);
        let content = match local_content {
            Some(content) => Some(content),
            None if refilter => {
                let cached = self.store.read_body(&old)?;
                refetch = cached.is_none() && sub.is_remote();
                cached
            }
            None => None,
        };
        let nodes_changed = content.is_some();
        let content = content
            .map(|raw| -> Result<_> {
                let nodes = self.process_content(&sub, &raw)?;
                sub.node_count = nodes.len();
                if !refilter {
                    sub.last_update = Some(now_unix());
                }
                Ok((raw, nodes))
            })
            .transpose()?;
        let reload = nodes_changed || old.enabled != sub.enabled || old.name != sub.name;
        self.commit_subscription(sub, content)?;
        self.wake_scheduler.notify_one();
        if refetch {
            self.update_subscription(&old.id);
        } else if reload {
            let this = self.clone();
            self.rt
                .spawn(async move { this.after_nodes_changed().await });
        }
        Ok(())
    }

    /// All callers hold subscription_commit. Only the index rename publishes a generation.
    fn commit_subscription(
        &self,
        mut sub: Subscription,
        content: Option<(String, Vec<Node>)>,
    ) -> Result<bool> {
        let id = sub.id.clone();
        let mut next = self.with(|s| s.subs.clone());
        let old = next.iter().position(|x| x.id == id);
        self.store.check_subscription(&sub)?;
        let staged = if let Some((raw, nodes)) = &content {
            let generation = self.store.stage_content(&sub, raw, nodes)?;
            sub.cache_generation = Some(generation);
            Some(generation)
        } else {
            None
        };
        let previous = if let Some(i) = old {
            Some(std::mem::replace(&mut next[i], sub))
        } else {
            let at = next
                .iter()
                .position(Subscription::is_local_nodes)
                .unwrap_or(next.len());
            next.insert(at, sub);
            None
        };
        if let Err(error) = self.store.save_subscriptions(&next) {
            if let Some(generation) = staged {
                self.store.discard_generation(generation);
            }
            return Err(error);
        }
        let content_changed = content.is_some();
        let changed = self.with(|s| {
            s.subs = next;
            s.retry_after.remove(&id);
            content.is_some_and(|(_, nodes)| {
                let changed = s.nodes.get(&id) != Some(&nodes);
                s.nodes.insert(id, nodes);
                changed
            })
        });
        if let Some(old) = previous.filter(|_| content_changed) {
            self.store.retire(&old);
        }
        self.emit(Event::Subscriptions);
        Ok(changed)
    }

    fn report_subscription_save(&self, result: Result<()>) {
        if let Err(e) = result {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
    }

    pub fn set_subscription_enabled(self: &Arc<Self>, id: &str, enabled: bool) {
        let _writer = self.subscription_writer();
        if let Some(mut sub) = self.subscription(id) {
            sub.enabled = enabled;
            self.report_subscription_save(self.save_subscription_locked(sub, None));
        }
    }

    pub fn remove_subscription(self: &Arc<Self>, id: &str) {
        self.remove_subscriptions(&[id.into()]);
    }

    pub fn remove_subscriptions(self: &Arc<Self>, ids: &[String]) {
        let _writer = self.subscription_writer();
        self.report_subscription_save(self.remove_subscriptions_locked(ids));
    }

    fn remove_subscriptions_locked(self: &Arc<Self>, ids: &[String]) -> Result<()> {
        self.store.require_write(&self.store.paths.subs_file())?;
        let (removed, kept): (Vec<_>, Vec<_>) = self
            .with(|s| s.subs.clone())
            .into_iter()
            .partition(|s| ids.contains(&s.id));
        if removed.is_empty() {
            return Ok(());
        }
        for sub in &removed {
            self.store.check_subscription(sub)?;
        }
        self.store.save_subscriptions(&kept)?;
        self.with(|s| {
            s.subs = kept;
            for sub in &removed {
                s.nodes.remove(&sub.id);
                s.retry_after.remove(&sub.id);
            }
        });
        for sub in removed {
            self.store.retire(&sub);
        }
        self.emit(Event::Subscriptions);
        let this = self.clone();
        self.rt
            .spawn(async move { this.after_nodes_changed().await });
        Ok(())
    }

    pub fn set_subscriptions_enabled(self: &Arc<Self>, ids: &[String], enabled: bool) {
        let _writer = self.subscription_writer();
        let result = (|| -> Result<()> {
            self.store.require_write(&self.store.paths.subs_file())?;
            let mut next = self.with(|s| s.subs.clone());
            let mut changed = false;
            for sub in next
                .iter_mut()
                .filter(|s| ids.contains(&s.id) && s.enabled != enabled)
            {
                self.store.check_subscription(sub)?;
                sub.enabled = enabled;
                changed = true;
            }
            if changed {
                self.store.save_subscriptions(&next)?;
                self.with(|s| s.subs = next);
                self.emit(Event::Subscriptions);
                self.wake_scheduler.notify_one();
                let this = self.clone();
                self.rt
                    .spawn(async move { this.after_nodes_changed().await });
            }
            Ok(())
        })();
        self.report_subscription_save(result);
    }

    /// Refreshes the given remote subscriptions together (one reload at the end).
    pub fn update_subscriptions(self: &Arc<Self>, ids: &[String]) {
        let ids: Vec<String> = self.with(|s| {
            s.subs
                .iter()
                .filter(|x| ids.contains(&x.id) && x.is_remote())
                .map(|x| x.id.clone())
                .collect()
        });
        if ids.is_empty() {
            return;
        }
        let this = self.clone();
        self.rt
            .spawn(async move { this.update_many(ids, false).await });
    }

    pub fn move_subscription(&self, id: &str, delta: isize) {
        let _writer = self.subscription_writer();
        let result = (|| -> Result<()> {
            self.store.require_write(&self.store.paths.subs_file())?;
            let mut next = self.with(|s| s.subs.clone());
            if let Some(i) = next.iter().position(|s| s.id == id) {
                self.store.check_subscription(&next[i])?;
                let j = i.saturating_add_signed(delta).min(next.len() - 1);
                if i != j {
                    let item = next.remove(i);
                    next.insert(j, item);
                    self.store.save_subscriptions(&next)?;
                    self.with(|s| s.subs = next);
                    self.emit(Event::Subscriptions);
                }
            }
            Ok(())
        })();
        self.report_subscription_save(result);
    }

    async fn after_nodes_changed(self: &Arc<Self>) {
        if self.status().is_running() {
            // The reload refreshes countries once the core is back.
            self.request_reload();
            return;
        }
        self.refresh_countries();
        if self.settings().auto_start_core
            && self.host.as_ref().is_none_or(|h| h.can_autostart())
            && self.total_nodes() > 0
            && self.core_installed()
            && matches!(self.status(), CoreStatus::Stopped)
            && self.with(|s| s.subs.len() == 1)
        {
            // First subscription added: get the user online right away.
            let _ = self.start_async().await;
        }
    }

    pub(super) fn process_content(&self, sub: &Subscription, content: &str) -> Result<Vec<Node>> {
        let parsed = parse_subscription(content).map_err(|e| anyhow!(e))?;
        if !parsed.skipped.is_empty() {
            self.log_app(
                LogLevel::Warn,
                format!(
                    "{}: skipped {} unsupported entries",
                    sub.display_name(),
                    parsed.skipped.len()
                ),
            );
        }
        let total = parsed.nodes.len();
        let nodes =
            filter_nodes(parsed.nodes, &sub.include, &sub.exclude).map_err(|e| anyhow!(e))?;
        if nodes.is_empty() {
            if total > 0 {
                bail!("all {total} nodes were removed by the filters");
            }
            bail!(
                "no supported nodes found ({} format{})",
                parsed.format.label(),
                if parsed.skipped.is_empty() {
                    String::new()
                } else {
                    format!(", {} skipped", parsed.skipped.len())
                }
            );
        }
        Ok(nodes)
    }

    pub fn update_subscription(self: &Arc<Self>, id: &str) {
        let this = self.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            this.update_many(vec![id], false).await;
        });
    }

    pub fn update_all(self: &Arc<Self>) {
        let ids: Vec<String> = self.with(|s| {
            s.subs
                .iter()
                .filter(|x| x.enabled && x.is_remote())
                .map(|x| x.id.clone())
                .collect()
        });
        if ids.is_empty() {
            self.notice(NoticeKind::Info, Msg::new("notice.no_remote_subs"));
            return;
        }
        let this = self.clone();
        self.rt.spawn(async move {
            this.update_many(ids, false).await;
        });
    }

    /// Updates several subscriptions concurrently, then reloads the core once.
    pub(super) async fn update_many(self: &Arc<Self>, ids: Vec<String>, quiet: bool) {
        let results: Vec<bool> = futures_util::stream::iter(ids)
            .map(|id| {
                let this = self.clone();
                async move { this.update_one(&id, quiet).await }
            })
            .buffer_unordered(4)
            .collect()
            .await;
        if results.iter().any(|c| *c) && self.settings().sub_reload_after_update {
            self.after_nodes_changed().await;
        }
    }

    /// Returns whether the node list changed.
    pub(super) async fn update_one(self: &Arc<Self>, id: &str, quiet: bool) -> bool {
        if !self.with(|s| s.updating.insert(id.to_string())) {
            return false;
        }
        self.emit(Event::Subscriptions);
        loop {
            let Some(sub) = self.subscription(id).filter(Subscription::is_remote) else {
                self.with(|s| s.updating.remove(id));
                self.emit(Event::Subscriptions);
                return false;
            };
            if let Err(e) = self.store.check_subscription(&sub) {
                self.with(|s| {
                    s.updating.remove(id);
                    s.retry_after.insert(id.into(), now_unix() + 600);
                });
                self.report_subscription_save(Err(e));
                self.emit(Event::Subscriptions);
                return false;
            }
            let result = self.fetch_nodes(&sub).await;
            let _commit = self.subscription_writer();
            let current = self.subscription(id);
            if current
                .as_ref()
                .is_none_or(|now| !same_subscription_request(now, &sub))
            {
                // A user edit may have requested a refresh while this ID was busy.
                // Retry with the latest parameters; deletion exits at the top.
                continue;
            }
            let changed = self.finish_subscription_update(&current.unwrap(), result, quiet);
            self.with(|s| s.updating.remove(id));
            self.emit(Event::Subscriptions);
            return changed;
        }
    }

    async fn fetch_nodes(&self, sub: &Subscription) -> Result<(fetch::Fetched, Vec<Node>)> {
        let settings = self.settings();
        let running = self.status().is_running();
        let proxy = Route::Proxy(self.mixed_proxy_url());
        let routes = subscription_routes(sub.update_via, running, proxy)?;
        let ua = if sub.user_agent.trim().is_empty() {
            settings.sub_user_agent.clone()
        } else {
            sub.user_agent.clone()
        };
        let timeout = Duration::from_secs(settings.sub_timeout_secs.max(5));
        let fetched = fetch::fetch_subscription(&sub.url, &ua, timeout, &routes, 2).await?;
        let nodes = self.process_content(sub, &fetched.body)?;
        Ok((fetched, nodes))
    }

    pub(super) fn finish_subscription_update(
        &self,
        sub: &Subscription,
        result: Result<(fetch::Fetched, Vec<Node>)>,
        quiet: bool,
    ) -> bool {
        let id = sub.id.as_str();
        let now = now_unix();
        let name = sub.display_name();
        let committed = result.and_then(|(fetched, nodes)| {
            let count = nodes.len();
            let mut next = sub.clone();
            next.last_update = Some(now);
            next.last_attempt = Some(now);
            next.last_error = None;
            next.node_count = count;
            next.info = fetched.info.or(next.info);
            next.web_page = fetched.web_page.or(next.web_page);
            if next.name.trim().is_empty() {
                next.name = fetched.title.unwrap_or_else(|| next.source_host());
            }
            if let Some(hours) = fetched.update_interval_hours.filter(|h| *h > 0)
                && next.interval_min == self.with(|s| s.settings.sub_default_interval_min)
            {
                next.interval_min = hours.saturating_mul(60);
            }
            let changed = self.commit_subscription(next, Some((fetched.body, nodes)))?;
            Ok((changed, count, fetched.route))
        });
        match committed {
            Ok((changed, count, route)) => {
                self.log_app(
                    LogLevel::Info,
                    format!("updated {name} via {route}: {count} nodes"),
                );
                if !quiet {
                    self.notice(
                        NoticeKind::Success,
                        Msg::new("notice.sub_updated").arg(&name).arg(count),
                    );
                }
                changed
            }
            Err(e) => {
                let msg = crate::model::redact_urls(&format!("{e:#}")).into_owned();
                let mut failed = sub.clone();
                failed.last_attempt = Some(now);
                failed.last_error = Some(msg.clone());
                if let Err(err) = self.commit_subscription(failed, None) {
                    self.with(|s| s.retry_after.insert(id.into(), now + 600));
                    self.report_subscription_save(Err(err));
                }
                self.log_app(LogLevel::Error, format!("update {name} failed: {msg}"));
                self.notice(
                    NoticeKind::Error,
                    Msg::new("notice.sub_failed").arg(&name).arg(&msg),
                );
                false
            }
        }
    }

    pub(super) async fn scheduler(self: &Arc<Self>) {
        loop {
            let now = now_unix();
            let (due, next): (Vec<String>, Option<i64>) = self.with(|s| {
                let mut due = Vec::new();
                let mut next: Option<i64> = None;
                for sub in &s.subs {
                    let Some(at) = sub.next_due() else { continue };
                    if self.store.check_subscription(sub).is_err() {
                        continue;
                    }
                    let at = at.max(s.retry_after.get(&sub.id).copied().unwrap_or_default());
                    if at <= now {
                        if !s.updating.contains(&sub.id) {
                            due.push(sub.id.clone());
                        }
                    } else {
                        next = Some(next.map_or(at, |n| n.min(at)));
                    }
                }
                (due, next)
            });
            let (due_rules, next_rules): (Vec<String>, Option<i64>) = self.with(|s| {
                let mut due = Vec::new();
                let mut next: Option<i64> = None;
                for p in &s.providers {
                    let Some(at) = p.next_due() else { continue };
                    if at <= now {
                        if !s.updating.contains(&p.id) {
                            due.push(p.id.clone());
                        }
                    } else {
                        next = Some(next.map_or(at, |n| n.min(at)));
                    }
                }
                (due, next)
            });
            if !due.is_empty() {
                self.log_app(
                    LogLevel::Info,
                    format!("scheduled update of {} subscription(s)", due.len()),
                );
                self.update_many(due, true).await;
                continue;
            }
            if !due_rules.is_empty() {
                self.update_providers(due_rules, true).await;
                continue;
            }
            let next = match (next, next_rules) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let wait = next.map_or(300, |n| (n - now).clamp(5, 300)) as u64;
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
                _ = self.wake_scheduler.notified() => {}
            }
        }
    }
}
