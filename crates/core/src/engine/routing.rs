use super::*;
use crate::routing::{Candidate, Output, Pool, Rule};

fn insert_named_pool(book: &mut crate::routing::Routing, name: &str, pool: Pool) -> Result<String> {
    let name = name.trim();
    anyhow::ensure!(
        !name.is_empty() && name.chars().count() <= 48 && !name.chars().any(char::is_control),
        "invalid pool name"
    );
    anyhow::ensure!(
        !book
            .named_pools
            .values()
            .any(|n| n.to_lowercase() == name.to_lowercase()),
        "duplicate pool name"
    );
    let key = format!("pool:{}", new_id());
    book.named_pools.insert(key.clone(), name.to_owned());
    book.pools.insert(key.clone(), pool);
    Ok(key)
}

impl Engine {
    /// A credential-free snapshot for client editors, including before startup.
    pub fn routing_nodes(&self) -> Vec<Candidate> {
        self.with(|st| {
            let mut seen = HashSet::new();
            // Allocate in compiler order so same-name nodes can have different countries.
            let mut tags = crate::config::TagAllocator::new();
            let multi = st
                .subs
                .iter()
                .filter(|s| s.enabled && st.nodes.get(&s.id).is_some_and(|v| !v.is_empty()))
                .count()
                > 1;
            let mut result = Vec::new();
            for sub in st.subs.iter().filter(|s| s.enabled) {
                let source = if sub.name.is_empty() {
                    "Subscription"
                } else {
                    &sub.name
                };
                let mut shared = false;
                for n in st.nodes.get(&sub.id).into_iter().flatten() {
                    if self
                        .host
                        .as_ref()
                        .is_some_and(|host| !host.supports(&n.protocol))
                    {
                        continue;
                    }
                    let mut candidate = Candidate::from_node(n, source);
                    let tag = tags.alloc(&n.name);
                    shared |= st.settings.routing.owner(&candidate.key).is_none();
                    if let Some(country) = st.countries.get(&tag) {
                        candidate.country.clone_from(&country.code);
                    }
                    if seen.insert(candidate.key.clone()) {
                        result.push(candidate);
                    }
                }
                if multi && shared {
                    tags.alloc(source);
                }
            }
            result
        })
    }

    pub fn save_priority_rule(self: &Arc<Self>, r: Rule, pool: Pool) -> Result<()> {
        self.save_route(r, pool, "")
    }

    /// Creating a pool and its first route is one settings transaction.
    /// A reference to a saved pool never updates that pool as a side effect.
    pub fn save_route(self: &Arc<Self>, mut r: Rule, pool: Pool, name: &str) -> Result<()> {
        let name = name.trim();
        if r.output == Output::Group {
            let exists = if let Some(id) = r.pool_id.strip_prefix("rule:") {
                self.rule_providers()
                    .iter()
                    .any(|p| p.id == id && p.enabled && p.own_group && p.can_own_group())
            } else {
                self.custom_rule_groups()
                    .iter()
                    .any(|g| g.id == r.pool_id && g.enabled && g.own_group && g.can_own_group())
            };
            anyhow::ensure!(exists, "missing group");
        } else if r.output != Output::Auto {
            r.pool_id.clear();
        }
        let catalog = self.routing_nodes();
        if r.output != Output::Fixed {
            r.exclusive = false;
            r.fixed.clear();
        }
        // Do not persist URLs with credentials, paths, or query strings.
        for c in &mut r.conditions {
            if c.kind != crate::routing::Kind::Service {
                c.value = c.normalized()?.join("|");
            }
        }
        self.try_settings(move |s| {
            let book = &mut s.routing;
            let id = r.id.clone();
            book.pools.remove(&r.key());
            if r.output == Output::Auto {
                if r.pool_id.is_empty() {
                    if name.is_empty() {
                        book.pools.insert(r.key(), pool);
                    } else {
                        r.pool_id = insert_named_pool(book, name, pool)?;
                    }
                }
            } else if r.output == Output::Fixed {
                anyhow::ensure!(catalog.iter().any(|n| n.key == r.fixed), "missing node");
            }
            let auto = r.output == Output::Auto;
            if let Some(old) = book.rules.iter_mut().find(|old| old.id == id) {
                *old = r;
            } else {
                book.rules.insert(0, r);
            }
            book.validate()?;
            if auto {
                let route = book
                    .rules
                    .iter()
                    .find(|it| it.id == id)
                    .context("missing rule")?;
                anyhow::ensure!(
                    catalog.iter().any(|n| book.eligible(route, n)),
                    "no eligible node"
                );
            }
            Ok(())
        })
    }

    pub fn move_priority_rule(self: &Arc<Self>, id: &str, delta: isize) -> Result<()> {
        self.try_settings(|s| {
            let rules = &mut s.routing.rules;
            let idx = rules
                .iter()
                .position(|r| r.id == id)
                .context("missing rule")?;
            let to = idx.saturating_add_signed(delta).min(rules.len() - 1);
            rules.swap(idx, to);
            Ok(())
        })
    }

    pub fn remove_priority_rule(self: &Arc<Self>, id: &str) -> Result<()> {
        self.try_settings(|s| {
            s.routing.rules.retain(|r| r.id != id);
            let key = format!("route:{id}");
            s.routing.pools.remove(&key);
            s.auto_excluded.remove(&key);
            Ok(())
        })
    }

    /// Create a reusable pool without changing the global selector or any rules.
    pub fn create_named_pool(self: &Arc<Self>, name: &str, pool: Pool) -> Result<()> {
        let nodes = self.routing_nodes();
        self.try_settings(move |s| {
            anyhow::ensure!(
                nodes
                    .iter()
                    .any(|n| pool.accepts(n) && s.routing.owner(&n.key).is_none()),
                "no eligible node"
            );
            insert_named_pool(&mut s.routing, name, pool)?;
            Ok(())
        })
    }

    pub fn remove_named_pool(self: &Arc<Self>, key: &str) -> Result<()> {
        self.try_settings(|s| {
            let book = &mut s.routing;
            anyhow::ensure!(!book.rules.iter().any(|r| r.pool_id == key), "pool in use");
            book.named_pools.remove(key).context("missing node pool")?;
            book.pools.remove(key);
            Ok(())
        })
    }

    pub fn set_pool(self: &Arc<Self>, key: &str, pool: Pool) -> Result<()> {
        let catalog = self.routing_nodes();
        self.try_settings(|s| {
            let named = s.routing.named_pools.contains_key(key);
            anyhow::ensure!(named || !key.starts_with("pool:"), "missing node pool");
            if !named && pool == Pool::default() {
                s.routing.pools.remove(key);
            } else {
                anyhow::ensure!(
                    catalog
                        .iter()
                        .any(|n| pool.accepts(n) && s.routing.owner(&n.key).is_none()),
                    "no eligible node"
                );
                s.routing.pools.insert(key.into(), pool);
            }
            Ok(())
        })
    }

    pub fn priority_group(&self, tag: &str) -> Option<Rule> {
        self.with(|s| {
            let id = s.meta.priority_groups.get(tag)?;
            s.settings
                .routing
                .rules
                .iter()
                .find(|r| &r.id == id)
                .cloned()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::{Condition, Kind};

    const NODES: &str = "http://127.0.0.1:41111#Private\nhttp://127.0.0.1:41112#Shared\nhttp://127.0.0.1:41113#Extra";
    fn setup() -> (tempfile::TempDir, Arc<Engine>) {
        let root = tempfile::tempdir().unwrap();
        let (engine, _) =
            Engine::isolated(Handle::current(), Paths::at(root.path().into())).unwrap();
        engine.update_settings(|s| {
            s.auto_start_core = false;
            s.bypass_cn = false;
            s.block_ads = false;
            s.auto_test_nodes = false;
        });
        engine.add_local_nodes(NODES).unwrap();
        (root, engine)
    }
    fn exclusive(engine: &Arc<Engine>) -> Rule {
        let r = Rule {
            output: Output::Fixed,
            conditions: vec![Condition {
                kind: Kind::Service,
                value: "Gemini".into(),
            }],
            exclusive: true,
            fixed: engine.routing_nodes()[0].key.clone(),
            ..Rule::default()
        };
        engine
            .save_priority_rule(r.clone(), Pool::default())
            .unwrap();
        r
    }
    #[tokio::test]
    async fn pool_reuse_is_atomic_and_survives_the_original_rule() {
        let (root, engine) = setup();
        let nodes = engine.routing_nodes();
        let only = |i: usize| Pool {
            selected: Some([nodes[i].key.clone()].into()),
            ..Pool::default()
        };
        let mut r = Rule {
            output: Output::Auto,
            ..Rule::default()
        };
        r.conditions[0].value = "one.test".into();
        assert!(
            engine
                .save_route(
                    r.clone(),
                    Pool {
                        selected: Some(Default::default()),
                        ..Pool::default()
                    },
                    "West"
                )
                .is_err()
        );
        assert!(engine.settings().routing.named_pools.is_empty());
        engine.save_route(r.clone(), only(1), "West").unwrap();
        let key = engine.settings().routing.rules[0].pool_id.clone();
        let mut other = Rule {
            output: Output::Auto,
            ..Rule::default()
        };
        other.conditions[0].value = "two.test".into();
        assert!(engine.save_route(other.clone(), only(0), "west").is_err());
        other.pool_id = key.clone();
        engine
            .save_priority_rule(other.clone(), Pool::default())
            .unwrap();
        assert!(engine.remove_named_pool(&key).is_err());
        assert_eq!(engine.settings().routing.pools[&key], only(1));
        engine.set_pool(&key, only(2)).unwrap();
        let cfg = engine.preview_config();
        let selectors: Vec<_> = cfg["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["tag"].as_str().unwrap().starts_with("Route · "))
            .collect();
        assert_eq!(selectors.len(), 2);
        assert!(
            selectors
                .iter()
                .all(|v| v["outbounds"] == serde_json::json!(["Extra"]))
        );
        engine.remove_priority_rule(&r.id).unwrap();
        let (e, _) = Engine::isolated(Handle::current(), Paths::at(root.path().into())).unwrap();
        let mut book = e.settings().routing;
        assert_eq!(book.named_pools[&key], "West");
        assert!(book.eligible(&other, &nodes[2]));
        book.pools.remove(&key);
        assert!(!book.eligible(&other, &nodes[2]));
        e.remove_priority_rule(&other.id).unwrap();
        e.remove_named_pool(&key).unwrap();
        assert!(e.settings().routing.is_empty());
    }

    #[tokio::test]
    async fn group_exit_follows_renames_and_blocks_on_disable() {
        let (_root, engine) = setup();
        let group = engine
            .create_custom_rule_group("Work".into(), "proxy".into(), true)
            .unwrap();
        let mut r = Rule {
            output: Output::Group,
            pool_id: group.clone(),
            ..Rule::default()
        };
        r.conditions[0].value = "shared.test".into();
        engine.save_priority_rule(r, Pool::default()).unwrap();
        engine
            .rename_custom_rule_group(&group, "Office".into())
            .unwrap();
        let target = || engine.test_rule_match("shared.test").unwrap().target;
        assert_eq!(target(), "Office");
        assert!(
            engine.preview_config()["route"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["domain_suffix"][0] == "shared.test" && r["outbound"] == "Office")
        );
        engine.set_custom_rule_group_enabled(&group, false);
        assert_eq!(target(), "reject");
        assert!(
            engine.preview_config()["route"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["domain_suffix"][0] == "shared.test" && r["action"] == "reject")
        );
    }

    #[tokio::test]
    async fn standalone_pool_never_modifies_global_selection_or_rules() {
        let (_root, engine) = setup();
        let owner = exclusive(&engine);
        let select = |i: usize| Pool {
            selected: Some([engine.routing_nodes()[i].key.clone()].into()),
            ..Pool::default()
        };
        engine.set_pool("auto", select(2)).unwrap();
        assert!(engine.create_named_pool("  ", select(1)).is_err());
        assert!(engine.create_named_pool("Reserved", select(0)).is_err());
        engine.create_named_pool(" Work ", select(1)).unwrap();
        assert!(engine.create_named_pool("work", select(2)).is_err());
        let book = engine.settings().routing;
        assert_eq!(book.rules, vec![owner]);
        assert_eq!(book.pools["auto"], select(2));
        assert_eq!(book.named_pools.len(), 1);
        let (key, name) = book.named_pools.first_key_value().unwrap();
        assert_eq!(name, "Work");
        assert_eq!(book.pools[key], select(1));
        let mut r = Rule {
            output: Output::Auto,
            pool_id: key.clone(),
            ..Rule::default()
        };
        r.conditions[0].value = "work.test".into();
        engine.save_priority_rule(r, Pool::default()).unwrap();
        assert!(engine.remove_named_pool(key).is_err());
        assert_eq!(engine.settings().routing.pools["auto"], select(2));
    }

    #[tokio::test]
    async fn ai_preset_stays_below_web_exceptions_and_imports_even_offline() {
        let (_root, engine) = setup();
        let id = engine.add_service_preset("ai").unwrap();
        let mut web = Rule {
            output: Output::Fixed,
            fixed: engine.routing_nodes()[0].key.clone(),
            exclusive: true,
            ..Rule::default()
        };
        web.conditions[0] = Condition {
            kind: Kind::Service,
            value: "Gemini Web".into(),
        };
        engine.save_priority_rule(web, Pool::default()).unwrap();
        engine
            .set_custom_rules(
                "DOMAIN-SUFFIX,special.openai.com,direct\nPROCESS-NAME,custom-tool.exe,direct"
                    .into(),
            )
            .unwrap();
        let target = |q: &str| engine.test_rule_match(q).unwrap().target;
        for q in ["gemini.google.com", "assets.gemini.gstatic.com"] {
            assert_eq!(target(q), "Private");
        }
        for q in [
            "chatgpt.com",
            "api.openai.com",
            "cdn.oaistatic.com",
            "claude.ai",
            "api.anthropic.com",
            "bridge.claudeusercontent.com",
            "claude.app",
            "antigravity.google",
            "daily-cloudcode-pa.googleapis.com",
            "aicode.googleapis.com",
            "businessaicode.us.rep.googleapis.com",
            "aistudio.google.com",
            "generativelanguage.googleapis.com",
        ] {
            let hit = engine.test_rule_match(q).unwrap();
            assert_eq!(hit.target, "AI Services", "{q}");
            assert!(!hit.approximate);
        }
        for q in [
            "accounts.google.com",
            "maps.googleapis.com",
            "image.gstatic.com",
            "notchatgpt.com",
            "claude.ai.example.org",
            "generic-tool.exe",
        ] {
            assert_ne!(target(q), "AI Services", "{q}");
        }
        assert_eq!(target("special.openai.com"), "direct");
        let provider = RuleProvider {
            id: "manual".into(),
            name: "Personal".into(),
            stored: Some(rules::RuleFormat::SingBoxSource),
            target: "direct".into(),
            ..RuleProvider::default()
        };
        std::fs::create_dir_all(engine.rules_dir()).unwrap();
        let file = crate::config::provider_file(&engine.rules_dir(), &provider).unwrap();
        std::fs::write(
            file,
            r#"{"version":1,"rules":[{"domain_suffix":["chatgpt.com"]}]}"#,
        )
        .unwrap();
        engine.with(|s| s.providers.push(provider));
        assert_eq!(target("chatgpt.com"), "direct");
        let cfg = engine.preview_config();
        let rules = cfg["route"]["rules"].as_array().unwrap();
        let ai_tag = format!("rp-{id}-builtin");
        let ai = rules
            .iter()
            .position(|r| r["rule_set"][0] == ai_tag)
            .unwrap();
        for before in [
            rules
                .iter()
                .position(|r| r["rule_set"][0] == "rp-manual")
                .unwrap(),
            rules
                .iter()
                .position(|r| r["domain_suffix"][0] == "gemini.google.com")
                .unwrap(),
            rules
                .iter()
                .position(|r| r["domain_suffix"][0] == "special.openai.com")
                .unwrap(),
        ] {
            assert!(before < ai);
        }
        assert_eq!(rules[ai]["outbound"], "AI Services");
        assert!(
            cfg["route"]["rule_set"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["tag"] == ai_tag && s["type"] == "inline")
        );
        engine.set_rule_provider_enabled(&id, false);
        assert_ne!(target("api.anthropic.com"), "AI Services");
        assert_eq!(target("gemini.google.com"), "Private");
    }

    #[tokio::test]
    async fn region_pool_intersects_service_members_and_unknowns_fail_closed() {
        let (_root, engine) = setup();
        let id = engine.add_service_preset("ai").unwrap();
        let key = format!("rule:{id}");
        engine.with(|s| {
            for (name, code) in [("Private", "CA"), ("Shared", "CA"), ("Extra", "JP")] {
                s.countries.insert(
                    name.into(),
                    geo::Country {
                        code: code.into(),
                        origin: geo::Origin::Name,
                    },
                );
            }
        });
        exclusive(&engine);
        engine
            .set_pool(
                &key,
                Pool {
                    region: "CA".into(),
                    ..Pool::default()
                },
            )
            .unwrap();
        let mut extra = Rule {
            output: Output::Group,
            pool_id: key.clone(),
            ..Rule::default()
        };
        extra.conditions[0].value = "extra.test".into();
        engine.save_priority_rule(extra, Pool::default()).unwrap();
        let cfg = engine.preview_config();
        let ai = cfg["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["tag"] == "AI Services")
            .unwrap();
        assert_eq!(ai["outbounds"], serde_json::json!(["Shared"]));
        assert_eq!(ai["default"], "Shared");
        assert_eq!(
            engine.test_rule_match("extra.test").unwrap().target,
            "AI Services"
        );
        engine.with(|s| {
            s.countries.remove("Shared");
        });
        for query in ["extra.test", "chatgpt.com"] {
            assert_eq!(engine.test_rule_match(query).unwrap().target, "reject");
        }
        let cfg = engine.preview_config();
        assert!(
            cfg["route"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["rule_set"][0] == format!("rp-{id}-builtin") && r["action"] == "reject")
        );
    }

    #[test]
    fn resetting_downloaded_rules_preserves_manual_groups() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let root = tempfile::tempdir().unwrap();
        let (engine, _) =
            Engine::isolated(rt.handle().clone(), Paths::at(root.path().into())).unwrap();
        let group = engine
            .create_custom_rule_group("Work".into(), "direct".into(), false)
            .unwrap();
        engine
            .set_custom_rules("#!group Work\nDOMAIN,example.org,proxy".into())
            .unwrap();
        engine.add_service_preset("ai").unwrap();
        engine.reset_blocking(ResetScope {
            settings: false,
            rule_sets: true,
            subscriptions: false,
            caches: false,
        });
        let (restored, _) =
            Engine::isolated(rt.handle().clone(), Paths::at(root.path().into())).unwrap();
        assert!(restored.rule_providers().is_empty());
        assert_eq!(restored.custom_rule_groups()[0].id, group);
        assert_eq!(
            restored.test_rule_match("example.org").unwrap().target,
            "direct"
        );
    }

    #[tokio::test]
    async fn offline_bulk_edit_does_not_refresh_remote_sets() {
        let (_root, engine) = setup();
        let id = engine.add_service_preset("ai").unwrap();
        engine.set_rule_providers_enabled(std::slice::from_ref(&id), false);
        engine.set_rule_providers_enabled(std::slice::from_ref(&id), true);
        tokio::task::yield_now().await;
        assert!(!engine.is_updating(&id));
        assert!(engine.rule_providers()[0].last_attempt.is_none());
        assert_eq!(
            engine.test_rule_match("api.openai.com").unwrap().target,
            "AI Services"
        );
    }

    fn pooled(engine: &Arc<Engine>) -> Rule {
        let items = engine.routing_nodes();
        let r = Rule {
            conditions: vec![Condition {
                kind: Kind::Suffix,
                value: "demo.test".into(),
            }],
            output: Output::Auto,
            ..Rule::default()
        };
        let pool = Pool {
            selected: Some([items[0].key.clone(), items[2].key.clone()].into()),
            ..Default::default()
        };
        engine.save_priority_rule(r.clone(), pool).unwrap();
        r
    }

    #[tokio::test]
    async fn a_base_profile_does_not_own_explicit_routes_or_library_additions() {
        let (root, engine) = setup();
        let reserved = exclusive(&engine);
        let dynamic = pooled(&engine);
        let pinned = engine.add_service_preset("github").unwrap();
        let before = engine.settings().routing;
        for profile in rules::RuleProfile::ALL {
            engine.try_apply_rule_profile(profile).unwrap();
            assert_eq!(engine.active_rule_profile(), Some(profile));
            let s = engine.settings();
            assert_eq!(s.final_direct, profile.spec().final_direct);
            assert_eq!(s.routing, before);
            assert_eq!(s.routing.owner(&reserved.fixed), Some(&reserved));
            assert!(s.routing.pools.contains_key(&dynamic.key()));
            let providers = engine.rule_providers();
            let github: Vec<_> = providers
                .iter()
                .filter(|p| p.preset.as_deref() == Some("github"))
                .collect();
            assert_eq!(github.len(), 1);
            assert!(github[0].user_added);
            assert_eq!(github[0].id, pinned);
        }
        let (reopened, _) =
            Engine::isolated(Handle::current(), Paths::at(root.path().into())).unwrap();
        assert_eq!(reopened.settings().routing, before);
        assert!(
            reopened
                .rule_providers()
                .iter()
                .any(|p| p.user_added && p.id == pinned)
        );
    }

    #[tokio::test]
    async fn failed_profile_change_keeps_the_current_rules_and_fallback() {
        let (root, engine) = setup();
        let fixed = exclusive(&engine);
        let prior = engine.settings();
        let providers = engine.rule_providers();
        let file = engine.paths().settings_file();
        let saved = root.path().join("test-settings");
        std::fs::rename(&file, &saved).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(
            engine
                .try_apply_rule_profile(rules::RuleProfile::Daily)
                .is_err()
        );
        assert_eq!(engine.settings(), prior);
        assert_eq!(engine.rule_providers(), providers);
        assert_eq!(engine.store.load_rule_providers(), providers);
        assert_eq!(engine.settings().routing.owner(&fixed.fixed), Some(&fixed));
    }

    #[tokio::test]
    async fn isolated_session_cannot_take_over_system_proxy_or_login() {
        let (_root, engine) = setup();
        let before = engine.settings();
        engine.update_settings(|s| {
            s.system_proxy = true;
            s.run_as_admin = true;
            s.launch_at_login = true;
            s.allow_lan = true;
            s.tun_enabled = true;
            s.mixed_port = 7890;
            s.clash_api_port = 9090;
        });
        assert_eq!(before, engine.settings());
        let ports = HashSet::from([before.clash_api_port, before.mixed_port, before.probe_port]);
        assert_eq!(ports.len(), 3);
    }
    #[tokio::test]
    async fn reserved_node_is_absent_from_every_other_selector_and_raw_target() {
        let (_root, engine) = setup();
        let r = exclusive(&engine);
        let other = pooled(&engine);
        engine
            .set_custom_rules("DOMAIN-SUFFIX,other.test,Private".to_string())
            .unwrap();
        let cfg = engine.preview_config();
        for selector in cfg["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["type"] == "selector")
        {
            assert!(
                !selector["outbounds"]
                    .as_array()
                    .unwrap()
                    .contains(&serde_json::json!("Private"))
            );
            if selector["tag"].as_str().unwrap().starts_with("Route · ") {
                assert_eq!(selector["outbounds"], serde_json::json!(["Extra"]));
            }
        }
        let routes = cfg["route"]["rules"].as_array().unwrap();
        assert!(routes.iter().any(|v|v["outbound"]=="Private"&&v["domain_suffix"][0]=="gemini.google.com"));
        assert!(
            routes
                .iter()
                .any(|v| v["action"] == "reject" && v["domain_suffix"][0] == "other.test")
        );
        assert_eq!(
            engine
                .test_rule_match("https://gemini.google.com/app")
                .unwrap()
                .target,
            "Private"
        );
        assert_eq!(
            engine.test_rule_match("foo.demo.test").unwrap().layer,
            rules::RuleMatchLayer::Priority { id: other.id }
        );
        assert_eq!(
            engine.test_rule_match("other.test").unwrap().target,
            "reject"
        );
        let mut conflict = r.clone();
        conflict.id = new_id();
        conflict.exclusive = false;
        assert!(
            engine
                .save_priority_rule(conflict, Pool::default())
                .is_err()
        );
        engine.remove_priority_rule(&r.id).unwrap();
        assert!(engine.settings().routing.owner(&r.fixed).is_none());
    }

    #[tokio::test]
    async fn combined_ip_and_port_survives_restart_and_unavailable_targets_reject() {
        let (root, engine) = setup();
        let mut route = exclusive(&engine);
        route.conditions = vec![
            Condition {
                kind: Kind::Ip,
                value: "203.0.113.0/24,2001:db8::/32".into(),
            },
            Condition {
                kind: Kind::Port,
                value: "443".into(),
            },
        ];
        engine.save_priority_rule(route, Pool::default()).unwrap();
        let (e, _) = Engine::isolated(Handle::current(), Paths::at(root.path().into())).unwrap();
        assert_eq!(
            e.test_rule_match("203.0.113.7:443").unwrap().target,
            "Private"
        );
        assert_eq!(
            e.test_rule_match("[2001:db8::1]:443").unwrap().target,
            "Private"
        );
        assert_ne!(
            e.test_rule_match("203.0.113.7:80").unwrap().target,
            "Private"
        );
        e.remove_local_node(0).unwrap();
        assert_eq!(
            e.test_rule_match("203.0.113.7:443").unwrap().target,
            "reject"
        );
        assert!(
            e.preview_config()["route"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["mode"] == "and" && v["action"] == "reject")
        );
    }

    #[tokio::test]
    async fn manual_group_is_independent_of_global_auto() {
        let (_root, engine) = setup();
        let nodes = engine.routing_nodes();
        engine
            .set_pool(
                "auto",
                Pool {
                    selected: Some([nodes[1].key.clone()].into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let _ = pooled(&engine);
        let cfg = engine.preview_config();
        let choices = cfg["outbounds"].as_array().unwrap();
        let auto = choices.iter().find(|v| v["tag"] == "Auto").unwrap();
        assert_eq!(auto["outbounds"], serde_json::json!(["Shared"]));
        let group = choices
            .iter()
            .find(|v| {
                v["tag"]
                    .as_str()
                    .unwrap_or_default()
                    .starts_with("Route · ")
            })
            .unwrap();
        assert_eq!(group["outbounds"], serde_json::json!(["Private", "Extra"]));
        assert_eq!(group["interrupt_exist_connections"], false);
        assert!(
            engine
                .set_pool(
                    "auto",
                    Pool {
                        keyword: "none".into(),
                        ..Default::default()
                    }
                )
                .is_err()
        );
    }

    #[tokio::test]
    #[ignore = "use a local sing-box binary and test-only loopback endpoints"]
    async fn validate_priority_config() {
        let (_root, engine) = setup();
        engine.add_service_preset("ai").unwrap();
        exclusive(&engine);
        pooled(&engine);
        let mut r = Rule {
            output: Output::Direct,
            conditions: vec![
                Condition {
                    kind: Kind::Ip,
                    value: "203.0.113.0/24".into(),
                },
                Condition {
                    kind: Kind::Port,
                    value: "443".into(),
                },
            ],
            ..Rule::default()
        };
        engine
            .save_priority_rule(r.clone(), Pool::default())
            .unwrap();
        let bin = std::path::PathBuf::from(std::env::var_os("SING_BOX").unwrap());
        for i in 0..3 {
            let cfg = engine.preview_config();
            let path = engine.paths().config_file();
            std::fs::write(&path, serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
            process::check_config(&bin, &path, &engine.paths().run_dir)
                .await
                .unwrap();
            if i == 0 {
                engine.remove_local_node(2).unwrap();
                r.all = false;
                engine
                    .save_priority_rule(r.clone(), Pool::default())
                    .unwrap();
            }
            if i == 1 {
                engine.remove_local_node(1).unwrap();
            }
        }
    }

    /// Three local HTTP proxies record the selected egress. No remote destination is contacted.
    #[tokio::test]
    #[ignore = "requires a local sing-box binary"]
    async fn live_routing_uses_only_permitted_loopback_egress() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        use tokio::net::{TcpListener, TcpStream};

        async fn headers(stream: &mut BufReader<TcpStream>) -> std::io::Result<String> {
            let mut line = String::new();
            let mut first = String::new();
            loop {
                line.clear();
                if stream.read_line(&mut line).await? == 0 {
                    return Err(std::io::ErrorKind::UnexpectedEof.into());
                }
                if line.trim().is_empty() {
                    return Ok(first);
                }
                if first.is_empty() {
                    first.clone_from(&line);
                }
            }
        }

        // Each local HTTP proxy answers CONNECT itself and identifies the exit
        // on every ping, so a buffered response cannot hide a dropped tunnel.
        async fn serve(socket: TcpStream, label: &str) -> std::io::Result<()> {
            let mut stream = BufReader::new(socket);
            assert!(headers(&mut stream).await?.starts_with("CONNECT "));
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await?;
            let mut line = String::new();
            while stream.read_line(&mut line).await? != 0 {
                stream
                    .write_all(format!("{label} {line}").as_bytes())
                    .await?;
                line.clear();
            }
            Ok(())
        }

        async fn tunnel(port: u16, domain: &str) -> BufReader<TcpStream> {
            let socket = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let mut stream = BufReader::new(socket);
            let req = format!("CONNECT {domain}:443 HTTP/1.1\r\nHost: {domain}:443\r\n\r\n");
            stream.write_all(req.as_bytes()).await.unwrap();
            assert!(headers(&mut stream).await.unwrap().contains(" 200 "));
            stream
        }

        async fn ping(stream: &mut BufReader<TcpStream>, expected: &str, msg: &str) {
            stream
                .write_all(format!("{msg}\n").as_bytes())
                .await
                .unwrap();
            let mut reply = String::new();
            stream.read_line(&mut reply).await.unwrap();
            assert_eq!(reply, format!("{expected} {msg}\n"));
        }

        let root = tempfile::tempdir().unwrap();
        let (engine, _) =
            Engine::isolated(Handle::current(), Paths::at(root.path().into())).unwrap();
        engine.update_settings(|s| {
            s.auto_start_core = false;
            s.bypass_cn = false;
            s.block_ads = false;
            s.auto_test_nodes = false;
        });
        let mut links = vec![];
        for label in ["Private", "Shared", "Extra"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            links.push(format!("http://{}#{label}", listener.local_addr().unwrap()));
            tokio::spawn(async move {
                while let Ok((socket, _)) = listener.accept().await {
                    tokio::spawn(serve(socket, label));
                }
            });
        }
        engine.add_local_nodes(&links.join("\n")).unwrap();
        exclusive(&engine);
        pooled(&engine);
        engine.add_service_preset("ai").unwrap();
        let cfg = engine.preview_config();
        let path = engine.paths().config_file();
        std::fs::write(&path, serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
        let mut child = tokio::process::Command::new(std::env::var_os("SING_BOX").unwrap())
            .current_dir(&engine.paths().run_dir)
            .args(["run", "-c", "config.json"])
            .kill_on_drop(true)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let port = engine.settings().mixed_port;
        for _ in 0..100 {
            if engine.api().version().await.is_ok() {
                break;
            }
            assert!(child.try_wait().unwrap().is_none());
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(engine.api().version().await.is_ok());
        tokio::time::timeout(Duration::from_secs(30), async {
            for (domain, expected) in [
                ("gemini.google.com", "Private"),
                ("api.demo.test", "Extra"),
                ("other.test", "Shared"),
            ] {
                ping(&mut tunnel(port, domain).await, expected, domain).await;
            }

            // Exercise the same Clash API call as the automatic picker.
            let api = engine.api();
            let domain = "api.anthropic.com";
            api.select("AI Services", "Shared").await.unwrap();
            let mut ongoing = tunnel(port, domain).await;
            ping(&mut ongoing, "Shared", "before").await;
            api.select("AI Services", "Extra").await.unwrap();
            ping(&mut tunnel(port, domain).await, "Extra", "new").await;
            ping(&mut ongoing, "Shared", "after").await;
        })
        .await
        .expect("loopback proxy exchange timed out");
        child.kill().await.unwrap();
    }
}
