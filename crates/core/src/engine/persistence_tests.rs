use super::*;
use std::fs;

const OLD: &str = "socks5://127.0.0.1:1#Old";
const NEW: &str = "socks5://127.0.0.1:2#New";

fn open(root: &Path) -> Arc<Engine> {
    Engine::with_paths(Handle::current(), Paths::at(root.to_owned()))
        .unwrap()
        .0
}

fn snapshot(engine: &Engine) -> Vec<(Subscription, Vec<Node>)> {
    engine
        .subscriptions()
        .into_iter()
        .map(|s| {
            let nodes = engine.nodes(&s.id);
            (s, nodes)
        })
        .collect()
}

#[tokio::test]
async fn index_failure_preserves_edits_order_and_deleted_groups_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let a = engine
        .add_subscription(Subscription::default(), Some(OLD.into()))
        .unwrap();
    let b = engine
        .add_subscription(Subscription::default(), Some(NEW.into()))
        .unwrap();
    engine.add_local_nodes(OLD).unwrap();
    let before = snapshot(&engine);
    let local = engine.nodes(LOCAL_NODES_ID);
    let index = engine.paths().subs_file();
    let saved = dir.path().join("saved-index");
    fs::rename(&index, &saved).unwrap();
    fs::create_dir(&index).unwrap();
    engine.move_subscription(&a, 1);
    engine.set_subscriptions_enabled(&[a.clone(), b.clone()], false);
    engine.remove_subscription(&a);
    engine.remove_subscriptions(&[a.clone(), b.clone()]);
    assert!(engine.remove_local_node(0).is_err());
    assert!(engine.add_local_nodes(NEW).is_err());
    assert!(
        engine
            .save_subscription(engine.subscription(&a).unwrap(), Some(NEW.into()))
            .is_err()
    );
    assert_eq!(snapshot(&engine), before);
    assert_eq!(engine.nodes(LOCAL_NODES_ID), local);
    fs::remove_dir(&index).unwrap();
    fs::rename(saved, &index).unwrap();
    drop(engine);
    let engine = open(dir.path());
    assert_eq!(snapshot(&engine), before);
    assert_eq!(engine.nodes(LOCAL_NODES_ID), local);
    engine.move_subscription(&a, 1);
    engine.set_subscriptions_enabled(&[b.clone()], false);
    engine.remove_subscription(&a);
    engine.remove_local_node(0).unwrap();
    let engine = open(dir.path());
    assert_eq!(engine.subscriptions().len(), 1);
    assert!(!engine.subscription(&b).unwrap().enabled);
    assert!(engine.local_group().is_none());
}

#[tokio::test]
async fn process_interruption_selects_one_complete_generation() {
    const CHILD: &str = "BOXPILOT_INDEX_CRASH_FIXTURE";
    if let Ok(root) = std::env::var(CHILD) {
        let engine = open(Path::new(&root));
        let after = std::env::var_os("BOXPILOT_INDEX_AFTER").is_some();
        *crate::lock(&engine.store.index_write_hook) = Some(Box::new(move |published| {
            if published == after {
                std::process::exit(86);
            }
        }));
        let mut sub = engine.subscriptions().remove(0);
        if std::env::var_os("BOXPILOT_INDEX_DELETE").is_some() {
            engine.remove_subscription(&sub.id);
        } else {
            sub.name = "new".into();
            engine.save_subscription(sub, Some(NEW.into())).unwrap();
        }
        panic!("did not reach interruption point");
    }
    for delete in [false, true] {
        for after in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let engine = open(dir.path());
            let id = engine
                .add_subscription(
                    Subscription {
                        name: "old".into(),
                        ..Default::default()
                    },
                    Some(OLD.into()),
                )
                .unwrap();
            drop(engine);
            let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
            cmd.args([
                "--exact",
                "engine::persistence_tests::process_interruption_selects_one_complete_generation",
            ])
            .env(CHILD, dir.path())
            .env_remove("BOXPILOT_INDEX_AFTER")
            .env_remove("BOXPILOT_INDEX_DELETE");
            if after {
                cmd.env("BOXPILOT_INDEX_AFTER", "1");
            }
            if delete {
                cmd.env("BOXPILOT_INDEX_DELETE", "1");
            }
            assert_eq!(cmd.output().unwrap().status.code(), Some(86));
            let engine = open(dir.path());
            if delete && after {
                assert!(engine.subscription(&id).is_none());
                assert!(engine.nodes(&id).is_empty());
                assert_eq!(fs::read_dir(&engine.paths().subs_dir).unwrap().count(), 0);
            } else {
                assert_eq!(
                    engine.subscription(&id).unwrap().name,
                    if after { "new" } else { "old" }
                );
                assert_eq!(
                    engine.store.load_raw(&id).as_deref(),
                    Some(if after { NEW } else { OLD })
                );
                assert_eq!(engine.nodes(&id)[0].name, if after { "New" } else { "Old" });
                assert_eq!(fs::read_dir(&engine.paths().subs_dir).unwrap().count(), 1);
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn getters_see_old_state_while_index_writer_is_paused() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let id = engine
        .add_subscription(Subscription::default(), Some(OLD.into()))
        .unwrap();
    let (entered, ready) = std::sync::mpsc::channel();
    let (release, resume) = std::sync::mpsc::channel();
    *crate::lock(&engine.store.index_write_hook) = Some(Box::new(move |published| {
        if !published {
            entered.send(()).unwrap();
            resume.recv_timeout(Duration::from_secs(10)).unwrap();
        }
    }));
    let writer = engine.clone();
    let sub = writer.subscription(&id).unwrap();
    let write = std::thread::spawn(move || writer.save_subscription(sub, Some(NEW.into())));
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    let reader = engine.clone();
    let (read, result) = std::sync::mpsc::channel();
    std::thread::spawn(move || read.send(reader.nodes(&id)).unwrap());
    let observed = result.recv_timeout(Duration::from_secs(2));
    release.send(()).unwrap();
    write.join().unwrap().unwrap();
    assert_eq!(observed.unwrap()[0].name, "Old");
}

#[tokio::test]
async fn corrupt_index_is_preserved_and_blocks_new_writes_across_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path().into());
    let engine = open(dir.path());
    let id = engine
        .add_subscription(Subscription::default(), Some(OLD.into()))
        .unwrap();
    let index = fs::read(paths.subs_file()).unwrap();
    drop(engine);
    let first_backup = paths.root.join("subscriptions.broken.json");
    fs::write(&first_backup, b"previous incident").unwrap();
    fs::write(paths.subs_file(), b"broken index").unwrap();
    for _ in 0..2 {
        let engine = open(dir.path());
        assert!(engine.subscriptions_read_only());
        assert!(
            engine
                .add_subscription(Subscription::default(), Some(NEW.into()))
                .is_err()
        );
        engine.remove_subscription(&id);
        assert!(!engine.recovery_messages().is_empty());
        assert_eq!(fs::read(paths.subs_file()).unwrap(), b"broken index");
        assert_eq!(fs::read(&first_backup).unwrap(), b"previous incident");
        assert_eq!(
            fs::read(paths.root.join("subscriptions.broken.1.json")).unwrap(),
            b"broken index"
        );
    }
    fs::write(paths.subs_file(), index).unwrap();
    let engine = open(dir.path());
    assert_eq!(engine.nodes(&id)[0].name, "Old");
    assert!(!engine.subscriptions_read_only());
}

#[tokio::test]
async fn damaged_cache_is_isolated_even_when_its_backup_cannot_be_written() {
    for backup_blocked in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let engine = open(dir.path());
        let bad = engine
            .add_subscription(Subscription::default(), Some(OLD.into()))
            .unwrap();
        let good = engine
            .add_subscription(Subscription::default(), Some(OLD.into()))
            .unwrap();
        let cache = engine
            .store
            .generation_path(engine.subscription(&bad).unwrap().cache_generation.unwrap());
        let backup = cache.with_extension("broken.json");
        drop(engine);
        fs::write(&cache, b"invalid").unwrap();
        if backup_blocked {
            fs::create_dir(&backup).unwrap();
        }
        let engine = open(dir.path());
        assert!(!engine.subscriptions_read_only());
        assert!(engine.nodes(&bad).is_empty());
        assert!(
            engine
                .save_subscription(engine.subscription(&bad).unwrap(), Some(NEW.into()))
                .is_err()
        );
        engine.remove_subscription(&bad);
        assert!(engine.subscription(&bad).is_some());
        engine
            .save_subscription(engine.subscription(&good).unwrap(), Some(NEW.into()))
            .unwrap();
        assert_eq!(fs::read(&cache).unwrap(), b"invalid");
        if !backup_blocked {
            assert_eq!(fs::read(&backup).unwrap(), b"invalid");
        }
        assert_eq!(open(dir.path()).nodes(&good)[0].name, "New");
    }
}

#[tokio::test]
async fn poisoned_engine_protects_disk_and_poisoned_probe_drop_is_safe() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let id = engine
        .add_subscription(Subscription::default(), Some(OLD.into()))
        .unwrap();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        engine.with(|s| {
            s.nodes.clear();
            panic!("interrupt mutation");
        });
    }));
    let _ = engine.nodes(&id);
    assert!(engine.subscriptions_read_only());
    assert!(
        engine
            .add_subscription(Subscription::default(), None)
            .is_err()
    );
    engine.remove_subscription(&id);
    assert_eq!(open(dir.path()).nodes(&id)[0].name, "Old");
    let pool = ProbePool::new(1);
    let lease = pool.acquire().await.unwrap();
    let _ = std::panic::catch_unwind(|| {
        let _guard = pool.free.lock().unwrap();
        panic!("interrupted probe update");
    });
    drop(lease);
    assert!(pool.acquire().await.is_none());
}

#[tokio::test]
async fn legacy_local_subscription_migrates_on_its_first_content_edit() {
    for combined in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().into());
        paths.ensure().unwrap();
        fs::write(
            paths.subs_file(),
            br#"[{"id":"legacy","name":"old","node_count":1}]"#,
        )
        .unwrap();
        let nodes = parse_subscription(OLD).unwrap().nodes;
        if combined {
            fs::write(
                paths.subs_dir.join("legacy.cache"),
                serde_json::to_vec(&serde_json::json!({"raw": OLD, "nodes": nodes})).unwrap(),
            )
            .unwrap();
        } else {
            fs::write(
                paths.subs_dir.join("legacy.json"),
                serde_json::to_vec(&nodes).unwrap(),
            )
            .unwrap();
            fs::write(paths.subs_dir.join("legacy.raw"), OLD).unwrap();
        }
        let engine = open(dir.path());
        assert_eq!(engine.nodes("legacy")[0].name, "Old");
        assert_eq!(
            engine.subscription_body("legacy").unwrap().as_deref(),
            Some(OLD)
        );
        engine
            .save_subscription(engine.subscription("legacy").unwrap(), Some(NEW.into()))
            .unwrap();
        drop(engine);
        let engine = open(dir.path());
        assert_eq!(engine.nodes("legacy")[0].name, "New");
        assert_eq!(
            engine.subscription_body("legacy").unwrap().as_deref(),
            Some(NEW)
        );
    }
}

#[tokio::test]
async fn interrupted_writer_cannot_overwrite_a_committed_but_unpublished_index() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let id = engine
        .add_subscription(Subscription::default(), Some(OLD.into()))
        .unwrap();
    *crate::lock(&engine.store.index_write_hook) = Some(Box::new(|published| {
        if published {
            panic!("interrupted before publishing in-memory state");
        }
    }));
    let sub = engine.subscription(&id).unwrap();
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            engine.save_subscription(sub, Some(NEW.into())).unwrap();
        }))
        .is_err()
    );
    engine.remove_subscription(&id);
    assert!(engine.subscriptions_read_only());
    assert_eq!(open(dir.path()).nodes(&id)[0].name, "New");
}

#[tokio::test]
async fn corrupt_settings_and_rule_documents_start_in_recovery_without_overwriting_sources() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path().into());
    paths.ensure().unwrap();
    let docs = [
        paths.settings_file(),
        paths.rules_file(),
        paths.custom_rule_groups_file(),
    ];
    for doc in &docs {
        fs::write(doc, b"broken").unwrap();
    }
    let (engine, mut events) = Engine::with_paths(Handle::current(), paths).unwrap();
    assert_eq!(engine.recovery_messages().len(), 3);
    assert!(matches!(
        events.try_recv(),
        Ok(Event::Notice(NoticeKind::Error, _))
    ));
    let old_settings = engine.settings();
    engine.update_settings(|s| s.mixed_port = 20000);
    assert_eq!(old_settings, engine.settings());
    assert!(engine.store.save_rule_providers(&[]).is_err());
    assert!(engine.store.save_custom_rule_groups(&[]).is_err());
    for doc in &docs {
        assert_eq!(fs::read(doc).unwrap(), b"broken");
        assert_eq!(
            fs::read(doc.with_extension("broken.json")).unwrap(),
            b"broken"
        );
    }
    assert!(
        engine
            .add_subscription(Subscription::default(), Some(OLD.into()))
            .is_ok()
    );
}

#[tokio::test]
async fn invalid_rule_bytes_should_survive_startup() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path().into());
    fs::write(
        paths.settings_file(),
        br#"{"custom_rules":"DOMAIN,old.example,direct"}"#,
    )
    .unwrap();
    let newer = b"# \xff\xfe\nDOMAIN,new.example,proxy";
    fs::write(paths.custom_rules_file(), newer).unwrap();
    let engine = open(dir.path());
    assert!(engine.set_custom_rules("replacement".into()).is_err());
    let actual = fs::read(paths.custom_rules_file()).unwrap();
    assert_eq!(
        actual, newer,
        "Startup replaced a pre-existing rule file with the settings cache"
    );
    assert!(
        !engine.recovery_messages().is_empty(),
        "Unreadable rules should be reported"
    );
}

#[tokio::test]
async fn protected_groups_must_not_report_a_save() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path().into());
    fs::write(paths.custom_rule_groups_file(), b"broken").unwrap();
    let engine = open(dir.path());
    let result = engine.create_custom_rule_group("work".into(), "direct".into(), false);
    let count = engine.custom_rule_groups().len();
    let reloaded = open(dir.path()).custom_rule_groups().len();
    assert!(
        result.is_err() && count == 0 && reloaded == 0,
        "create ok: {}, visible: {count}, after restart: {reloaded}",
        result.is_ok()
    );
}

#[tokio::test]
async fn successful_custom_rule_edit_should_be_visible_immediately() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path().into());
    fs::write(paths.settings_file(), b"broken").unwrap();
    let engine = open(dir.path());
    let text = "DOMAIN,edited.example,direct";
    let result = engine.set_custom_rules(text.into());
    let in_memory = engine.settings().custom_rules;
    assert!(
        result.is_ok() && in_memory == text,
        "set returned success but memory contained {in_memory:?}, disk contained {:?}",
        fs::read_to_string(paths.custom_rules_file())
    );
}

#[tokio::test]
async fn group_rename_preserves_external_edits_and_committed_groups() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let id = engine
        .create_custom_rule_group("Old".into(), "direct".into(), false)
        .unwrap();
    engine
        .set_custom_rules("#!group Old\nDOMAIN,a.example,direct".into())
        .unwrap();
    let paths = engine.paths();
    let before = fs::read(paths.custom_rule_groups_file()).unwrap();
    fs::write(paths.custom_rules_file(), "external edit").unwrap();
    assert!(engine.rename_custom_rule_group(&id, "New".into()).is_err());
    assert_eq!(engine.custom_rule_groups()[0].name, "Old");
    assert_eq!(fs::read(paths.custom_rule_groups_file()).unwrap(), before);
    assert_eq!(
        fs::read_to_string(paths.custom_rules_file()).unwrap(),
        "external edit"
    );
}

#[tokio::test]
async fn legacy_rules_migrate_only_once_and_only_if_absent() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path().into());
    fs::write(
        paths.settings_file(),
        br#"{"custom_rules":"DOMAIN,old.test,direct"}"#,
    )
    .unwrap();
    let engine = open(dir.path());
    assert_eq!(
        fs::read_to_string(paths.custom_rules_file()).unwrap(),
        "DOMAIN,old.test,direct"
    );
    engine.set_custom_rules(String::new()).unwrap();
    engine.update_settings(|s| s.mixed_port = 23001);
    let doc: Value = serde_json::from_slice(&fs::read(paths.settings_file()).unwrap()).unwrap();
    assert!(doc.get("custom_rules").is_none());
    assert!(open(dir.path()).settings().custom_rules.is_empty());
}

#[tokio::test]
async fn rule_editor_does_not_overwrite_new_or_unreadable_external_edits() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let path = engine.paths().custom_rules_file();
    engine
        .set_custom_rules("DOMAIN,old.test,direct".into())
        .unwrap();
    for bytes in [b"DOMAIN,editor.test,proxy".as_slice(), b"\xff"] {
        fs::write(&path, bytes).unwrap();
        assert!(engine.add_custom_rule("DOMAIN,other.test,direct").is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(engine.settings().custom_rules, "DOMAIN,old.test,direct");
    }
}

#[tokio::test]
async fn competing_rule_additions_preserve_both_lines() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let barrier = Arc::new(std::sync::Barrier::new(2));
    let writers = ["DOMAIN,a.test,direct", "DOMAIN,b.test,proxy"].map(|line| {
        let engine = engine.clone();
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            barrier.wait();
            engine.add_custom_rule(line).unwrap()
        })
    });
    for writer in writers {
        assert!(writer.join().unwrap());
    }
    assert_eq!(engine.custom_rules_parsed().len(), 2);
    assert_eq!(
        open(dir.path()).settings().custom_rules,
        engine.settings().custom_rules
    );
}
