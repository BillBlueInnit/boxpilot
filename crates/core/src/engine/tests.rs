use super::*;

fn group(name: &str, now: &str) -> ProxyGroup {
    ProxyGroup {
        name: name.into(),
        kind: "Selector".into(),
        now: now.into(),
        members: Vec::new(),
    }
}

#[tokio::test]
async fn exclusions_are_durable_and_scoped_to_the_automatic_group() {
    let dir = tempfile::tempdir().unwrap();
    let open = || {
        Engine::with_paths(Handle::current(), Paths::at(dir.path().to_owned()))
            .unwrap()
            .0
    };
    let members = vec![
        "US-local".to_string(),
        "US-other".to_string(),
        "JP".to_string(),
    ];
    let install = |engine: &Engine, tag: &str| {
        engine.with(|st| {
            st.meta.rule_groups.insert(tag.into(), "stable-id".into());
            st.providers = vec![RuleProvider {
                id: "stable-id".into(),
                region: "US".into(),
                pick: Some(AutoStrategy::Bandwidth),
                ..Default::default()
            }];
            let mut g = group(tag, &members[0]);
            for name in &members {
                g.members.push(ProxyMember {
                    name: name.clone(),
                    protocol: "ss".into(),
                    is_group: false,
                });
                st.countries.insert(
                    name.clone(),
                    geo::Country {
                        code: name[..2].into(),
                        origin: geo::Origin::Name,
                    },
                );
            }
            for (name, is_group) in [("direct", false), ("Proxy", true)] {
                g.members.push(ProxyMember {
                    name: name.into(),
                    protocol: String::new(),
                    is_group,
                });
            }
            st.groups = vec![g];
        })
    };
    let engine = open();
    install(&engine, "AI");
    let old = engine.with(|st| st.picker("AI").unwrap());
    assert!(!engine.set_auto_excluded("AI", "Proxy", true));
    assert!(!engine.set_auto_excluded("AI", "direct", true));
    assert!(engine.set_auto_excluded("AI", &members[0], true));
    assert!(!engine.picker_current(&old));
    drop(engine);

    let engine = open();
    install(&engine, "Renamed");
    let pick = || engine.with(|st| st.picker("Renamed").unwrap());
    assert_eq!(engine.auto_candidates(&members, &pick()), ["US-other"]);
    assert_eq!(
        engine.country_counts_for("Renamed"),
        [("JP".to_owned(), 1), ("US".to_owned(), 1)]
    );
    engine.with(|st| {
        st.meta
            .restricted_members
            .insert("Renamed".into(), vec!["US-other".into()]);
    });
    assert_eq!(engine.country_counts_for("Renamed"), [("US".to_owned(), 1)]);
    engine.with(|st| {
        st.meta.restricted_members.remove("Renamed");
    });
    let global = engine.with(|st| st.picker(crate::config::TAG_AUTO).unwrap());
    assert_eq!(engine.auto_candidates(&members, &global), members);
    assert!(engine.set_auto_excluded("Renamed", &members[1], true));
    // The region is now empty. Fallback must still respect both exclusions.
    assert_eq!(engine.auto_candidates(&members, &pick()), ["JP"]);
    assert!(!engine.set_auto_excluded("Renamed", "JP", true));
    assert!(engine.auto_candidates(&members[..2], &pick()).is_empty());
    engine.with(|st| st.providers[0].pick = None);
    assert!(engine.auto_exclusions("Renamed").is_none());
    engine.with(|st| st.providers[0].pick = Some(AutoStrategy::Ordered));
    assert!(engine.set_auto_excluded("Renamed", &members[0], false));
    assert_eq!(engine.auto_candidates(&members, &pick()), ["US-local"]);
    assert!(engine.set_auto_excluded("Renamed", &members[1], false));
    assert!(engine.store.load_settings().auto_excluded.is_empty());
}

#[tokio::test]
async fn bandwidth_picker_leaves_excluded_node_before_any_probes() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let dir = tempfile::tempdir().unwrap();
    let (engine, _rx) =
        Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    engine.with(|s| {
        s.status = CoreStatus::Running;
        s.settings.clash_api_port = listener.local_addr().unwrap().port();
        s.settings
            .auto_excluded
            .insert("rule:test".into(), BTreeSet::from(["local".into()]));
        s.meta.rule_groups.insert("AI".into(), "test".into());
        s.providers = vec![RuleProvider {
            id: "test".into(),
            pick: Some(AutoStrategy::Bandwidth),
            ..Default::default()
        }];
    });
    let task = tokio::spawn(engine.auto_loop());
    tokio::time::timeout(Duration::from_secs(5), async {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = [0; 1024];
        let len = stream.read(&mut request).await.unwrap();
        assert!(request[..len].starts_with(b"GET /proxies "));
        let body = r#"{"proxies":{"Auto":{"type":"Selector","name":"Auto","all":["local","other"]},"AI":{"type":"Selector","name":"AI","now":"local"}}}"#;
        stream.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut n = 0;
        while !request[..n].ends_with(b"}") {
            let read = stream.read(&mut request[n..]).await.unwrap();
            assert!(read > 0);
            n += read;
        }
        let (headers, json) = std::str::from_utf8(&request[..n]).unwrap().split_once("\r\n\r\n").unwrap();
        assert!(headers.starts_with("PUT /proxies/AI "));
        assert_eq!(serde_json::from_str::<Value>(json).unwrap()["name"], "other");
        task.abort();
    }).await.unwrap();
}

#[test]
fn proxy_only_subscriptions_never_fall_back_to_direct() {
    let proxy = Route::Proxy("http://localhost:7890".into());
    assert!(subscription_routes(UpdateVia::Proxy, false, proxy.clone()).is_err());
    assert_eq!(
        subscription_routes(UpdateVia::Proxy, true, proxy.clone()).unwrap(),
        [proxy.clone()]
    );
    assert_eq!(
        subscription_routes(UpdateVia::Auto, true, proxy.clone()).unwrap(),
        [proxy.clone(), Route::Direct]
    );
    assert_eq!(
        subscription_routes(UpdateVia::Auto, false, proxy).unwrap(),
        [Route::Direct]
    );
}

#[test]
fn subscription_diagnostics_hide_credentials_and_back_off_after_failure() {
    let mut sub = Subscription {
        url: "https://alice:secret@example.com/sub/token?k=secret".into(),
        ..Default::default()
    };
    assert_eq!(sub.source_host(), "example.com");
    assert_eq!(
        crate::model::redact_urls("failed: GET https://user:pw@example.com/token?k=abc timed out"),
        "failed: GET [URL] timed out"
    );
    sub.name = sub.url.clone();
    assert_eq!(sub.display_name(), "example.com");
    sub.url = "not-a-url-secret".into();
    assert_eq!(sub.source_host(), "subscription");
    let skipped = parse_subscription("vless://sensitive-token@invalid")
        .unwrap()
        .skipped;
    assert!(!skipped.is_empty());
    assert!(!skipped.join(" ").contains("sensitive-token"));
    let sub = Subscription {
        url: "https://example.com".into(),
        last_update: Some(100),
        last_attempt: Some(100_000),
        last_error: Some("proxy unavailable".into()),
        ..Default::default()
    };
    assert!(sub.next_due().unwrap() > 100_000);
}

#[tokio::test]
async fn stale_refresh_cannot_recreate_deleted_or_edited_nodes() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    for delete in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) =
            Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let sub = Subscription {
            id: "active".into(),
            url: format!("http://{}", listener.local_addr().unwrap()),
            update_via: UpdateVia::Direct,
            ..Default::default()
        };
        engine.with(|s| s.subs.push(sub.clone()));
        let worker = engine.clone();
        let refresh = tokio::spawn(async move { worker.update_one("active", true).await });
        let (mut conn, _) = tokio::time::timeout(Duration::from_secs(10), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let mut request = [0; 512];
        conn.read(&mut request).await.unwrap();
        if delete {
            engine.remove_subscription("active");
        } else {
            engine
                .save_subscription(
                    Subscription {
                        url: "https://example.com/new".into(),
                        update_via: UpdateVia::Proxy,
                        ..sub
                    },
                    None,
                )
                .unwrap();
        }
        let body = "socks5://127.0.0.1:1#stale";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        conn.write_all(response.as_bytes()).await.unwrap();
        assert!(
            !tokio::time::timeout(Duration::from_secs(10), refresh)
                .await
                .unwrap()
                .unwrap()
        );
        assert!(engine.nodes("active").is_empty());
        assert!(engine.store.load_raw("active").is_none());
        if !delete {
            assert!(
                engine
                    .subscription("active")
                    .unwrap()
                    .last_error
                    .unwrap()
                    .contains("proxy")
            );
        }
    }
}

#[tokio::test]
async fn failed_subscription_commit_keeps_active_nodes_and_last_update() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let dir = tempfile::tempdir().unwrap();
    let (engine, _rx) =
        Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let old = "socks5://127.0.0.1:1#previous";
    let id = engine
        .add_subscription(Subscription::default(), Some(old.into()))
        .unwrap();
    engine.with(|s| {
        let sub = &mut s.subs[0];
        sub.url = format!("http://{}", listener.local_addr().unwrap());
        sub.last_update = Some(123);
    });
    let subs = &engine.paths().subs_dir;
    let backup = dir.path().join("saved-subs");
    std::fs::rename(subs, &backup).unwrap();
    std::fs::write(subs, b"directory unavailable").unwrap();
    let response = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = [0; 512];
        stream.read(&mut request).await.unwrap();
        let body = "socks5://127.0.0.1:2#new";
        stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
    });
    assert!(!engine.update_one(&id, false).await);
    response.await.unwrap();
    let sub = engine.subscription(&id).unwrap();
    assert!(sub.last_error.is_some());
    assert_eq!(sub.last_update, Some(123));
    assert_eq!(engine.nodes(&id)[0].name, "previous");
    std::fs::remove_file(subs).unwrap();
    std::fs::rename(backup, subs).unwrap();
    assert_eq!(engine.store.load_raw(&id).as_deref(), Some(old));
}

#[tokio::test]
async fn unwritable_indexes_prevent_subscription_and_rule_commits() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) =
        Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
    let old = "socks5://127.0.0.1:1#previous";
    let id = engine
        .add_subscription(Subscription::default(), Some(old.into()))
        .unwrap();
    let mut sub = engine.subscription(&id).unwrap();
    let index = engine.paths().subs_file();
    std::fs::rename(&index, index.with_extension("backup")).unwrap();
    std::fs::create_dir(&index).unwrap();
    let raw = "socks5://127.0.0.1:2#new";
    let fetched = fetch::Fetched {
        body: raw.into(),
        ..Default::default()
    };
    let nodes = engine.process_content(&sub, raw).unwrap();
    assert!(!engine.finish_subscription_update(&sub, Ok((fetched, nodes)), false));
    sub.name = "edited".into();
    assert!(engine.save_subscription(sub, None).is_err());
    std::fs::remove_dir(&index).unwrap();
    std::fs::rename(index.with_extension("backup"), &index).unwrap();
    assert_eq!(engine.store.load_raw(&id).as_deref(), Some(old));
    assert_eq!(engine.nodes(&id)[0].name, "previous");

    let source = dir.path().join("updates.list");
    std::fs::write(&source, "DOMAIN-SUFFIX,example.org").unwrap();
    let p = RuleProvider {
        id: "p".into(),
        source: source.to_str().unwrap().into(),
        ..Default::default()
    };
    engine.with(|s| s.providers.push(p.clone()));
    std::fs::create_dir(engine.paths().rules_file()).unwrap();
    assert_eq!(engine.update_providers(vec![p.id.clone()], false).await, 0);
    assert!(engine.rule_providers()[0].stored.is_none());
    assert!(engine.try_save_rule_provider(p).is_err());
    while let Ok(event) = rx.try_recv() {
        assert!(!matches!(event, Event::Notice(NoticeKind::Success, _)));
    }
}

#[tokio::test]
async fn failed_rule_conversion_write_keeps_previous_rule_file() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, _rx) =
        Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
    let source = dir.path().join("rule.srs");
    std::fs::write(&source, b"SRS body").unwrap();
    let p = RuleProvider {
        id: "provider".into(),
        source: source.to_str().unwrap().into(),
        stored: Some(rules::RuleFormat::SingBoxSource),
        ..Default::default()
    };
    let rules_dir = engine.rules_dir();
    std::fs::create_dir_all(&rules_dir).unwrap();
    let old = crate::config::provider_file(&rules_dir, &p).unwrap();
    std::fs::write(&old, "previous").unwrap();
    std::fs::create_dir(old.with_extension("srs")).unwrap();
    engine.with(|s| s.providers.push(p));
    assert_eq!(
        engine
            .update_providers(vec!["provider".into()], false)
            .await,
        0
    );
    assert_eq!(std::fs::read(old).unwrap(), b"previous");
    assert!(engine.rule_providers()[0].last_error.is_some());
}

#[test]
fn current_node_follows_groups() {
    let groups = [group("Proxy", "Auto"), group("Auto", "HK 01")];
    assert_eq!(current_node(&groups).as_deref(), Some("HK 01"));
    assert_eq!(
        current_node(&[group("Proxy", "JP 02")]).as_deref(),
        Some("JP 02")
    );
}

#[test]
fn current_node_skips_builtins_and_unresolved_groups() {
    assert_eq!(current_node(&[group("Proxy", "direct")]), None);
    assert_eq!(
        current_node(&[group("Proxy", "Auto"), group("Auto", "")]),
        None
    );
    assert_eq!(current_node(&[]), None);
    // A loop stops instead of spinning, and is not a node.
    assert_eq!(
        current_node(&[group("Proxy", "A"), group("A", "Proxy")]),
        None
    );
}

#[test]
fn rule_profiles_preserve_custom_and_manual_rules() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let dir = std::env::temp_dir().join(format!("bp-eng-rules-{}", new_id()));
    let (engine, _rx) = Engine::with_paths(rt.handle().clone(), Paths::at(dir.clone())).unwrap();

    // Add a structured custom rule and a manual (non-preset) rule-set.
    assert!(
        engine
            .add_structured_custom_rule(
                rules::CustomRuleKind::DomainSuffix,
                "https://sub.corp.test/login",
                "direct"
            )
            .unwrap()
    );
    engine.save_rule_provider(RuleProvider {
        name: "Manual Corp".into(),
        source: "https://example.com/corp.list".into(),
        target: "direct".into(),
        ..Default::default()
    });

    // Apply Daily profile -> preset providers appear, custom rule & manual provider stay intact.
    engine.apply_rule_profile(rules::RuleProfile::Daily);
    assert_eq!(
        engine.active_rule_profile(),
        Some(rules::RuleProfile::Daily)
    );
    assert!(engine.has_service_preset("ai"));
    assert!(
        engine
            .rule_providers()
            .iter()
            .any(|p| p.name == "Manual Corp")
    );
    let custom = engine.custom_rules_parsed();
    assert_eq!(custom.len(), 1);
    assert_eq!(custom[0].value, "corp.test");
    assert!(custom[0].enabled);

    // Switch to DirectFirst -> old presets swapped, final_direct toggled, custom & manual preserved.
    engine.apply_rule_profile(rules::RuleProfile::DirectFirst);
    assert_eq!(
        engine.active_rule_profile(),
        Some(rules::RuleProfile::DirectFirst)
    );
    assert!(engine.settings().final_direct);
    assert!(!engine.settings().bypass_cn);
    assert!(engine.has_service_preset("overseas"));
    assert!(
        engine
            .rule_providers()
            .iter()
            .any(|p| p.name == "Manual Corp")
    );
    assert_eq!(engine.custom_rules_parsed().len(), 1);

    // Toggle custom rule disabled & back, then remove.
    let line = engine.custom_rules_parsed()[0].line_index;
    engine.set_custom_rule_enabled(line, false).unwrap();
    assert!(!engine.custom_rules_parsed()[0].enabled);
    let disk = std::fs::read_to_string(engine.custom_rules_file().unwrap()).unwrap();
    assert!(disk.contains("#!disabled DOMAIN-SUFFIX,corp.test,direct"));
    engine.remove_custom_rule(line).unwrap();
    assert!(engine.custom_rules_parsed().is_empty());

    // Cancel speed test clears any pending testing flags cleanly.
    engine.with(|s| {
        s.speed_testing.insert("Node-1".into());
    });
    assert!(engine.any_speed_testing());
    engine.cancel_speed_test();
    assert!(!engine.any_speed_testing());

    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn custom_rule_groups_crud_move_and_pick() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let dir = std::env::temp_dir().join(format!("bp-eng-cg-{}", new_id()));
    let (engine, _rx) = Engine::with_paths(rt.handle().clone(), Paths::at(dir.clone())).unwrap();

    let gid = engine
        .create_custom_rule_group("My AI".into(), "proxy".into(), true)
        .unwrap();
    assert_eq!(engine.custom_rule_groups().len(), 1);
    assert!(
        engine
            .create_custom_rule_group("my ai".into(), "proxy".into(), true)
            .is_err()
    );

    // Add rule ungrouped and another directly into My AI.
    engine
        .add_structured_custom_rule_in_group(
            rules::CustomRuleKind::DomainSuffix,
            "top.test",
            "direct",
            None,
        )
        .unwrap();
    engine
        .add_structured_custom_rule_in_group(
            rules::CustomRuleKind::DomainSuffix,
            "claude.ai",
            "proxy",
            Some(&gid),
        )
        .unwrap();

    let parsed = engine.custom_rules_parsed();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].group, None);
    assert_eq!(parsed[1].group.as_deref(), Some("My AI"));

    // Drag/move top.test into My AI -> inherits group target.
    engine
        .move_custom_rule_to_group(parsed[0].line_index, Some(&gid))
        .unwrap();
    let parsed = engine.custom_rules_parsed();
    assert!(parsed.iter().all(|r| r.group.as_deref() == Some("My AI")));

    // Rename My AI -> Work AI, set pick strategy + region.
    engine
        .rename_custom_rule_group(&gid, "Work AI".into())
        .unwrap();
    engine.set_custom_rule_group_pick(&gid, Some(AutoStrategy::Quickest), "JP");
    assert_eq!(engine.custom_rule_groups()[0].name, "Work AI");
    assert_eq!(engine.custom_rule_groups()[0].region, "JP");
    assert!(
        engine
            .custom_rules_parsed()
            .iter()
            .all(|r| r.group.as_deref() == Some("Work AI"))
    );

    // Match tester hits CustomGroup layer.
    let m = engine.test_rule_match("claude.ai").unwrap();
    assert_eq!(
        m.layer,
        rules::RuleMatchLayer::CustomGroup {
            id: gid.clone(),
            name: "Work AI".into()
        }
    );
    assert_eq!(m.target, "Work AI");

    // Deleting the group rescues all rules back to Ungrouped cleanly.
    engine.remove_custom_rule_group(&gid);
    assert!(engine.custom_rule_groups().is_empty());
    let after = engine.custom_rules_parsed();
    assert_eq!(after.len(), 2);
    assert!(
        after
            .iter()
            .all(|r| r.group.is_none() && r.target == "proxy")
    );

    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failure_kind_survives_context_and_ignores_matching_log_text() {
    let cause = anyhow::Error::new(CoreFailure::TunPermission).context("launch");
    assert_eq!(CoreFailure::from_error(&cause), CoreFailure::TunPermission);
    let text = CoreFailure::Missing.to_string();
    assert_eq!(
        CoreFailure::from_error(&anyhow!(text.clone())),
        CoreFailure::Other(text)
    );
}
