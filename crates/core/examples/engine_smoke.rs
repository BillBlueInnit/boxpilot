//! Live smoke test of the engine against a real core, isolated from the user's setup.
//! `cargo run -p boxpilot-core --example engine_smoke -- <sing-box.exe> <data-dir> [bypass_cn]`
use std::time::Duration;

use boxpilot_core::model::{ProxyMode, Subscription};
use boxpilot_core::store::Paths;
use boxpilot_core::{CoreStatus, Engine};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// An HTTP origin shared by the direct latency probe and the mixed-port request.
async fn start_origin() -> String {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut lines = BufReader::new(&mut socket).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if line.is_empty() {
                        // The Clash API reports delay in whole milliseconds.
                        tokio::time::sleep(Duration::from_millis(20)).await;
                        let _ = socket
                            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                            .await;
                        break;
                    }
                }
            });
        }
    });
    format!("http://{addr}/probe")
}

fn main() {
    let mut args = std::env::args().skip(1);
    let core = args.next().expect("core path");
    let dir = args.next().expect("data dir");
    let bypass_cn = args.next().is_some();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let origin = rt.block_on(start_origin());
    let _ = std::fs::remove_dir_all(&dir);
    let (engine, mut events) =
        Engine::with_paths(rt.handle().clone(), Paths::at(dir.into())).unwrap();
    rt.spawn(async move { while events.recv().await.is_some() {} });
    engine.update_settings(|s| {
        s.core_path = core.clone();
        s.mixed_port = 17890;
        s.clash_api_port = 19090;
        s.system_proxy = false;
        s.auto_start_core = false;
        s.bypass_cn = bypass_cn;
        s.urltest_url = origin.clone();
    });
    let content = "socks5://127.0.0.1:1#Dead A\ntrojan://pw@127.0.0.1:2#Dead B";
    engine
        .add_subscription(
            Subscription {
                name: "Local test".into(),
                ..Default::default()
            },
            Some(content.into()),
        )
        .unwrap();
    rt.block_on(async {
        engine.refresh_core_version().await;
        println!("core version: {:?}", engine.core_version());
        let t = std::time::Instant::now();
        let r = engine.start_async().await;
        println!(
            "start: {:?} in {:?} -> {:?}",
            r.as_ref().err(),
            t.elapsed(),
            engine.status()
        );
        if !engine.status().is_running() {
            for l in engine.logs().iter().rev().take(10) {
                println!("  log: {:?} {}", l.level, l.message);
            }
            panic!("core did not start");
        }
        let api = engine.api();
        let groups = engine.groups();
        for g in &groups {
            println!(
                "group {} ({}) now={} members={:?}",
                g.name,
                g.kind,
                g.now,
                g.members.iter().map(|m| &m.name).collect::<Vec<_>>()
            );
        }
        engine.select_proxy("Proxy", "Dead B");
        tokio::time::sleep(Duration::from_millis(500)).await;
        let now = engine
            .groups()
            .iter()
            .find(|g| g.name == "Proxy")
            .map(|g| g.now.clone());
        println!("after select: {now:?}");
        assert_eq!(now.as_deref(), Some("Dead B"), "selector switch");
        engine.test_delays(vec!["Dead A".into(), "direct".into()]);
        tokio::time::sleep(Duration::from_secs(6)).await;
        println!(
            "delay Dead A: {:?}, direct: {:?}",
            engine.delay("Dead A"),
            engine.delay("direct")
        );
        assert_eq!(engine.delay("Dead A"), Some(None), "dead node times out");
        assert!(
            matches!(engine.delay("direct"), Some(Some(_))),
            "direct latency measured"
        );
        engine.set_mode(ProxyMode::Global);
        tokio::time::sleep(Duration::from_millis(500)).await;
        let cfg: serde_json::Value = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get("http://127.0.0.1:19090/configs")
            .bearer_auth(engine.settings().clash_api_secret)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        println!("mode via API: {}", cfg["mode"]);
        assert_eq!(cfg["mode"], "Global", "mode switch");
        // A request through the mixed port in Direct mode reaches the origin.
        engine.set_mode(ProxyMode::Direct);
        tokio::time::sleep(Duration::from_millis(300)).await;
        let client = reqwest::Client::builder()
            .proxy(reqwest::Proxy::all("http://127.0.0.1:17890").unwrap())
            .build()
            .unwrap();
        let r = client
            .get(&origin)
            .timeout(Duration::from_secs(10))
            .send()
            .await;
        let status = r.map(|r| r.status().as_u16());
        println!("direct via mixed port: {status:?}");
        assert_eq!(status.ok(), Some(204), "traffic through the mixed port");
        println!(
            "connections: {:?}",
            api.connections()
                .await
                .map(|c| c.connections.map(|v| v.len()))
        );
        // Settings change that affects the config triggers a reload.
        engine.update_settings(|s| s.log_level = "debug".into());
        let config_path = engine.paths().config_file();
        tokio::time::timeout(Duration::from_secs(120), async {
            loop {
                match engine.status() {
                    CoreStatus::Failed(reason) => panic!("reload failed: {reason}"),
                    CoreStatus::Running => {
                        let bytes = std::fs::read(&config_path).unwrap();
                        let config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                        if config["log"]["level"] == "debug" {
                            break;
                        }
                    }
                    _ => {}
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("core did not finish reloading the new configuration");
        api.version().await.expect("reloaded core responds");
        let mut slot_status = engine.status();
        engine.stop();
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            slot_status = engine.status();
            if slot_status == CoreStatus::Stopped {
                break;
            }
        }
        let alive = api.version().await.is_ok();
        println!("after stop: {slot_status:?}; api alive: {alive}");
        assert!(slot_status == CoreStatus::Stopped && !alive, "core stopped");
        // The origin is still up. A client bypassing the proxy for loopback would succeed.
        assert!(
            client
                .get(&origin)
                .timeout(Duration::from_secs(2))
                .send()
                .await
                .is_err()
        );
        println!("engine smoke test passed");
    });
}
