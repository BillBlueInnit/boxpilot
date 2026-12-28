//! UI-side application state: page selection, traffic counters and the bridge
//! between engine events and GPUI.

use std::sync::Arc;

use crate::desktop::{Desktop, DesktopEvent};
use crate::preferences::Language;
use boxpilot_core::clash_api::Traffic;
use boxpilot_core::{CoreStatus, Engine, Event, Msg, NoticeKind};
use gpui_kit::{AnyWindowHandle, App, Context, Entity, Global};

use crate::t;
use crate::tray::TrayHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Proxies,
    Subscriptions,
    Rules,
    Connections,
    Logs,
    Settings,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Page::Dashboard,
        Page::Proxies,
        Page::Subscriptions,
        Page::Rules,
        Page::Connections,
        Page::Logs,
        Page::Settings,
    ];

    pub fn title(&self) -> &'static str {
        match self {
            Page::Dashboard => t!("nav.dashboard"),
            Page::Proxies => t!("nav.proxies"),
            Page::Subscriptions => t!("nav.subscriptions"),
            Page::Rules => t!("nav.rules"),
            Page::Connections => t!("nav.connections"),
            Page::Logs => t!("nav.logs"),
            Page::Settings => t!("nav.settings"),
        }
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|p| p == self).unwrap_or(0)
    }
}

/// One sample per second: the dashboard shows the last minute.
pub const TREND_SAMPLES: usize = 60;

/// The last minute of the current connection.
#[derive(Default)]
pub struct TrafficTrend {
    samples: std::collections::VecDeque<Traffic>,
}

impl TrafficTrend {
    fn push(&mut self, sample: Traffic) {
        if self.samples.len() == TREND_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    /// The core sends no closing sample when it goes down. Without this the
    /// last speed would stay on screen while disconnected.
    fn core_changed(&mut self, running: bool) {
        if !running {
            self.samples.clear();
        }
    }

    pub fn latest(&self) -> Traffic {
        self.at(0).unwrap_or_default()
    }

    /// The sample taken `age` seconds ago.
    pub fn at(&self, age: usize) -> Option<Traffic> {
        self.samples.iter().rev().nth(age).copied()
    }

    fn has_trace(&self) -> bool {
        self.samples.iter().any(|t| t.up != 0 || t.down != 0)
    }

    /// The highest upload and download speeds, which need not coincide.
    pub fn peak(&self) -> Traffic {
        self.samples
            .iter()
            .fold(Traffic::default(), |peak, s| Traffic {
                up: peak.up.max(s.up),
                down: peak.down.max(s.down),
            })
    }
}

/// Shared by the tray, dashboard and settings. Closing a prompt (including
/// the sudo fallback) releases the last token and permits an explicit retry.
#[derive(Default)]
pub struct TunPrompt(std::sync::Weak<()>);

impl TunPrompt {
    pub fn begin(&mut self) -> Option<Arc<()>> {
        if self.0.upgrade().is_some() {
            return None;
        }
        let token = Arc::new(());
        self.0 = Arc::downgrade(&token);
        Some(token)
    }
}

pub struct AppState {
    pub engine: Arc<Engine>,
    pub desktop: Arc<Desktop>,
    pub page: Page,
    pub trend: TrafficTrend,
    pub sidebar_counts: (usize, usize),
    pub session_up: u64,
    pub session_down: u64,
    /// Bumped whenever new log lines arrive.
    pub log_rev: u64,
    last_relative_time_refresh: std::time::Instant,
    pub window: Option<AnyWindowHandle>,
    pub tray: Option<TrayHandle>,
    pub tun_prompt: TunPrompt,
    pub language: Language,
    /// When jumping from Rules to Proxies, selects this group tab once.
    pub pending_proxy_group: Option<String>,
}

impl gpui_kit::EventEmitter<Page> for AppState {}

/// Navigation within the single Rules page. The editor keeps its draft.
pub enum RuleTarget {
    Priority(String),
    Groups,
    Services,
}
impl gpui_kit::EventEmitter<RuleTarget> for AppState {}

struct GlobalAppState(Entity<AppState>);
impl Global for GlobalAppState {}

pub fn status_text(status: &CoreStatus) -> &'static str {
    match status {
        CoreStatus::Running => t!("status.connected"),
        CoreStatus::Starting => t!("status.connecting"),
        CoreStatus::Stopping => t!("status.disconnecting"),
        CoreStatus::Failed(_) => t!("status.error"),
        CoreStatus::Stopped => t!("status.disconnected"),
    }
}

pub fn notice_text(msg: &Msg) -> String {
    let template = crate::i18n::tr_dyn(msg.key);
    let args: Vec<&dyn std::fmt::Display> = msg
        .args
        .iter()
        .map(|a| a as &dyn std::fmt::Display)
        .collect();
    crate::i18n::fill(&template, &args)
}

impl AppState {
    pub fn new(engine: Arc<Engine>, desktop: Arc<Desktop>, language: Language) -> Self {
        Self {
            sidebar_counts: sidebar_counts(&engine),
            engine,
            desktop,
            page: Page::Dashboard,
            trend: TrafficTrend::default(),
            session_up: 0,
            session_down: 0,
            log_rev: 0,
            last_relative_time_refresh: std::time::Instant::now(),
            window: None,
            tray: None,
            tun_prompt: TunPrompt::default(),
            language,
            pending_proxy_group: None,
        }
    }

    pub fn install(state: Entity<AppState>, cx: &mut App) {
        cx.set_global(GlobalAppState(state));
    }

    pub fn global(cx: &App) -> Entity<AppState> {
        cx.global::<GlobalAppState>().0.clone()
    }

    pub fn engine(cx: &App) -> Arc<Engine> {
        Self::global(cx).read(cx).engine.clone()
    }

    pub fn desktop(cx: &App) -> Arc<Desktop> {
        Self::global(cx).read(cx).desktop.clone()
    }

    pub fn handle_desktop_event(&mut self, event: DesktopEvent, cx: &mut Context<Self>) {
        match event {
            DesktopEvent::Notice(kind, msg) => {
                self.handle_events(vec![Event::Notice(kind, msg)], cx)
            }
            DesktopEvent::Update => {
                if self.page == Page::Settings {
                    cx.emit(Page::Settings);
                }
            }
            DesktopEvent::Preferences => {
                let settings = self.desktop.settings();
                cx.set_reduce_motion(settings.reduce_motion);

                let language = settings.language;
                if language != self.language {
                    self.language = language;
                    crate::i18n::set_language(language);
                    if let Some(tray) = &mut self.tray {
                        tray.relabel();
                    }
                    self.sync_tray();
                    if let Some(window) = self.window {
                        let _ = window.update(cx, |_, window, _| window.refresh());
                    }
                }

                cx.emit(self.page);
                cx.notify();
            }
        }
    }

    pub fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            if page == Page::Proxies {
                self.engine.refresh_proxies();
            }
            cx.emit(page);
            cx.notify();
        }
    }

    pub fn open_rules(&mut self, target: RuleTarget, cx: &mut Context<Self>) {
        self.set_page(Page::Rules, cx);
        cx.emit(target);
    }

    /// Navigates to the Proxies page and focuses a specific group tab.
    pub fn open_proxy_group(&mut self, group: String, cx: &mut Context<Self>) {
        self.pending_proxy_group = Some(group);
        self.page = Page::Proxies;
        self.engine.refresh_proxies();
        cx.emit(Page::Proxies);
        cx.notify();
    }

    pub fn handle_events(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        let refresh_page = should_refresh(
            self.page,
            &events,
            self.last_relative_time_refresh.elapsed(),
            &self.trend,
        );
        let mut refresh_shell = events
            .iter()
            .any(|e| matches!(e, Event::Settings | Event::Status | Event::CoreInfo));
        if events.iter().any(|e| {
            matches!(
                e,
                Event::Settings | Event::RuleProviders | Event::Subscriptions
            )
        }) {
            let counts = sidebar_counts(&self.engine);
            refresh_shell |= counts != self.sidebar_counts;
            self.sidebar_counts = counts;
        }
        let core_changed = events.iter().any(|e| matches!(e, Event::Status));
        let mut notices = Vec::new();
        let mut tray_dirty = false;
        for e in events {
            match e {
                Event::Traffic(t) => {
                    self.trend.push(t);
                    self.session_up += t.up;
                    self.session_down += t.down;
                }
                Event::Log => self.log_rev += 1,
                Event::Notice(kind, msg) => notices.push((kind, msg)),
                Event::Settings | Event::Status => tray_dirty = true,
                _ => {}
            }
        }
        if core_changed {
            self.trend.core_changed(self.engine.status().is_running());
        }
        if tray_dirty {
            self.sync_tray();
        }
        if let Some(window) = self.window {
            for (kind, msg) in notices {
                let text = notice_text(&msg);
                let toast_kind = match kind {
                    NoticeKind::Info => crate::ui::toast::ToastKind::Info,
                    NoticeKind::Success => crate::ui::toast::ToastKind::Success,
                    NoticeKind::Warning => crate::ui::toast::ToastKind::Warning,
                    NoticeKind::Error => crate::ui::toast::ToastKind::Error,
                };
                let _ = window.update(cx, |_, window, cx| {
                    crate::ui::toast::show(toast_kind, text, window, cx);
                });
            }
        }
        if refresh_page {
            self.last_relative_time_refresh = std::time::Instant::now();
            cx.emit(self.page);
        }
        if refresh_shell {
            cx.notify();
        }
    }

    pub fn sync_tray(&mut self) {
        let status = self.engine.status();
        let s = self.engine.settings();
        let tooltip = format!(
            "{} — {} · {}{}",
            if self.engine.is_isolated() {
                concat!("BoxPilot · Preview ", env!("CARGO_PKG_VERSION"))
            } else {
                "BoxPilot"
            },
            status_text(&status),
            crate::ui::widgets::mode_label(s.mode),
            if s.system_proxy && status.is_running() {
                format!(" · {}", t!("tray.sysproxy"))
            } else {
                String::new()
            }
        );
        if let Some(tray) = &mut self.tray {
            tray.sync(
                status.is_running(),
                status.is_busy(),
                s.mode,
                s.system_proxy,
                s.tun_enabled,
                &tooltip,
            );
        }
    }
}

fn sidebar_counts(engine: &Engine) -> (usize, usize) {
    let sub_count = engine.subscriptions().len();
    let custom_groups = engine.custom_rule_groups();
    let custom_count = engine
        .custom_rules_parsed()
        .iter()
        .filter(|r| {
            r.enabled
                && r.error.is_none()
                && r.group.as_deref().is_none_or(|gn| {
                    custom_groups
                        .iter()
                        .find(|g| g.name.eq_ignore_ascii_case(gn))
                        .is_none_or(|g| g.enabled)
                })
        })
        .count();
    let rule_count = engine.rule_providers().iter().filter(|p| p.enabled).count()
        + custom_count
        + engine
            .settings()
            .routing
            .rules
            .iter()
            .filter(|r| r.enabled)
            .count();

    (sub_count, rule_count)
}

fn should_refresh(
    page: Page,
    events: &[Event],
    elapsed: std::time::Duration,
    trend: &TrafficTrend,
) -> bool {
    (matches!(page, Page::Dashboard | Page::Rules | Page::Subscriptions) && elapsed.as_secs() >= 60)
        || events.iter().any(|event| match event {
            Event::Settings => true,
            // Keep collecting samples even when there is no visible change.
            Event::Traffic(t) => {
                page == Page::Dashboard && (t.up != 0 || t.down != 0 || trend.has_trace())
            }
            Event::Log => page == Page::Logs,
            Event::Proxies | Event::RuleProviders => {
                matches!(page, Page::Dashboard | Page::Proxies | Page::Rules)
            }
            Event::Delays => matches!(page, Page::Dashboard | Page::Proxies),
            Event::Subscriptions => {
                matches!(page, Page::Dashboard | Page::Proxies | Page::Subscriptions)
            }
            Event::Status => matches!(
                page,
                Page::Dashboard | Page::Proxies | Page::Connections | Page::Rules | Page::Settings
            ),
            Event::CoreInfo | Event::CoreDownload => {
                matches!(page, Page::Dashboard | Page::Proxies | Page::Settings)
            }
            Event::Notice(..) => page == Page::Subscriptions,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn tun_grant_has_only_one_prompt_until_closed() {
        let mut prompt = TunPrompt::default();
        let first = prompt.begin().unwrap();
        assert!(prompt.begin().is_none());
        drop(first);
        assert!(prompt.begin().is_some());
    }

    #[test]
    fn motion_preference_survives_restart_and_defaults_for_existing_settings() {
        use crate::preferences::DesktopSettings as Settings;
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.reduce_motion);
        settings.reduce_motion = true;
        let saved = serde_json::to_vec(&settings).unwrap();
        assert!(
            serde_json::from_slice::<Settings>(&saved)
                .unwrap()
                .reduce_motion
        );
    }

    #[test]
    fn trend_keeps_one_minute_and_peaks_per_direction() {
        let mut trend = TrafficTrend::default();
        // A burst that has already scrolled out must not hold the peak up.
        trend.push(Traffic {
            up: 9000,
            down: 9000,
        });
        for rate in 1..=TREND_SAMPLES as u64 {
            trend.push(Traffic {
                up: 100 - rate,
                down: rate * 2,
            });
        }
        assert_eq!(trend.samples.len(), TREND_SAMPLES);
        assert_eq!((trend.latest().up, trend.latest().down), (40, 120));
        assert_eq!((trend.peak().up, trend.peak().down), (99, 120));
        assert_eq!(trend.at(TREND_SAMPLES - 1).unwrap().down, 2);
        assert!(trend.at(TREND_SAMPLES).is_none());
    }

    #[test]
    fn disconnecting_mid_transfer_clears_the_last_speed() {
        let mut trend = TrafficTrend::default();
        trend.push(Traffic {
            up: 1024,
            down: 4 << 20,
        });
        trend.core_changed(true);
        assert_eq!(trend.latest().down, 4 << 20);
        trend.core_changed(false);
        assert_eq!((trend.latest().up, trend.latest().down), (0, 0));
        assert_eq!(trend.peak().down, 0);
        assert!(!trend.has_trace());
    }

    #[test]
    fn idle_dashboard_keeps_history_without_repainting_empty_samples() {
        let mut trend = TrafficTrend::default();
        let zero = Traffic::default();
        let idle = [Event::Traffic(zero)];
        let refresh = |t: &TrafficTrend| should_refresh(Page::Dashboard, &idle, Duration::ZERO, t);
        assert!(!refresh(&trend));
        assert!(should_refresh(
            Page::Dashboard,
            &idle,
            Duration::from_secs(60),
            &trend
        ));
        assert!(should_refresh(
            Page::Dashboard,
            &[Event::Traffic(zero), Event::Settings],
            Duration::ZERO,
            &trend
        ));
        trend.push(Traffic {
            up: 0,
            down: 80_000,
        });
        for _ in 0..TREND_SAMPLES {
            assert!(refresh(&trend));
            trend.push(zero);
        }
        assert!(!refresh(&trend));
    }

    #[test]
    fn telemetry_refreshes_only_its_consumer() {
        let trend = TrafficTrend::default();
        for page in Page::ALL {
            assert_eq!(
                should_refresh(page, &[Event::Log], Duration::ZERO, &trend),
                page == Page::Logs
            );
            assert_eq!(
                should_refresh(
                    page,
                    &[Event::Traffic(Traffic { up: 1, down: 0 })],
                    Duration::ZERO,
                    &trend
                ),
                page == Page::Dashboard
            );
            assert!(should_refresh(
                page,
                &[Event::Settings],
                Duration::ZERO,
                &trend
            ));
        }
    }

    #[test]
    fn legacy_font_settings_preserve_other_preferences() {
        use crate::preferences::{DesktopSettings as Settings, UiFont};
        let settings: Settings =
            serde_json::from_str(r#"{"ui_font":"google_sans","ui_scale":115}"#).unwrap();
        assert_eq!(settings.ui_font, UiFont::System);
        assert_eq!(settings.ui_scale, 115);
        assert_eq!(serde_json::to_value(settings).unwrap()["ui_font"], "system");
    }

    #[test]
    fn rules_coalesce_telemetry_but_refresh_data_and_relative_times() {
        let trend = TrafficTrend::default();
        let telemetry = [Event::Traffic(Traffic { up: 1, down: 0 }), Event::Log];
        assert!(!should_refresh(
            Page::Rules,
            &telemetry,
            Duration::ZERO,
            &trend
        ));
        assert!(should_refresh(
            Page::Rules,
            &telemetry,
            Duration::from_secs(60),
            &trend
        ));
        assert!(should_refresh(
            Page::Dashboard,
            &telemetry,
            Duration::ZERO,
            &trend
        ));
        for data in [
            Event::RuleProviders,
            Event::Settings,
            Event::Proxies,
            Event::Status,
        ] {
            assert!(should_refresh(
                Page::Rules,
                &[Event::Log, data],
                Duration::ZERO,
                &trend
            ));
        }
    }
}
