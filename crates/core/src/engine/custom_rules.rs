use super::*;

impl Engine {
    /// `CustomRule.list`, created if it isn't there yet (to open it in an editor).
    pub fn custom_rules_file(&self) -> Result<PathBuf> {
        let _commit = crate::lock(&self.settings_commit);
        let path = self.store.paths.custom_rules_file();
        if !path.try_exists()? {
            self.store
                .save_custom_rules(&self.settings().custom_rules)?;
        }
        Ok(path)
    }

    /// Replaces the custom rules: saved to `CustomRule.list`, applied at once.
    pub fn set_custom_rules(self: &Arc<Self>, text: String) -> Result<()> {
        let _commit = crate::lock(&self.settings_commit);
        self.set_custom_rules_locked(text)
    }

    /// The caller holds settings_commit from reading the old snapshot through publication.
    fn set_custom_rules_locked(self: &Arc<Self>, text: String) -> Result<()> {
        let path = self.store.paths.custom_rules_file();
        self.store.require_write(&path)?;
        match std::fs::read_to_string(&path) {
            Ok(current) => anyhow::ensure!(
                self.with(|s| s.settings.custom_rules == current),
                "custom rules changed on disk; reload before editing"
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        }
        self.store.save_custom_rules(&text)?;
        self.publish_rule_text(text);
        Ok(())
    }

    fn publish_rule_text(self: &Arc<Self>, text: String) {
        let changed = self.with(|s| {
            if s.settings.custom_rules == text {
                return false;
            }
            s.settings.custom_rules = text;
            true
        });
        if changed {
            self.emit(Event::Settings);
            self.request_reload();
        }
    }

    /// Adds one `TYPE,VALUE,TARGET` rule (see [`rules::merge_custom_rule`]).
    /// Returns false if it was already there.
    pub fn add_custom_rule(self: &Arc<Self>, rule: &str) -> Result<bool> {
        let _commit = crate::lock(&self.settings_commit);
        match rules::merge_custom_rule(&self.settings().custom_rules, rule) {
            Some(text) => self.set_custom_rules_locked(text).map(|()| true),
            None => Ok(false),
        }
    }

    /// Parses `CustomRule.list` into structured rules for visual editing.
    pub fn custom_rules_parsed(&self) -> Vec<rules::CustomRule> {
        rules::parse_custom_rule_list(&self.settings().custom_rules)
    }

    /// Normalizes, validates and adds a structured custom rule.
    pub fn add_structured_custom_rule(
        self: &Arc<Self>,
        kind: rules::CustomRuleKind,
        raw_value: &str,
        target: &str,
    ) -> Result<bool> {
        let value = rules::normalize_custom_value(kind, raw_value);
        if let Err(e) = rules::validate_custom_value(kind, &value) {
            bail!("{e}");
        }
        let target = target.trim();
        if target.is_empty() {
            bail!("missing target");
        }
        let line = rules::format_custom_rule_line(kind, &value, target, true);
        self.add_custom_rule(&line)
    }

    /// Updates one structured custom rule in place, preserving comments & surrounding lines.
    pub fn update_custom_rule(
        self: &Arc<Self>,
        line_index: usize,
        kind: rules::CustomRuleKind,
        raw_value: &str,
        target: &str,
        enabled: bool,
    ) -> Result<()> {
        let value = rules::normalize_custom_value(kind, raw_value);
        if let Err(e) = rules::validate_custom_value(kind, &value) {
            bail!("{e}");
        }
        let target = target.trim();
        if target.is_empty() {
            bail!("missing target");
        }
        let _commit = crate::lock(&self.settings_commit);
        let current = self.settings().custom_rules;
        if let Some(next) =
            rules::update_custom_rule_line(&current, line_index, kind, &value, target, enabled)
        {
            self.set_custom_rules_locked(next)?;
        }
        Ok(())
    }

    /// Enables or disables one custom rule line without deleting it.
    pub fn set_custom_rule_enabled(
        self: &Arc<Self>,
        line_index: usize,
        enabled: bool,
    ) -> Result<()> {
        let _commit = crate::lock(&self.settings_commit);
        let current = self.settings().custom_rules;
        if let Some(next) = rules::set_custom_rule_enabled(&current, line_index, enabled) {
            self.set_custom_rules_locked(next)?;
        }
        Ok(())
    }

    /// Removes one custom rule line from `CustomRule.list`.
    pub fn remove_custom_rule(self: &Arc<Self>, line_index: usize) -> Result<()> {
        let _commit = crate::lock(&self.settings_commit);
        let current = self.settings().custom_rules;
        if let Some(next) = rules::remove_custom_rule_line(&current, line_index) {
            self.set_custom_rules_locked(next)?;
        }
        Ok(())
    }

    /// Moves one custom rule up (`delta < 0`) or down (`delta > 0`) among rule lines.
    pub fn move_custom_rule(self: &Arc<Self>, line_index: usize, delta: isize) -> Result<()> {
        let _commit = crate::lock(&self.settings_commit);
        let current = self.settings().custom_rules;
        if let Some(next) = rules::move_custom_rule_line(&current, line_index, delta) {
            self.set_custom_rules_locked(next)?;
        }
        Ok(())
    }

    // --------------------------------------------------- custom rule groups

    pub fn custom_rule_groups(&self) -> Vec<CustomRuleGroup> {
        self.with(|s| s.custom_groups.clone())
    }

    /// One writer owns both documents. Publish a complete snapshot only after
    /// every required write succeeds, just as we do for subscriptions.
    fn edit_groups<R>(
        self: &Arc<Self>,
        edit: impl FnOnce(&mut Vec<CustomRuleGroup>, &mut String) -> Result<R>,
    ) -> Result<R> {
        let _commit = crate::lock(&self.settings_commit);
        let (old, old_text) =
            self.with(|s| (s.custom_groups.clone(), s.settings.custom_rules.clone()));
        let mut next = old.clone();
        let mut text = old_text.clone();
        let value = edit(&mut next, &mut text)?;
        let text_changed = text != old_text;
        if next == old && !text_changed {
            return Ok(value);
        }
        if text_changed {
            self.store
                .commit_group_text(&old, &next, &old_text, &text)?;
        } else {
            self.store.save_custom_rule_groups(&next)?;
        }
        self.with(|s| {
            s.custom_groups = next;
            s.settings.custom_rules = text;
        });
        if text_changed {
            self.emit(Event::Settings);
        }
        self.emit(Event::RuleProviders);
        self.request_reload();
        Ok(value)
    }

    fn report_group_edit(&self, result: Result<()>) {
        if let Err(e) = result {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
    }

    pub fn create_custom_rule_group(
        self: &Arc<Self>,
        name: String,
        target: String,
        own_group: bool,
    ) -> Result<String> {
        self.edit_groups(|groups, _| {
            let name = name.trim();
            anyhow::ensure!(!name.is_empty(), "group name cannot be empty");
            anyhow::ensure!(
                !groups.iter().any(|g| g.name.eq_ignore_ascii_case(name)),
                "group `{name}` already exists"
            );
            let target = target.trim();
            let mut g = CustomRuleGroup {
                id: new_id(),
                name: name.into(),
                target: if target.is_empty() { "proxy" } else { target }.into(),
                enabled: true,
                own_group,
                pick: None,
                region: String::new(),
            };
            g.own_group &= g.can_own_group();
            let id = g.id.clone();
            groups.push(g);
            Ok(id)
        })
    }

    pub fn rename_custom_rule_group(self: &Arc<Self>, id: &str, new_name: String) -> Result<()> {
        self.edit_groups(|groups, text| {
            let name = new_name.trim();
            anyhow::ensure!(!name.is_empty(), "group name cannot be empty");
            anyhow::ensure!(
                !groups
                    .iter()
                    .any(|g| g.id != id && g.name.eq_ignore_ascii_case(name)),
                "group `{name}` already exists"
            );
            let g = groups
                .iter_mut()
                .find(|g| g.id == id)
                .context("group not found")?;
            let old = std::mem::replace(&mut g.name, name.into());
            *text =
                rules::rename_custom_rule_group_in_text(text, &old, name, Some(g.display_target()));
            Ok(())
        })
    }

    pub fn set_custom_rule_group_target(
        self: &Arc<Self>,
        id: &str,
        target: String,
        own_group: bool,
    ) {
        self.report_group_edit(self.edit_groups(|groups, text| {
            let g = groups
                .iter_mut()
                .find(|g| g.id == id)
                .context("group not found")?;
            g.target = target;
            g.own_group = own_group && g.can_own_group();
            *text = rules::sync_custom_group_target_in_text(text, &g.name, g.display_target());
            Ok(())
        }));
    }

    pub fn set_custom_rule_group_enabled(self: &Arc<Self>, id: &str, enabled: bool) {
        self.report_group_edit(self.edit_groups(|groups, _| {
            let g = groups
                .iter_mut()
                .find(|g| g.id == id)
                .context("group not found")?;
            g.enabled = enabled;
            Ok(())
        }));
    }

    pub fn move_custom_rule_group(self: &Arc<Self>, id: &str, delta: isize) {
        self.report_group_edit(self.edit_groups(|groups, _| {
            let i = groups
                .iter()
                .position(|g| g.id == id)
                .context("group not found")?;
            let j = i.saturating_add_signed(delta).min(groups.len() - 1);
            let item = groups.remove(i);
            groups.insert(j, item);
            Ok(())
        }));
    }

    pub fn remove_custom_rule_group(self: &Arc<Self>, id: &str) {
        self.report_group_edit(self.edit_groups(|groups, text| {
            let i = groups
                .iter()
                .position(|g| g.id == id)
                .context("group not found")?;
            let g = groups.remove(i);
            let fallback = g.own_group.then_some(g.target.as_str());
            *text = rules::ungroup_custom_rule_group_in_text(text, &g.name, fallback);
            Ok(())
        }));
    }

    /// The custom rule group behind a group tag on the Proxies page, if it is one.
    pub fn custom_rule_group_for_tag(&self, tag: &str) -> Option<CustomRuleGroup> {
        self.with(|s| {
            let id = s.meta.custom_rule_groups.get(tag)?;
            s.custom_groups.iter().find(|g| g.id == *id).cloned()
        })
    }

    /// The Proxies-page group tag currently allocated to a custom rule group, if it has one.
    pub fn custom_rule_group_tag_for(&self, group_id: &str) -> Option<String> {
        self.with(|s| {
            s.meta
                .custom_rule_groups
                .iter()
                .find(|(_, id)| id.as_str() == group_id)
                .map(|(tag, _)| tag.clone())
        })
    }

    /// How a custom rule group's node group picks its node (Manual / Auto strategy + Region).
    /// Applied live through the Clash API without restarting sing-box.
    pub fn set_custom_rule_group_pick(
        self: &Arc<Self>,
        id: &str,
        pick: Option<AutoStrategy>,
        region: &str,
    ) {
        let result = self.edit_groups(|groups, _| {
            let g = groups
                .iter_mut()
                .find(|g| g.id == id)
                .context("group not found")?;
            let changed = g.pick != pick || g.region != region;
            g.pick = pick;
            g.region = region.to_owned();
            Ok(changed)
        });
        if matches!(result, Ok(true)) {
            self.wake_auto.notify_one();
            self.refresh_proxies();
        }
        self.report_group_edit(result.map(|_| ()));
    }

    /// Normalizes, validates and adds a structured custom rule into Ungrouped (`None`)
    /// or the specified custom rule group (`Some(group_id)`).
    pub fn add_structured_custom_rule_in_group(
        self: &Arc<Self>,
        kind: rules::CustomRuleKind,
        raw_value: &str,
        target: &str,
        group_id: Option<&str>,
    ) -> Result<bool> {
        let value = rules::normalize_custom_value(kind, raw_value);
        if let Err(e) = rules::validate_custom_value(kind, &value) {
            bail!("{e}");
        }
        let _commit = crate::lock(&self.settings_commit);
        let group = group_id
            .and_then(|gid| self.with(|s| s.custom_groups.iter().find(|g| g.id == gid).cloned()));
        anyhow::ensure!(group_id.is_none() || group.is_some(), "group not found");
        let effective_target = match &group {
            Some(g) => g.display_target().to_string(),
            None => {
                let t = target.trim();
                if t.is_empty() {
                    bail!("missing target");
                }
                t.to_string()
            }
        };
        let line = rules::format_custom_rule_line(kind, &value, &effective_target, true);
        let group_name = group.as_ref().map(|g| g.name.as_str());
        match rules::add_custom_rule_in_group(&self.settings().custom_rules, &line, group_name) {
            Some(text) => self.set_custom_rules_locked(text).map(|()| true),
            None => Ok(false),
        }
    }

    /// Moves a custom rule into a custom rule group (`Some(group_id)`) or back to
    /// Ungrouped (`None`). When moved into a group, its target follows the group.
    pub fn move_custom_rule_to_group(
        self: &Arc<Self>,
        line_index: usize,
        group_id: Option<&str>,
    ) -> Result<()> {
        let _commit = crate::lock(&self.settings_commit);
        let dest = group_id
            .and_then(|gid| self.with(|s| s.custom_groups.iter().find(|g| g.id == gid).cloned()));
        if group_id.is_some() && dest.is_none() {
            bail!("group not found");
        }
        let current = self.settings().custom_rules;
        // If moving back to Ungrouped from an own_group custom group, keep a valid target.
        let (group_name, new_target): (Option<&str>, Option<String>) = match &dest {
            Some(g) => (Some(g.name.as_str()), Some(g.display_target().to_string())),
            None => (None, None),
        };
        if let Some(next) = rules::move_custom_rule_to_group(
            &current,
            line_index,
            group_name,
            new_target.as_deref(),
        ) {
            self.set_custom_rules_locked(next)?;
        }
        Ok(())
    }

    /// Applies saves of `CustomRule.list` made outside the app, by any editor.
    pub(super) async fn custom_rules_loop(self: Arc<Self>) {
        let path = self.store.paths.custom_rules_file();
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            // Serialize the read with edits so an old poll cannot undo a newer commit.
            let _commit = crate::lock(&self.settings_commit);
            if self.store.require_write(&path).is_err() {
                continue;
            }
            // A file being replaced may be missing or half-written for a moment.
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if text != self.settings().custom_rules {
                self.log_app(LogLevel::Info, "CustomRule.list changed; applying it");
                self.publish_rule_text(text);
            }
        }
    }
}
