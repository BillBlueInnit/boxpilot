mod accent;
pub mod anim;
pub mod assets;
mod chrome;
mod connections;
mod dashboard;
pub mod layout;
mod local_nodes;
mod logs;
mod proxies;
mod rules;
mod settings;
pub mod smooth_scroll;
mod subscriptions;
#[cfg(all(unix, not(target_os = "macos")))]
mod sudo_prompt;
pub mod toast;
pub mod widgets;

use crate::preferences::{Backdrop, DesktopSettings, ThemePref};
use boxpilot_core::CoreStatus;
use boxpilot_core::model::Settings;
use gpui_kit::AnimationExt as _;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Theme, ThemeMode, TitleBar, WindowExt as _, h_flex, v_flex,
    window_border,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, App, Context, Entity, FontWeight, ScrollHandle, SpringAnimation, Subscription,
    Window, WindowBackgroundAppearance, WindowOptions, div,
};

use crate::state::{AppState, Page, status_text};
use crate::t;
use layout::dp;
use widgets::*;

pub fn init(cx: &mut App) {
    layout::remember_system_font(cx);
}

pub fn apply_theme(window: Option<&mut Window>, cx: &mut App) {
    let pref = AppState::desktop(cx).settings().theme;
    match window {
        Some(window) => {
            if pref == ThemePref::System {
                // The window must report the system's appearance again first.
                crate::platform::set_frame_theme(window, cx.theme().is_dark(), true);
            }
            match pref {
                ThemePref::System => Theme::sync_system_appearance(Some(window), cx),
                ThemePref::Light => Theme::change(ThemeMode::Light, Some(window), cx),
                ThemePref::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
            }
            // Keep the native frame and Mica tint in step with the app theme.
            let dark = cx.theme().is_dark();
            crate::platform::set_frame_theme(window, dark, pref == ThemePref::System);
            apply_backdrop(&AppState::desktop(cx).settings(), dark, window);
            window.refresh();
        }
        None => match pref {
            ThemePref::System => Theme::sync_system_appearance(None, cx),
            ThemePref::Light => Theme::change(ThemeMode::Light, None, cx),
            ThemePref::Dark => Theme::change(ThemeMode::Dark, None, cx),
        },
    }
    let settings = AppState::desktop(cx).settings();
    // Theme changes reset the colours; put the accent back on top.
    accent::apply(&settings, cx);
    layout::apply_scale(&settings, cx);
}

pub fn platform_mica_supported() -> bool {
    crate::platform::mica_supported()
}

/// Solid disables the native material and compositing work on every desktop.
pub fn mica_active(settings: &DesktopSettings) -> bool {
    settings.mica
        && layout::transparency_tier_for(settings.transparency) != 0
        && crate::platform::mica_supported()
}

fn backdrop(settings: &DesktopSettings) -> WindowBackgroundAppearance {
    if !mica_active(settings) {
        return WindowBackgroundAppearance::Opaque;
    }
    // macOS vibrancy / KWin blur: one material, whatever was picked on Windows.
    if crate::platform::translucency() == crate::platform::Translucency::Blur {
        // ext-background-effect is asked for by BoxPilot itself, inside the
        // frame (see `set_background_blur`); GPUI would blur the shadow margin too.
        return if crate::platform::compositor_blur()
            == Some(crate::platform::CompositorBlur::Effect)
        {
            WindowBackgroundAppearance::Transparent
        } else {
            WindowBackgroundAppearance::Blurred
        };
    }
    match settings.backdrop {
        Backdrop::Mica => WindowBackgroundAppearance::MicaBackdrop,
        Backdrop::MicaAlt => WindowBackgroundAppearance::MicaAltBackdrop,
        Backdrop::Acrylic => WindowBackgroundAppearance::MicaBackdrop,
        // Frosted attaches our own Windows.UI.Composition HostBackdropBrush
        // visual underneath GPUI; keep GPUI's swapchain transparent without
        // activating legacy SetWindowCompositionAttribute blur.
        Backdrop::Frosted => WindowBackgroundAppearance::MicaBackdrop,
    }
}

/// Applies the backdrop material, the frame it needs and surface opacity.
fn apply_backdrop(settings: &DesktopSettings, dark: bool, window: &mut Window) {
    let active = mica_active(settings);
    let win_materials =
        crate::platform::translucency() == crate::platform::Translucency::WindowsMaterials;
    let want_frosted = active && win_materials && settings.backdrop == Backdrop::Frosted;
    let target = if active {
        backdrop(settings)
    } else {
        WindowBackgroundAppearance::Opaque
    };
    if win_materials {
        // Going through Opaque first clears an accent blur left by an earlier
        // material or build; it would sit over the DWM backdrop and hide it.
        window.set_background_appearance(WindowBackgroundAppearance::Opaque);
    }
    // On macOS, gpui's `BlurredView` strips NSVisualEffectView's own tint and
    // keeps neutral behind-window blur, while BoxPilot paints the theme-matched
    // veil on top — so switching Light / Dark / System never needs to tear down
    // the blur view or drop translucency.
    window.set_background_appearance(target);
    // DWM paints its backdrops only in the frame; extend it over the window.
    crate::platform::set_mica_frame(window, active);
    // Windows would swap the backdrop for a flat colour whenever the window
    // is not focused; keep it as it is.
    crate::platform::keep_backdrop_live(window, active);

    let mut frosted = false;
    let tier = layout::transparency_tier_for(settings.transparency);
    if active && win_materials {
        if want_frosted {
            // DWMSBT_AUTO (0) lets our custom HostBackdropBrush composite live
            // behind-window pixels (DWMSBT_NONE suppresses backdrop on Win11).
            crate::platform::set_system_backdrop(window, 0);
            frosted = crate::platform::set_frosted_compositor(window, true, dark, tier);
            if !frosted {
                // The fallback must not keep the host-backdrop flag enabled.
                crate::platform::set_frosted_compositor(window, false, dark, tier);
                crate::platform::set_system_backdrop(window, 3);
            }
        } else {
            crate::platform::set_frosted_compositor(window, false, dark, tier);
            // Every DWM material is tinted by Windows to match light or dark mode
            // (the dark-frame flag), so switching is clean and rounded corners stay native.
            let kind = match settings.backdrop {
                Backdrop::Mica => 2,
                Backdrop::Acrylic => 3,
                Backdrop::MicaAlt => 4,
                Backdrop::Frosted => 0,
            };
            crate::platform::set_system_backdrop(window, kind);
        }
        #[cfg(windows)]
        if matches!(settings.backdrop, Backdrop::Mica | Backdrop::MicaAlt) {
            crate::platform::set_mica_tint(
                window,
                dark,
                tier,
                settings.backdrop == Backdrop::MicaAlt,
            );
        } else if !dark && !frosted {
            crate::platform::set_acrylic_tint(window, tier);
        }
        // Kick DWM so the live material paints even before the window receives focus.
        crate::platform::refresh_backdrop_active(window);
    } else {
        crate::platform::set_frosted_compositor(window, false, dark, tier);
    }
    let glass = active
        && (matches!(settings.backdrop, Backdrop::Acrylic | Backdrop::Frosted)
            || crate::platform::translucency() == crate::platform::Translucency::Blur);
    crate::platform::set_window_border(window);
    layout::set_surface_alpha(active, glass, frosted, settings.transparency);
}

pub fn open_main_window(cx: &mut App, show: bool) {
    let settings = AppState::desktop(cx).settings();
    // Fits the display it opens on; reopens where it was last time.
    let (bounds, min_size) = layout::initial_bounds(&settings, cx);
    let options = WindowOptions {
        window_bounds: Some(bounds),
        window_min_size: Some(min_size),
        show,
        focus: show,
        app_id: Some("BoxPilot".into()),
        // The OS title bar is hidden; the native frame (shadow, rounded
        // corners, resize borders, snap) is kept and our caption area maps
        // onto it. On macOS AppKit keeps the traffic lights and drag region.
        titlebar: Some(gpui_kit::TitlebarOptions {
            title: Some(
                if cfg!(feature = "routing-preview") {
                    concat!("BoxPilot · Preview ", env!("CARGO_PKG_VERSION"))
                } else {
                    "BoxPilot"
                }
                .into(),
            ),
            appears_transparent: true,
            traffic_light_position: Some(gpui_kit::point(dp(14.), dp(14.))),
        }),
        app_owns_titlebar_drag: false,
        window_background: backdrop(&settings),
        // Linux: the window draws its own frame (shadow, resize edges, Breeze
        // or Adwaita buttons), as on Windows and macOS. GPUI otherwise asks
        // for the server's, and KWin would add its title bar above ours.
        // Without a compositor (plain X11) GPUI falls back to the WM's frame.
        // Tiling compositors frame windows themselves (see `chrome::linux_decorations`).
        window_decorations: chrome::linux_decorations(),
        ..TitleBar::window_options()
    };
    // Like gpui_kit::open_window, but the root surface is transparent: the
    // component layer fills it with the theme background, which would cover
    // the Mica backdrop. MainView paints everything itself when Mica is off.
    let result = cx.open_window(options, |window, cx| {
        apply_theme(Some(window), cx);
        window.on_window_should_close(cx, handle_close_request);
        let view = cx.new(|cx| MainView::new(window, cx));
        cx.new(|cx| gpui_kit::base::Root::new(view, window, cx).bg(gpui_kit::transparent_black()))
    });
    match result {
        Ok(handle) => {
            let state = AppState::global(cx);
            state.update(cx, |s, _| s.window = Some(handle.into()));
            // Windows DWM only paints Mica/Acrylic once the window has been shown and
            // received WM_NCACTIVATE(1); nudge it right after the first frame presents.
            if show && cfg!(windows) {
                let any: gpui_kit::AnyWindowHandle = handle.into();
                cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
                    for delay_ms in [60u64, 200] {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(delay_ms))
                            .await;
                        let _ = any.update(cx, |_, window, _| {
                            crate::platform::refresh_backdrop_active(window);
                            window.refresh();
                        });
                    }
                })
                .detach();
            }
        }
        Err(e) => log::error!("failed to open window: {e:#}"),
    }
}

pub fn show_main_window(cx: &mut App) {
    let state = AppState::global(cx);
    let handle = state.read(cx).window;
    let shown = handle.is_some_and(|h| {
        h.update(cx, |_, window, cx| crate::platform::show_window(window, cx))
            .is_ok()
    });
    if !shown {
        // The window was closed (lightweight mode, Linux close-to-tray); open a fresh one.
        open_main_window(cx, true);
    }
}

/// Whether closing the window tears down the UI instead of hiding it.
pub fn lightweight(settings: &DesktopSettings) -> bool {
    settings.close_to_tray && settings.lightweight
}

/// The window's close button: hide to the tray or quit. Returns whether the
/// window should actually be destroyed.
pub fn handle_close_request(window: &mut Window, cx: &mut App) -> bool {
    let saved = layout::saved_window(window);
    AppState::desktop(cx).update_settings(move |s| s.window = Some(saved));
    let settings = AppState::desktop(cx).settings();
    if !settings.close_to_tray {
        quit(cx);
        false
    } else if lightweight(&settings) {
        enter_lightweight(cx);
        true
    } else {
        crate::platform::hide_to_tray(window, cx)
    }
}

/// Lightweight mode: the window, its renderer and every page are dropped;
/// the core, tray, scheduler and system proxy keep running. The tray or a
/// second launch opens a fresh window.
fn enter_lightweight(cx: &mut App) {
    log::info!("window closed: lightweight mode");
    #[cfg(windows)]
    crate::frosted::clear();
    AppState::global(cx).update(cx, |s, _| s.window = None);
    // Give the window time to be torn down before handing memory back.
    cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(2))
            .await;
        let closed = cx.update(|cx| AppState::global(cx).read(cx).window.is_none());
        if closed {
            crate::platform::trim_memory();
        }
    })
    .detach();
}

/// The app icon as an image, drawn from the same shape as the .exe icon.
fn app_icon() -> std::sync::Arc<gpui_kit::Image> {
    static ICON: std::sync::OnceLock<std::sync::Arc<gpui_kit::Image>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        std::sync::Arc::new(gpui_kit::Image::from_bytes(
            gpui_kit::ImageFormat::Svg,
            crate::icon_art::SVG.as_bytes().to_vec(),
        ))
    })
    .clone()
}

/// Starts a fresh instance and exits (used to apply start-up settings).
pub fn restart_app(cx: &mut App) {
    remember_window(cx);
    AppState::engine(cx).shutdown_blocking();
    // After an in-place update this is the new executable.
    if let Some(exe) = crate::update::restart_target()
        && let Err(e) = std::process::Command::new(exe).arg("--restarted").spawn()
    {
        log::error!("restart failed: {e:#}");
        return;
    }
    cx.quit();
}

/// Clears the chosen data and starts a fresh instance. Unlike a normal
/// restart nothing is saved on the way out, not even the window position.
pub fn reset_app(scope: boxpilot_core::ResetScope, cx: &mut App) {
    if scope.settings
        && let Err(e) = AppState::desktop(cx).reset()
    {
        log::error!("reset desktop preferences: {e:#}");
    }
    AppState::engine(cx).reset_blocking(scope);
    if let Some(exe) = crate::update::restart_target()
        && let Err(e) = std::process::Command::new(exe).arg("--restarted").spawn()
    {
        log::error!("restart after reset failed: {e:#}");
    }
    cx.quit();
}

/// Saves the window's size and position for the next start.
fn remember_window(cx: &mut App) {
    let Some(handle) = AppState::global(cx).read(cx).window else {
        return;
    };
    if let Ok(saved) = handle.update(cx, |_, window, _| layout::saved_window(window)) {
        AppState::desktop(cx).update_settings(move |s| s.window = Some(saved));
    }
}

/// Stops the core, restores the system proxy and exits.
pub fn quit(cx: &mut App) {
    remember_window(cx);
    AppState::engine(cx).shutdown_blocking();
    cx.quit();
}

/// Asks to restart elevated; `apply` is saved first so it takes effect after the restart.
fn confirm_elevation(body: &'static str, apply: fn(&mut Settings), cx: &mut App) {
    show_main_window(cx);
    let Some(handle) = AppState::global(cx).read(cx).window else {
        return;
    };
    let _ = handle.update(cx, |_, window, cx| {
        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;
            dialog
                .title(t!("admin.title"))
                .w(dp(480.))
                .child(div().text_sm().text_color(muted).child(body))
                .footer(
                    DialogFooter::new().child(cancel_button()).child(
                        btn("restart-admin")
                            .primary()
                            .label(t!("btn.restart_admin"))
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                restart_elevated(apply, cx);
                            }),
                    ),
                )
        });
    });
}

/// Enables or disables TUN mode. On Windows TUN needs an elevated app; on
/// macOS / Linux the core binary is granted the privilege instead.
pub fn toggle_tun(enable: bool, cx: &mut App) {
    let engine = AppState::engine(cx);
    if engine.is_isolated() {
        return;
    }
    if !enable || (engine.tun_permitted() && !tun_dns_setup_needed()) {
        engine.update_settings(|s| s.tun_enabled = enable);
        return;
    }
    if cfg!(windows) {
        confirm_elevation(t!("admin.body_tun"), |s| s.tun_enabled = true, cx);
    } else {
        grant_core_privilege(Some(|s: &mut Settings| s.tun_enabled = true), cx);
    }
}

fn tun_dns_setup_needed() -> bool {
    #[cfg(target_os = "linux")]
    {
        boxpilot_core::sys::tun_dns_hook_needed()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Portable Linux builds install the TUN DNS hook the first time TUN is used.
/// Native packages already ship it. A cancelled prompt leaves TUN on native DNS.
pub fn ensure_tun_dns_hook(cx: &mut App) {
    if !tun_dns_setup_needed() {
        return;
    }
    let engine = AppState::engine(cx);
    if engine.is_isolated() || !engine.settings().tun_enabled {
        return;
    }
    grant_core_privilege(None, cx);
}

pub fn toggle_run_as_admin(enable: bool, cx: &mut App) {
    let engine = AppState::engine(cx);
    if engine.is_isolated() {
        return;
    }
    if !cfg!(windows) {
        // macOS / Linux: "administrator" means a privileged core binary.
        if enable && !engine.tun_permitted() {
            grant_core_privilege(Some(|s: &mut Settings| s.run_as_admin = true), cx);
        } else {
            engine.update_settings(|s| s.run_as_admin = enable);
        }
        return;
    }
    if !enable || boxpilot_core::sys::is_elevated() {
        engine.update_settings(|s| s.run_as_admin = enable);
        return;
    }
    confirm_elevation(t!("admin.body_run"), |s| s.run_as_admin = true, cx);
}

/// macOS / Linux: asks the system for an administrator password to let the
/// core create TUN interfaces (setuid on macOS, capabilities on Linux).
/// Linux without a polkit agent gets BoxPilot's own password dialog.
fn grant_core_privilege(apply: Option<fn(&mut Settings)>, cx: &mut App) {
    let engine = AppState::engine(cx);
    let state = AppState::global(cx);
    let Some(prompt) = state.update(cx, |s, _| s.tun_prompt.begin()) else {
        return;
    };
    let window = state.read(cx).window;
    let task = engine.runtime().spawn({
        let engine = engine.clone();
        async move { engine.grant_tun_privilege().await }
    });
    cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        let result = task.await.map_err(anyhow::Error::from).and_then(|r| r);
        let _prompt = prompt;
        cx.update(|cx| match result {
            Ok(()) => after_grant(apply, &engine),
            #[cfg(all(unix, not(target_os = "macos")))]
            Err(e)
                if e.downcast_ref::<boxpilot_core::sys::GrantError>()
                    == Some(&boxpilot_core::sys::GrantError::PasswordRequired) =>
            {
                sudo_prompt::open(apply, _prompt, cx)
            }
            Err(e) => {
                if let Some(handle) = window {
                    let _ = handle.update(cx, |_, window, cx| {
                        toast::warning(format!("{e:#}"), window, cx);
                    });
                }
            }
        });
    })
    .detach();
}

/// Applies the setting the grant was for. A core that stopped for want of
/// the permission (TUN already on, the core since updated) starts again,
/// since the setting itself may not change.
fn after_grant(apply: Option<fn(&mut Settings)>, engine: &std::sync::Arc<boxpilot_core::Engine>) {
    let blocked = matches!(
        engine.status(),
        CoreStatus::Failed(boxpilot_core::CoreFailure::TunPermission)
    );
    if let Some(apply) = apply {
        engine.update_settings(apply);
    }
    if blocked {
        engine.start();
    }
}

fn restart_elevated(apply: fn(&mut Settings), cx: &mut App) {
    let engine = AppState::engine(cx);
    let before = engine.settings();
    engine.update_settings(apply);
    engine.shutdown_blocking();
    // The UAC prompt is waited for on a shell thread (see `shell_thread`).
    let elevated =
        crate::platform::shell_thread(|| boxpilot_core::sys::relaunch_elevated("--restarted"));
    cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        let result = elevated
            .await
            .unwrap_or_else(|_| Err(anyhow::anyhow!("elevation was cancelled")));
        cx.update(|cx| match result {
            Ok(()) => cx.quit(),
            Err(e) => {
                engine.update_settings(move |s| *s = before);
                engine.start();
                if let Some(handle) = AppState::global(cx).read(cx).window {
                    let _ = handle.update(cx, |_, window, cx| {
                        toast::warning(format!("{e:#}"), window, cx);
                    });
                }
            }
        });
    })
    .detach();
}

/// Footer button that closes the active dialog.
pub(crate) fn cancel_button() -> Button {
    btn("dialog-cancel")
        .label(t!("btn.cancel"))
        .on_click(|_, window, cx| window.close_dialog(cx))
}

const NAV_ITEM_H: f32 = 36.0;
const NAV_GAP: f32 = 2.0;

pub struct MainView {
    state: Entity<AppState>,
    sidebar: Entity<Sidebar>,
    viewport: Entity<PageViewport>,
    toasts: Entity<toast::ToastHost>,
    last_theme: ThemePref,
    last_accent: crate::preferences::Accent,
    /// Translucency, material and transparency last applied to the window.
    last_look: (bool, Backdrop, u32),
    _subscriptions: Vec<Subscription>,
}

impl MainView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AppState::global(cx);
        let settings = state.read(cx).desktop.settings();
        let subs = vec![
            cx.observe_in(&state, window, |this: &mut Self, state, window, cx| {
                let settings = state.read(cx).desktop.settings();
                if settings.theme != this.last_theme || settings.accent != this.last_accent {
                    this.last_theme = settings.theme;
                    this.last_accent = settings.accent;
                    apply_theme(Some(window), cx);
                }
                if layout::apply_scale(&settings, cx) {
                    window.refresh();
                }
                let look = (
                    mica_active(&settings),
                    settings.backdrop,
                    settings.transparency,
                );
                if look != this.last_look {
                    // Update the existing tint without cycling DWM or rebuilding the blur.
                    #[cfg(windows)]
                    let retinted = look.0
                        && this.last_look.0
                        && this.last_look.1 == look.1
                        && crate::frosted::retint(
                            cx.theme().is_dark(),
                            layout::transparency_tier_for(look.2),
                        );
                    #[cfg(not(windows))]
                    let retinted = false;
                    this.last_look = look;
                    if retinted {
                        layout::set_surface_alpha(
                            true,
                            layout::is_glass(),
                            layout::is_frosted(),
                            look.2,
                        );
                    } else {
                        apply_backdrop(&settings, cx.theme().is_dark(), window);
                        layout::apply_scale(&settings, cx);
                    }
                    // Text boxes are restyled for (or back from) a translucent window.
                    accent::apply(&settings, cx);
                    window.refresh();
                }
                // State notifications include navigation, badges and preferences.
                this.sidebar.update(cx, |_, cx| cx.notify());
                this.viewport.update(cx, |_, cx| cx.notify());
                cx.notify();
            }),
            // The OS text size may have changed while the window was in the background.
            cx.observe_window_activation(window, |this: &mut Self, window, cx| {
                if window.is_window_active() {
                    layout::refresh_system_scale();
                    let settings = this.state.read(cx).desktop.settings();
                    if layout::apply_scale(&settings, cx) {
                        window.refresh();
                    }
                }
            }),
            cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
                if this.last_theme == ThemePref::System {
                    apply_theme(Some(window), cx);
                }
            }),
        ];
        let toasts = cx.new(|_| toast::ToastHost::new());
        toast::ToastHost::register_global(&toasts, cx);
        let sidebar = cx.new(|_| Sidebar {
            state: state.clone(),
        });
        let viewport = cx.new(|cx| PageViewport {
            state: state.clone(),
            dashboard: cx.new(|cx| dashboard::DashboardPage::new(cx)),
            proxies: cx.new(|cx| proxies::ProxiesPage::new(window, cx)),
            subscriptions: cx.new(|cx| subscriptions::SubscriptionsPage::new(window, cx)),
            rules: cx.new(|cx| rules::RulesPage::new(window, cx)),
            connections: cx.new(|cx| connections::ConnectionsPage::new(window, cx)),
            logs: cx.new(|cx| logs::LogsPage::new(window, cx)),
            settings: cx.new(|cx| settings::SettingsPage::new(window, cx)),
            scroll: Page::ALL.iter().map(|_| ScrollHandle::new()).collect(),
            last_page: Page::Dashboard,
        });
        Self {
            viewport,
            sidebar,
            toasts,
            state,
            last_theme: settings.theme,
            last_accent: settings.accent,
            last_look: (
                mica_active(&settings),
                settings.backdrop,
                settings.transparency,
            ),
            _subscriptions: subs,
        }
    }
}

struct Sidebar {
    state: Entity<AppState>,
}

impl Sidebar {
    fn page_icon(p: Page) -> Icon {
        match p {
            Page::Dashboard => IconName::LayoutDashboard.into(),
            Page::Proxies => extra_icon(Lucide::Earth),
            Page::Subscriptions => extra_icon(Lucide::Rss),
            Page::Rules => extra_icon(Lucide::Route),
            Page::Connections => extra_icon(Lucide::Cable),
            Page::Logs => extra_icon(Lucide::ScrollText),
            Page::Settings => IconName::Settings.into(),
        }
    }

    fn render_sidebar(
        &self,
        page: Page,
        mica: bool,
        m: layout::Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let compact = m.compact_nav;
        // Linux desktops may put the window buttons on the left (button-layout).
        let left_controls = chrome::window_controls(chrome::Side::Left, window, cx);
        let engine = self.state.read(cx).engine.clone();
        let status = engine.status();
        let t = cx.theme();
        let status_color = match &status {
            CoreStatus::Running => t.success,
            CoreStatus::Starting | CoreStatus::Stopping => t.warning,
            CoreStatus::Failed(_) => t.danger,
            CoreStatus::Stopped => t.muted_foreground,
        };
        let version = engine
            .core_version_display()
            .map(|v| format!("sing-box {v}"))
            .unwrap_or_else(|| t!("core.not_installed_short").to_string());
        let (sub_count, rule_count) = self.state.read(cx).sidebar_counts;

        // The selection indicator and its left accent bar travel together as
        // one unit on a single spring so they stay aligned at every frame.
        let idx = page.index();
        let step = NAV_ITEM_H + NAV_GAP;
        let top = idx as f32 * step;
        let dark = t.is_dark();
        // Keep the active row neutral, even with a saturated system accent.
        // The moving accent bar and active glyph carry selection together.
        let accent = if dark {
            gpui_kit::white().opacity(0.135)
        } else {
            gpui_kit::black().opacity(if layout::frosted_style() { 0.085 } else { 0.07 })
        };
        let nav_radius = if layout::frosted_style() {
            dp(9.)
        } else {
            t.radius
        };
        let hover = if dark {
            gpui_kit::white().opacity(0.072)
        } else {
            gpui_kit::black().opacity(0.04)
        };
        let status_bg = if dark {
            gpui_kit::white().opacity(0.05)
        } else {
            gpui_kit::black().opacity(0.035)
        };
        let indicator = h_flex()
            .absolute()
            .left_0()
            .right_0()
            .h(dp(NAV_ITEM_H))
            .items_center()
            .rounded(nav_radius)
            .bg(accent)
            .child(
                div()
                    .ml(dp(1.))
                    .w(dp(3.))
                    .h(dp(15.))
                    .rounded_full()
                    .bg(t.primary),
            )
            .with_spring(
                "nav-indicator",
                SpringAnimation::new(anim::SNAPPY).to(dp(top)),
                |d, v| d.top(v),
            );

        let items = Page::ALL.map(|p| {
            let active = p == page;
            let state = self.state.clone();
            let badge = match p {
                Page::Subscriptions if sub_count > 0 => Some(sub_count),
                Page::Rules if rule_count > 0 => Some(rule_count),
                _ => None,
            };
            let title = p.title();
            h_flex()
                .id(("nav", p.index()))
                .h(dp(NAV_ITEM_H))
                .px_3()
                .gap_2p5()
                .items_center()
                .when(compact, |d| {
                    d.justify_center()
                        .tooltip(move |window, cx| text_hint(title, window, cx))
                })
                .rounded(nav_radius)
                .cursor_pointer()
                .text_sm()
                .when(active, |d| {
                    d.text_color(t.sidebar_accent_foreground)
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!active, |d| {
                    d.text_color(t.sidebar_foreground.opacity(if dark { 0.84 } else { 0.89 }))
                        .hover(|d| d.text_color(t.sidebar_foreground).bg(hover))
                })
                .on_click(move |_, _, cx| state.update(cx, |s, cx| s.set_page(p, cx)))
                .child(Self::page_icon(p).size(dp(17.)).text_color(if active {
                    t.primary
                } else {
                    t.muted_foreground
                }))
                .when(!compact, |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_height(gpui_kit::relative(1.4))
                            .truncate()
                            .child(title),
                    )
                })
                .when_some(badge.filter(|_| !compact), |d, n| {
                    d.child(
                        div()
                            .flex_none()
                            .text_xs()
                            .line_height(gpui_kit::relative(1.2))
                            .text_color(t.muted_foreground)
                            .child(n.to_string()),
                    )
                })
        });

        let busy = status.is_busy();
        let status_dot = if busy {
            // Breathing dot: simple harmonic motion while the core is changing state.
            dot(status_color)
                .with_animation(
                    "status-breathe",
                    Animation::new(std::time::Duration::from_millis(1200))
                        .repeat()
                        .with_easing(|t| 0.5 - 0.5 * (t * std::f32::consts::TAU).cos()),
                    |d, v| d.opacity(0.35 + 0.65 * v),
                )
                .into_any_element()
        } else {
            dot(status_color).into_any_element()
        };

        v_flex()
            .w(dp(m.sidebar))
            .h_full()
            .flex_none()
            .when(!mica, |d| d.bg(t.sidebar))
            .when_some(left_controls, |d, controls| {
                d.child(
                    h_flex()
                        .h(gpui_kit::px(chrome::CAPTION_H))
                        .child(controls)
                        .child(chrome::drag_region("drag-left-controls").flex_1().h_full()),
                )
            })
            // The logo block doubles as a window drag handle (it has no controls).
            .child(
                chrome::drag_region("drag-sidebar")
                    .pt(gpui_kit::px(chrome::SIDEBAR_TOP_INSET))
                    .child(
                        h_flex()
                            .px_3()
                            .when(compact, |d| d.px_0().justify_center())
                            .pt_3()
                            .pb_4()
                            .gap_2p5()
                            .items_center()
                            // The app icon itself, as on the taskbar and the .exe.
                            .child(gpui_kit::img(app_icon()).size(dp(30.)).flex_none())
                            .when(!compact, |d| {
                                d.child(
                                    v_flex()
                                        .min_w_0()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .whitespace_nowrap()
                                                .child(
                                                    div()
                                                        .text_size(dp(15.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .child("BoxPilot"),
                                                )
                                                .when(cfg!(feature = "routing-preview"), |row| {
                                                    row.child(
                                                        div()
                                                            .flex_none()
                                                            .px(dp(5.))
                                                            .py(dp(1.))
                                                            .text_size(dp(10.))
                                                            .line_height(gpui_kit::relative(1.4))
                                                            .rounded(dp(5.))
                                                            .bg(t.sidebar_accent)
                                                            .text_color(t.muted_foreground)
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .child("Preview"),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .line_height(gpui_kit::relative(1.4))
                                                .text_color(t.muted_foreground)
                                                .truncate()
                                                .child(version),
                                        ),
                                )
                            }),
                    ),
            )
            .child(
                div().px_2().child(
                    v_flex()
                        .relative()
                        .gap(dp(NAV_GAP))
                        .child(indicator)
                        .children(items),
                ),
            )
            .child(chrome::drag_region("drag-sidebar-fill").flex_1())
            .child(
                h_flex()
                    .mx_2()
                    .mb_3()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .rounded(nav_radius)
                    .bg(status_bg)
                    .when(compact, |d| d.justify_center().px_0())
                    .child(status_dot)
                    .when(!compact, |d| {
                        d.child(
                            div()
                                .text_sm()
                                .line_height(gpui_kit::relative(1.4))
                                .min_w_0()
                                .truncate()
                                .child(status_text(&status)),
                        )
                    }),
            )
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.state.read(cx).page;
        self.render_sidebar(
            page,
            layout::translucent(),
            layout::metrics(window),
            window,
            cx,
        )
    }
}

// Caching a fixed-size viewport keeps the natural height of the scrolling
// document. Descendant notifications and bounds changes invalidate it normally.
struct PageViewport {
    state: Entity<AppState>,
    dashboard: Entity<dashboard::DashboardPage>,
    proxies: Entity<proxies::ProxiesPage>,
    subscriptions: Entity<subscriptions::SubscriptionsPage>,
    rules: Entity<rules::RulesPage>,
    connections: Entity<connections::ConnectionsPage>,
    logs: Entity<logs::LogsPage>,
    settings: Entity<settings::SettingsPage>,
    /// Scroll handles per page (reset to top on page switch).
    scroll: Vec<ScrollHandle>,
    last_page: Page,
}

impl Render for PageViewport {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.state.read(cx).page;
        if page != self.last_page {
            self.last_page = page;
            self.scroll[page.index()]
                .set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)));
            if page == Page::Rules {
                self.rules.read(cx).scroll_to_top();
            }
            if page == Page::Connections {
                self.connections.update(cx, |c, _| c.scroll_to_top());
            }
        }
        let content: gpui_kit::AnyView = match page {
            Page::Dashboard => self.dashboard.clone().into(),
            Page::Proxies => self.proxies.clone().into(),
            Page::Subscriptions => self.subscriptions.clone().into(),
            Page::Rules => self.rules.clone().into(),
            Page::Connections => self.connections.clone().into(),
            Page::Logs => self.logs.clone().into(),
            Page::Settings => self.settings.clone().into(),
        };
        let full_height = matches!(page, Page::Connections | Page::Logs);
        let m = layout::metrics(window);
        let top_pad = 16.0;
        // Render the active page immediately at full opacity so switching pages
        // never flashes blank; each scrollable page keeps its own scroll offset.
        if page == Page::Rules {
            div()
                .size_full()
                .min_h_0()
                .child(content)
                .into_any_element()
        } else if full_height {
            v_flex()
                .size_full()
                .min_h_0()
                .px(dp(m.inset))
                .pb_5()
                .pt(dp(top_pad))
                .child(content)
                .into_any_element()
        } else {
            let handle = self.scroll[page.index()].clone();
            smooth_scroll::with_scrollbar(
                ("page-scrollbar", page.index()),
                &handle,
                smooth_scroll::smooth_scroll(
                    ("smooth", page.index()),
                    &handle,
                    div()
                        .id(("content", page.index()))
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&handle)
                        .child(
                            div()
                                .w_full()
                                .px(dp(m.inset))
                                .pb_5()
                                .pt(dp(top_pad))
                                .child(content),
                        ),
                ),
            )
            .size_full()
            .into_any_element()
        }
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // What was applied (macOS may fall back to opaque), not just the setting.
        let mica = layout::translucent();
        let t = cx.theme();
        let (fg, sidebar_bg, sheet_radius) = (t.foreground, t.sidebar, t.radius_lg);
        let dark = t.is_dark();
        let sheet_edge = hairline(cx);
        let layer_fill = layer(cx);
        // All translucent materials (Mica, Mica Alt, Acrylic, Frosted, OS blur)
        // share one seamless window-wide glass sheet with no vertical divider
        // line between the sidebar and content, matching macOS vibrancy.
        //
        // Important GPUI compositing rule: never stack a translucent fill on
        // the root underneath translucent cards on Windows (GPUI's DirectX
        // premultiplied blend turns stacked translucent layers flat opaque grey).
        // For Windows Frosted, the tint lives on the GPU compositor layer under
        // GPUI; for Windows Mica / Mica Alt / Acrylic, only the Solid tier
        // (alpha = 1.0, fully opaque) paints the base while Subtle..Ultra leave
        // the root clear so native DWM material shines cleanly through cards.
        let glass = layout::is_glass();
        let frosted = layout::is_frosted();
        let window_veil = if !mica || frosted {
            None
        } else if cfg!(windows) {
            let alpha = layout::pick_tier([1.0, 0.0, 0.0, 0.0, 0.0]);
            (alpha > 0.0).then(|| t.background.opacity(alpha))
        } else if glass {
            if dark {
                let alpha = layout::pick_tier([1.0, 0.90, 0.75, 0.59, 0.41]);
                Some(gpui_kit::Hsla::from(gpui_kit::rgb(0x202127)).opacity(alpha))
            } else {
                let alpha = layout::pick_tier([1.00, 0.95, 0.90, 0.79, 0.62]);
                Some(gpui_kit::Hsla::from(gpui_kit::rgb(0xF1F5FC)).opacity(alpha))
            }
        } else if dark {
            let alpha = layout::pick_tier([0.96, 0.42, 0.16, 0.00, 0.00]);
            (alpha > 0.0).then(|| t.background.opacity(alpha))
        } else {
            let alpha = layout::pick_tier([1.0, 0.0, 0.0, 0.0, 0.0]);
            (alpha > 0.0).then(|| t.background.opacity(alpha))
        };

        let m = layout::metrics(window);
        let caption = chrome::caption_bar(window, cx);
        let lang = self.state.read(cx).language;
        let fallbacks = layout::font_fallbacks(lang, cx);
        let content = h_flex()
            .relative()
            .size_full()
            .when_some(fallbacks, |mut d, fb| {
                d.text_style().font_fallbacks = Some(fb);
                d
            })
            .text_color(fg)
            .when(!mica, |d| d.bg(sidebar_bg))
            .when_some(window_veil, |d, fill| d.bg(fill))
            .child(
                self.sidebar.clone().cached(
                    gpui_kit::StyleRefinement::default()
                        .w(dp(m.sidebar))
                        .h_full()
                        .flex_none(),
                ),
            )
            .child(
                v_flex().flex_1().min_w_0().h_full().child(caption).child(
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        // An opaque window puts the content on a raised sheet, as
                        // in Windows 11 apps; all translucent materials flow
                        // seamlessly across sidebar and content.
                        .when(!mica, |d| {
                            d.bg(layer_fill)
                                .border_l_1()
                                .border_t_1()
                                .border_color(sheet_edge)
                                .rounded_tl(sheet_radius)
                        })
                        .child(
                            self.viewport
                                .clone()
                                .cached(gpui_kit::StyleRefinement::default().size_full()),
                        ),
                ),
            )
            .child(gpui_kit::deferred(self.toasts.clone()).with_priority(100));
        // Linux: gpui-kit's Root already frames the window (border, shadow
        // margin, resize edges). A second frame here would fight it over the
        // client inset, each frame, and the window would redraw without end.
        // The blur behind the window stays inside Root's frame.
        if cfg!(target_os = "linux") {
            crate::platform::set_background_blur(window, mica);
            return content.into_any_element();
        }
        window_border().child(content).into_any_element()
    }
}
