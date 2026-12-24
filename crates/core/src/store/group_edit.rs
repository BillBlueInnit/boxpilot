//! A group rename, retarget or deletion can also edit CustomRule.list.
//! The list replacement commits the pair. After interruption, restore only
//! the group snapshot we actually wrote, never an external edit.
use super::{Paths, Store, write_json};
use crate::rules::CustomRuleGroup;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Deserialize, Serialize)]
struct Edit {
    before: Vec<CustomRuleGroup>,
    after: Vec<CustomRuleGroup>,
    old_text: String,
    new_text: String,
}

impl Paths {
    pub(crate) fn group_edit_file(&self) -> PathBuf {
        self.root.join("custom_rule_edit.pending.json")
    }
}

impl Store {
    fn block_group_edit(&self, error: anyhow::Error) {
        for path in [
            self.paths.custom_rule_groups_file(),
            self.paths.custom_rules_file(),
        ] {
            let _ = self
                .recovery
                .block(&path, format!("rule edit recovery required: {error:#}"));
        }
    }

    pub(crate) fn recover_group_edit(&self) {
        if let Err(error) = self.reconcile_group_edit() {
            self.block_group_edit(error);
        }
    }

    fn reconcile_group_edit(&self) -> Result<()> {
        let journal = self.paths.group_edit_file();
        let Some(edit) = self.recovery.read::<Edit>(&journal)? else {
            return Ok(());
        };
        let groups = self
            .recovery
            .read::<Vec<CustomRuleGroup>>(&self.paths.custom_rule_groups_file())?
            .unwrap_or_default();
        let text = std::fs::read_to_string(self.paths.custom_rules_file())?;
        if groups == edit.after && text == edit.old_text {
            self.save_custom_rule_groups(&edit.before)?;
        } else {
            ensure!(
                (groups == edit.before && text == edit.old_text)
                    || (groups == edit.after && text == edit.new_text),
                "rule files changed externally while {} was pending",
                journal.display()
            );
        }
        std::fs::remove_file(journal)?;
        Ok(())
    }

    pub(crate) fn commit_group_text(
        &self,
        before: &[CustomRuleGroup],
        after: &[CustomRuleGroup],
        old_text: &str,
        new_text: &str,
    ) -> Result<()> {
        let path = self.paths.custom_rules_file();
        let journal = self.paths.group_edit_file();
        self.require_write(&path)?;
        self.require_write(&self.paths.custom_rule_groups_file())?;
        ensure!(
            std::fs::read_to_string(&path)? == old_text,
            "custom rules changed on disk; reload before editing"
        );
        write_json(
            &journal,
            &Edit {
                before: before.to_vec(),
                after: after.to_vec(),
                old_text: old_text.to_owned(),
                new_text: new_text.to_owned(),
            },
        )?;
        let result = self
            .save_custom_rule_groups(after)
            .and_then(|_| self.save_custom_rules(new_text));
        if result.is_err() {
            self.recover_group_edit();
        } else if let Err(e) = std::fs::remove_file(journal) {
            self.block_group_edit(e.into());
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;
    use tokio::runtime::Handle;

    #[tokio::test]
    async fn interruption_recovers_both_sides_of_the_rule_list_commit() {
        for committed in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let paths = Paths::at(dir.path().into());
            let store = Store::new(paths.clone()).unwrap();
            let old = CustomRuleGroup {
                id: "grp".into(),
                name: "Old".into(),
                ..Default::default()
            };
            let new = CustomRuleGroup {
                name: "New".into(),
                ..old.clone()
            };
            let edit = Edit {
                before: vec![old],
                after: vec![new],
                old_text: "#!group Old\nDOMAIN,server.test,direct".into(),
                new_text: "#!group New\nDOMAIN,server.test,direct".into(),
            };
            store.save_custom_rules(&edit.old_text).unwrap();
            write_json(&paths.group_edit_file(), &edit).unwrap();
            store.save_custom_rule_groups(&edit.after).unwrap();
            if committed {
                store.save_custom_rules(&edit.new_text).unwrap();
            }
            let (engine, _) = Engine::with_paths(Handle::current(), paths.clone()).unwrap();
            assert!(engine.recovery_messages().is_empty());
            assert_eq!(
                engine.custom_rule_groups(),
                if committed { edit.after } else { edit.before }
            );
            assert_eq!(
                engine.settings().custom_rules,
                if committed {
                    edit.new_text
                } else {
                    edit.old_text
                }
            );
            assert!(!paths.group_edit_file().exists());
        }
    }
}
