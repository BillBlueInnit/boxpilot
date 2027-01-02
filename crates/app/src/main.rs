#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
#[cfg(windows)]
mod frosted;
mod gpu;
mod i18n;
mod icon_art;
mod logger;
mod platform;
mod preferences;
mod state;
mod tray;
mod ui;
mod update;

use std::time::Duration;

use boxpilot_core::Engine;
use gpui_kit::{App, AppContext as _, AsyncApp};

use crate::state::AppState;
use crate::tray::{TrayAction, TrayHandle};

fn main() {
    let autostart = std::env::args().any(|a| a == "--autostart");
    // CI: start the full UI, check the window came up, then exit.
    let smoke_test = std::env::args().any(|a| a == "--smoke-test");
    // The renderer picks its GPU at start-up; apply the preference before GPUI
    // (or any other thread) starts.
    let preview = cfg!(feature = "routing-preview");
    // A smoke test must not launch, restore or signal a user's live instance.
    let scratch = smoke_test.then(|| tempfile::tempdir().expect("temporary test directory"));
    let paths = if let Some(dir) = scratch.as_ref() {
        boxpilot_core::store::Paths::at(dir.path().to_path_buf())
    } else if preview {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        boxpilot_core::store::Paths::at(exe.with_file_name("preview-data"))
    } else {
        boxpilot_core::store::Paths::detect()
    };
    gpu::apply_at_startup(preferences::Preferences::load(&paths).current.gpu);
    let Some(mut show_requests) = platform::single_instance(smoke_test) else {
        // Another instance is running and has been asked to show itself.
        return;
    };

    let preferences = preferences::Preferences::load(&paths);
    if let Err(e) = preferences.migrate() {
        eprintln!("Could not preserve desktop settings: {e:#}");
        return;
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("boxpilot-worker")
        .enable_all()
        .build()
        .expect("tokio runtime");
    let create = if preview || smoke_test {
        Engine::isolated
    } else {
        Engine::with_paths
    };
    let (engine, mut events) = match create(runtime.handle().clone(), paths) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("BoxPilot failed to start: {e:#}");
            return;
        }
    };
    logger::init(&engine.paths().root);
    log::info!("BoxPilot {} starting", env!("CARGO_PKG_VERSION"));
    if let Some((maker, packages)) = gpu::missing_display_driver() {
        log::warn!(
            "the {maker} GPU drives the display but has no Vulkan driver, so another GPU renders and every frame is copied across; install {packages}"
        );
    }

    let settings = preferences.current.clone();
    // Windows only: elsewhere "administrator" means a privileged core binary.
    if cfg!(windows) && engine.settings().run_as_admin && !boxpilot_core::sys::is_elevated() {
        // Hand over to an elevated instance; it waits for this one to exit.
        let mut args: Vec<String> = std::env::args()
            .skip(1)
            .filter(|a| a != "--restarted")
            .collect();
        args.push("--restarted".into());
        match boxpilot_core::sys::relaunch_elevated(&args.join(" ")) {
            Ok(()) => return,
            Err(e) => log::warn!("continuing without elevation: {e:#}"),
        }
    }
    let (desktop, mut changes) = desktop::Desktop::new(engine.clone(), preferences);
    i18n::set_language(settings.language);

    // The app lives in the tray: closing the window (lightweight mode) must not quit.
    let app = gpui_kit::application()
        .with_assets(ui::assets::AppAssets)
        .with_quit_mode(gpui_kit::QuitMode::Explicit);
    // macOS: clicking the Dock icon brings the window back.
    app.on_reopen(ui::show_main_window);
    app.run(move |cx: &mut App| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(settings.reduce_motion);
        ui::init(cx);
        ui::layout::refresh_system_scale();

        let state = cx.new(|_| AppState::new(engine.clone(), desktop.clone(), settings.language));
        AppState::install(state.clone(), cx);

        let (tray_tx, mut tray_rx) = tokio::sync::mpsc::unbounded_channel();
        match TrayHandle::new(move |a| {
            let _ = tray_tx.send(a);
        }) {
            Ok(tray) => state.update(cx, |s, _| {
                s.tray = Some(tray);
                s.sync_tray();
            }),
            Err(e) => log::error!("tray unavailable: {e:#}"),
        }

        // Engine events -> UI, coalesced to keep rendering cheap under log floods.
        let pump_state = state.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Some(first) = events.recv().await {
                let mut batch = vec![first];
                while let Ok(e) = events.try_recv() {
                    batch.push(e);
                }
                pump_state.update(cx, |s, cx| s.handle_events(batch, cx));
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
            }
        })
        .detach();

        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Some(action) = tray_rx.recv().await {
                cx.update(|cx| handle_tray_action(action, cx));
            }
        })
        .detach();

        cx.spawn(async move |cx: &mut AsyncApp| {
            while show_requests.recv().await.is_some() {
                cx.update(ui::show_main_window);
            }
        })
        .detach();

        let desktop_state = state.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Some(change) = changes.recv().await {
                desktop_state.update(cx, |s, cx| s.handle_desktop_event(change, cx));
            }
        })
        .detach();
        if !smoke_test && !preview {
            engine.runtime().spawn(desktop.clone().update_loop());
        }

        let start_hidden = !smoke_test && autostart && settings.start_minimized;
        if !(start_hidden && ui::lightweight(&settings)) {
            ui::open_main_window(cx, !start_hidden);
        }
        if smoke_test || (preview && !engine.settings().auto_start_core) {
            // Rule-only previews can use the local snapshot without scheduling
            // subscription refresh, address resolution or background probes.
            let offline = engine.clone();
            engine.runtime().spawn(async move {
                offline.refresh_core_version().await;
                offline.refresh_cached_countries().await;
            });
        } else {
            engine.startup_with_login(autostart && !smoke_test);
            #[cfg(target_os = "linux")]
            if !smoke_test {
                ui::ensure_tun_dns_hook(cx);
            }
        }
        if preview && !smoke_test {
            state.update(cx, |s, cx| s.set_page(crate::state::Page::Rules, cx));
        }
        if smoke_test {
            let page = match std::env::var("BOXPILOT_SMOKE_PAGE").as_deref() {
                Ok("rules") => crate::state::Page::Rules,
                Ok("proxies") => crate::state::Page::Proxies,
                Ok("subscriptions") => crate::state::Page::Subscriptions,
                Ok("connections") => crate::state::Page::Connections,
                Ok("logs") => crate::state::Page::Logs,
                Ok("settings") => crate::state::Page::Settings,
                _ => crate::state::Page::Dashboard,
            };
            state.update(cx, |s, cx| s.set_page(page, cx));
            cx.spawn(async move |cx: &mut AsyncApp| {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                cx.update(move |cx| {
                    let ok = AppState::global(cx).read(cx).window.is_some();
                    println!(
                        "ui smoke test: window {}",
                        if ok { "open" } else { "missing" }
                    );
                    AppState::engine(cx).shutdown_blocking();
                    drop(scratch);
                    std::process::exit(if ok { 0 } else { 1 });
                });
            })
            .detach();
        }
    });
    drop(runtime);
}

fn handle_tray_action(action: TrayAction, cx: &mut App) {
    let engine = AppState::engine(cx);
    match action {
        TrayAction::Show => ui::show_main_window(cx),
        TrayAction::ToggleCore => {
            if engine.status().is_running() {
                engine.stop();
            } else {
                engine.start();
            }
        }
        TrayAction::Mode(mode) => engine.set_mode(mode),
        TrayAction::ToggleSystemProxy => {
            engine.update_settings(|s| s.system_proxy = !s.system_proxy)
        }
        TrayAction::ToggleTun => ui::toggle_tun(!engine.settings().tun_enabled, cx),
        TrayAction::UpdateSubscriptions => engine.update_all(),
        TrayAction::Quit => ui::quit(cx),
    }
}
