use boxpilot_core::CoreFailure;
use boxpilot_core::model::ProxyMode;
use boxpilot_core::{CoreDownloadState, CoreStatus};
use gpui_kit::AnimationExt as _;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, ElementId, Entity, FontWeight, Hsla, SharedString, SpringAnimation, Subscription,
    Window, div, relative,
};

use super::anim;
use super::layout::dp;
use super::widgets::*;
use crate::state::{AppState, Page};
use crate::t;

pub struct DashboardPage {
    state: Entity<AppState>,
    plot: TrafficPlot,
    _sub: Subscription,
}

impl DashboardPage {
    pub(super) fn new(plot: TrafficPlot, cx: &mut Context<Self>) -> Self {
        let state = AppState::global(cx);
        let _sub = cx.subscribe(&state, |_, _, changed: &Page, cx| {
            if *changed == Page::Dashboard {
                cx.notify();
            }
        });
        Self { state, plot, _sub }
    }

    fn current_node(&self, cx: &App) -> Option<String> {
        let groups = self.state.read(cx).engine.groups();
        let proxy = groups.iter().find(|g| g.name == "Proxy")?;
        let mut label = outbound_label(&proxy.now);
        if let Some(inner) = groups.iter().find(|g| g.name == proxy.now)
            && !inner.now.is_empty()
        {
            label = format!(
                "{} → {}",
                outbound_label(&inner.name),
                outbound_label(&inner.now)
            );
        }
        Some(label)
    }

    fn hero(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let engine = self.state.read(cx).engine.clone();
        let status = engine.status();
        let installed = engine.core_installed();
        let nodes = engine.total_nodes();
        let settings = engine.settings();
        let t = cx.theme();
        let (color, title) = match &status {
            CoreStatus::Running => (t.success, t!("status.connected")),
            CoreStatus::Starting => (t.warning, t!("status.connecting")),
            CoreStatus::Stopping => (t.warning, t!("status.disconnecting")),
            CoreStatus::Failed(_) => (t.danger, t!("status.failed")),
            CoreStatus::Stopped => (t.muted_foreground, t!("status.disconnected")),
        };
        let mode = mode_label(settings.mode);
        let detail = match &status {
            CoreStatus::Running => {
                let node = self.current_node(cx).unwrap_or_default();
                let via = if settings.tun_enabled {
                    "TUN".to_string()
                } else if settings.system_proxy {
                    t!("dash.via_sysproxy", settings.mixed_port)
                } else {
                    format!("127.0.0.1:{}", settings.mixed_port)
                };
                t!("dash.detail_running", mode, node, via)
            }
            _ if !installed => t!("dash.core_missing").to_string(),
            _ if nodes == 0 => t!("dash.no_nodes").to_string(),
            CoreStatus::Failed(_) => t!("dash.see_details").to_string(),
            _ => t!("dash.ready", nodes, mode),
        };

        let action = if !installed {
            let downloading = !matches!(
                engine.download_state(),
                CoreDownloadState::Idle
                    | CoreDownloadState::Failed(_)
                    | CoreDownloadState::UpToDate(_)
                    | CoreDownloadState::Available(_)
            );
            let engine = engine.clone();
            btn("hero-download")
                .primary()
                .large()
                .icon(extra_icon(Lucide::Download))
                .label(if downloading {
                    t!("btn.downloading")
                } else {
                    t!("btn.download_core")
                })
                .loading(downloading)
                .on_click(move |_, _, _| engine.install_core())
                .into_any_element()
        } else if nodes == 0 {
            let state = self.state.clone();
            btn("hero-add")
                .primary()
                .large()
                .icon(IconName::Plus)
                .label(t!("btn.add_subscription"))
                .on_click(move |_, _, cx| {
                    state.update(cx, |s, cx| s.set_page(Page::Subscriptions, cx))
                })
                .into_any_element()
        } else {
            let running = status.is_running();
            let engine_restart = engine.clone();
            let engine = engine.clone();
            let mut b = btn("hero-toggle")
                .large()
                .icon(extra_icon(Lucide::Power))
                .label(if running {
                    t!("btn.disconnect")
                } else {
                    t!("btn.connect")
                })
                .loading(status.is_busy())
                .disabled(status.is_busy())
                .on_click(move |_, _, _| {
                    if engine.status().is_running() {
                        engine.stop();
                    } else {
                        engine.start();
                    }
                });
            b = if running { b.secondary() } else { b.primary() };
            if running {
                // Restart without a disconnect/connect round trip (applies a stuck core or new files).
                h_flex()
                    .gap_2()
                    .child(hinted_button("hero-restart", t!("tip.restart_core"), |b| {
                        b.large()
                            .secondary()
                            .icon(IconName::RefreshCw)
                            .disabled(status.is_busy())
                            .on_click(move |_, _, _| engine_restart.restart())
                    }))
                    .child(b)
                    .into_any_element()
            } else {
                b.into_any_element()
            }
        };

        // The ring's colour eases between states on a critically damped spring.
        let ring = div()
            .size(dp(52.))
            .flex_none()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .with_spring(
                "hero-ring",
                SpringAnimation::new(anim::SMOOTH).to(1.0f32).from(0.0),
                move |d, p| {
                    let p = p.clamp(0.0, 1.0);
                    d.bg(color.opacity(0.15 * p))
                        .text_color(color.opacity(0.4 + 0.6 * p))
                },
            )
            .child(extra_icon(Lucide::ShieldCheck).size(dp(26.)));
        // Re-mount the ring when the status colour changes so the spring replays.
        let ring = div()
            .id(ElementId::from(SharedString::from(format!(
                "ring-{:?}",
                status_key(&status)
            ))))
            .child(ring);

        let mut c = card(cx).child(
            h_flex()
                .gap_4()
                .items_center()
                .flex_wrap()
                .child(ring)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(dp(200.))
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(t.muted_foreground)
                                .line_height(gpui_kit::relative(1.4))
                                .truncate()
                                .child(detail),
                        ),
                )
                .child(div().flex_none().child(action)),
        );
        if let CoreStatus::Failed(msg) = &status {
            let needs_admin = matches!(msg, CoreFailure::TunPermission);
            c = c.child(anim::enter(
                h_flex()
                    .gap_3()
                    .p_3()
                    .rounded(t.radius)
                    .bg(t.danger.opacity(0.08))
                    .border_1()
                    .border_color(t.danger.opacity(0.3))
                    .items_start()
                    .child(
                        div()
                            .flex_none()
                            .text_color(t.danger)
                            .child(IconName::CircleX),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(t.foreground)
                            .child(core_error_text(msg)),
                    )
                    .when(needs_admin, |d| {
                        d.child(
                            btn("admin")
                                .small()
                                .primary()
                                .label(if cfg!(windows) {
                                    t!("btn.restart_admin_short")
                                } else {
                                    t!("btn.grant_tun")
                                })
                                .on_click(|_, _, cx| super::toggle_tun(true, cx)),
                        )
                    }),
                "hero-error",
                0.0,
            ));
        }
        c
    }

    fn stat(
        icon: impl Into<gpui_kit::component::Icon>,
        label: &str,
        value: String,
        sub: String,
        color: Hsla,
        cx: &App,
    ) -> impl IntoElement {
        let t = cx.theme();
        card(cx)
            .flex_1()
            .min_w(dp(180.))
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .text_color(t.muted_foreground)
                    .child(
                        div()
                            .flex_none()
                            .text_color(color)
                            .child(icon.into().size(dp(15.))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .line_height(gpui_kit::relative(1.4))
                            .truncate()
                            .child(label.to_string()),
                    ),
            )
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(gpui_kit::relative(1.4))
                    .truncate()
                    .child(value),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .line_height(gpui_kit::relative(1.4))
                    .truncate()
                    .child(sub),
            )
    }

    fn chart(&self, cx: &App) -> impl IntoElement {
        let peak = self.state.read(cx).trend.peak();
        let (down, up) = (cx.theme().chart_1, cx.theme().chart_2);
        let t = cx.theme();
        card(cx)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(section_title(t!("chart.traffic"), cx))
                    .child(
                        h_flex()
                            .gap_4()
                            .items_center()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(dot(down))
                                    .child(t!("stat.download")),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(dot(up))
                                    .child(t!("stat.upload")),
                            )
                            .child(t!("chart.peak", fmt_speed(peak))),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(dp(120.))
                    .overflow_hidden()
                    .border_b_1()
                    .border_color(hairline(cx))
                    .child(self.plot.slot(&self.state.read(cx).trend)),
            )
    }

    fn controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let engine = self.state.read(cx).engine.clone();
        let s = engine.settings();
        let tun_ok = engine.tun_permitted();
        let (e1, e2, e3) = (engine.clone(), engine.clone(), engine.clone());
        let state_rules = self.state.clone();
        let rule_summary = if s.mode == ProxyMode::Rule {
            let label = match engine.active_rule_profile() {
                Some(boxpilot_core::rules::RuleProfile::Daily) => t!("profile.daily").to_string(),
                Some(boxpilot_core::rules::RuleProfile::MinimalBypassCn) => {
                    t!("profile.minimal").to_string()
                }
                Some(boxpilot_core::rules::RuleProfile::StreamingGaming) => {
                    t!("profile.streaming").to_string()
                }
                Some(boxpilot_core::rules::RuleProfile::DirectFirst) => {
                    t!("profile.direct_first").to_string()
                }
                None => {
                    let active = engine.rule_providers().iter().filter(|p| p.enabled).count()
                        + engine
                            .custom_rules_parsed()
                            .iter()
                            .filter(|r| r.enabled && r.error.is_none())
                            .count();
                    t!("dash.rules_custom", active)
                }
            };
            Some(label)
        } else {
            None
        };
        card(cx)
            .flex_1()
            .min_w(dp(340.))
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(section_title(t!("quick.title"), cx))
                    .when_some(rule_summary, |d, summary| {
                        d.child(
                            btn("dash-goto-rules")
                                .ghost()
                                .xsmall()
                                .label(t!("dash.manage_rules", summary))
                                .on_click(move |_, _, cx| {
                                    state_rules.update(cx, |s, cx| s.set_page(Page::Rules, cx))
                                }),
                        )
                    }),
            )
            .child(setting_row(
                t!("quick.mode"),
                Some(t!("quick.mode_desc")),
                segmented(
                    "mode",
                    &[
                        (t!("mode.rule"), ProxyMode::Rule),
                        (t!("mode.global"), ProxyMode::Global),
                        (t!("mode.direct"), ProxyMode::Direct),
                    ],
                    s.mode,
                    move |m, _, _| e1.set_mode(m),
                    cx,
                ),
                cx,
            ))
            .when(engine.is_isolated(), |d| {
                d.child(divider(cx)).child(
                    div()
                        .py_2()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(t!("route.isolated", s.mixed_port)),
                )
            })
            .when(!engine.is_isolated(), |d| {
                d.child(divider(cx))
                    .child(setting_row(
                        t!("quick.sysproxy"),
                        Some(t!("quick.sysproxy_desc")),
                        Toggle::new("sysproxy").checked(s.system_proxy).on_change(
                            move |v, _, _| {
                                let v = *v;
                                e2.update_settings(|s| s.system_proxy = v)
                            },
                        ),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        t!("quick.tun"),
                        Some(if tun_ok {
                            t!("quick.tun_desc")
                        } else if cfg!(windows) {
                            t!("quick.tun_desc_admin")
                        } else {
                            t!("quick.tun_desc_grant")
                        }),
                        Toggle::new("tun")
                            .checked(s.tun_enabled)
                            .on_change(|v, _, cx| super::toggle_tun(*v, cx)),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        t!("quick.lan"),
                        Some(t!("quick.lan_desc")),
                        Toggle::new("lan")
                            .checked(s.allow_lan)
                            .on_change(move |v, _, _| {
                                let v = *v;
                                e3.update_settings(|s| s.allow_lan = v)
                            }),
                        cx,
                    ))
            })
    }

    /// The node traffic actually leaves through, followed from Proxy through
    /// any groups, with the same quick tests as the Proxies page.
    fn now_using(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let engine = self.state.read(cx).engine.clone();
        let t = cx.theme();
        let groups = engine.groups();
        let mut path: Vec<String> = Vec::new();
        let mut now = groups
            .iter()
            .find(|g| g.name == "Proxy")
            .map(|g| g.now.clone())
            .unwrap_or_default();
        while let Some(g) = groups.iter().find(|g| g.name == now && !g.now.is_empty()) {
            if path.len() > 4 {
                break;
            }
            path.push(outbound_label(&g.name));
            now = g.now.clone();
        }
        let protocol = groups
            .iter()
            .flat_map(|g| g.members.iter())
            .find(|m| m.name == now)
            .map(|m| m.protocol.to_uppercase())
            .unwrap_or_default();
        let state = self.state.clone();
        let header = h_flex()
            .justify_between()
            .items_center()
            .gap_2()
            .child(section_title(t!("dash.now_using"), cx))
            .child(
                btn("dash-change-node")
                    .small()
                    .ghost()
                    .icon(extra_icon(Lucide::Earth))
                    .label(t!("btn.change_node"))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |s, cx| s.set_page(Page::Proxies, cx))
                    }),
            );
        let card = card(cx).gap_2().child(header);
        if !engine.status().is_running() || now.is_empty() {
            return card.child(
                div()
                    .text_sm()
                    .text_color(t.muted_foreground)
                    .child(t!("status.disconnected")),
            );
        }
        let latency = match engine.delay(&now) {
            _ if engine.is_testing(&now) => Metric::Testing,
            None => Metric::Untested,
            Some(None) => Metric::Failed,
            Some(Some(d)) => Metric::Ms(d),
        };
        let real = match engine.real_delay(&now) {
            _ if engine.is_real_testing(&now) || engine.is_speed_testing(&now) => Metric::Testing,
            None => Metric::Untested,
            Some(None) => Metric::Failed,
            Some(Some(d)) => Metric::Ms(d),
        };
        let speed = match engine.speed(&now) {
            _ if engine.is_speed_testing(&now) => Metric::Testing,
            None => Metric::Untested,
            Some(r) => r.bytes_per_sec.map_or(Metric::Failed, Metric::Speed),
        };
        let (e1, e2, e3) = (engine.clone(), engine.clone(), engine.clone());
        let (n1, n2, n3) = (now.clone(), now.clone(), now.clone());
        let route = if protocol.is_empty() {
            path.join(" → ")
        } else {
            format!("{} · {protocol}", path.join(" → "))
        };
        card.child(
            h_flex()
                .gap_2()
                .items_center()
                .min_w_0()
                .when_some(engine.country(&now), |d, c| {
                    d.child(country_badge(&c, "dash-cc".into(), cx))
                })
                .child(
                    div()
                        .min_w_0()
                        .line_height(gpui_kit::relative(1.4))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(outbound_label(&now)),
                ),
        )
        .when(!route.is_empty(), |d| {
            d.child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .line_height(gpui_kit::relative(1.4))
                    .truncate()
                    .child(route),
            )
        })
        .when(now != "direct", |d| {
            d.child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(metric_chip(
                        "dash-lat".into(),
                        Lucide::Zap,
                        latency,
                        t!("tip.chip_latency"),
                        cx,
                        move |_, _| e1.test_delays(vec![n1.clone()]),
                    ))
                    .child(metric_chip(
                        "dash-real".into(),
                        Lucide::Activity,
                        real,
                        t!("tip.chip_real"),
                        cx,
                        move |_, _| e2.test_real_latency(vec![n2.clone()]),
                    ))
                    .child(metric_chip(
                        "dash-spd".into(),
                        Lucide::Gauge,
                        speed,
                        t!("tip.speed_one"),
                        cx,
                        move |_, _| e3.speed_test(vec![n3.clone()]),
                    )),
            )
        })
    }

    fn subscriptions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let engine = self.state.read(cx).engine.clone();
        let subs = engine.subscriptions();
        let t = cx.theme();
        let updating = engine.any_updating();
        let e = engine.clone();
        let state = self.state.clone();
        card(cx)
            .flex_1()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(section_title(t!("nav.subscriptions"), cx))
                    .child(
                        btn("dash-update-all")
                            .small()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .label(t!("btn.update_all"))
                            .loading(updating)
                            .disabled(subs.is_empty())
                            .on_click(move |_, _, _| e.update_all()),
                    ),
            )
            .when(subs.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(t.muted_foreground)
                        .child(t!("subs.none_yet")),
                )
            })
            .children(subs.iter().take(5).enumerate().map(|(i, sub)| {
                let usage = sub.info.as_ref().filter(|x| x.total > 0).map(|x| {
                    (
                        x.used() as f32 / x.total as f32 * 100.0,
                        format!("{} / {}", fmt_bytes(x.used()), fmt_bytes(x.total)),
                    )
                });
                let updated = sub
                    .last_update
                    .map(fmt_ago)
                    .unwrap_or_else(|| t!("subs.never_updated").to_string());
                let error = sub.last_error.is_some();
                let dot_c = if !sub.enabled {
                    t.muted_foreground
                } else if error {
                    t.danger
                } else {
                    t.success
                };
                v_flex()
                    .gap_1()
                    .py_1()
                    .child(
                        h_flex()
                            .justify_between()
                            .gap_2()
                            .child(
                                h_flex()
                                    .flex_1()
                                    .gap_2()
                                    .items_center()
                                    .min_w_0()
                                    .child(dot(dot_c))
                                    .child(
                                        div()
                                            .text_sm()
                                            .min_w_0()
                                            .line_height(gpui_kit::relative(1.4))
                                            .truncate()
                                            .child(sub.name.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.muted_foreground)
                                    .flex_shrink_0()
                                    .max_w(relative(0.6))
                                    .line_height(gpui_kit::relative(1.4))
                                    .truncate()
                                    .child(t!("subs.nodes_updated", sub.node_count, updated)),
                            ),
                    )
                    .when_some(usage, |d, (pct, text)| {
                        let bar_c = if pct > 90.0 { t.danger } else { t.primary };
                        d.child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().flex_1().child(progress_bar(
                                    ("dash-usage", i),
                                    pct,
                                    bar_c,
                                    cx,
                                )))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_xs()
                                        .text_color(t.muted_foreground)
                                        .child(text),
                                ),
                        )
                    })
            }))
            .when(subs.len() > 5, |d| {
                d.child(
                    btn("dash-more")
                        .small()
                        .ghost()
                        .label(t!("btn.view_all", subs.len()))
                        .on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| s.set_page(Page::Subscriptions, cx))
                        }),
                )
            })
    }
}

/// Only the scrolling curves move between samples. Keep their measured bounds
/// and clip with the dashboard, but paint them outside the cached viewport.
#[derive(Clone, Default)]
pub(super) struct TrafficPlot {
    wake_pending: std::rc::Rc<std::cell::Cell<bool>>,
    slot: std::rc::Rc<std::cell::Cell<Option<PlotSlot>>>,
    data: std::rc::Rc<std::cell::RefCell<PlotData>>,
}

#[derive(Clone, Copy)]
struct PlotSlot {
    bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
    clip: gpui_kit::ContentMask<gpui_kit::Pixels>,
}

#[derive(Default)]
struct PlotData {
    updated: Option<std::time::Instant>,
    count: usize,
    wave: Vec<WavePoint>,
    previous: f32,
    ceiling: f32,
    amplitude: f32,
}

impl PlotData {
    fn update(&mut self, trend: &crate::state::TrafficTrend) {
        if self.updated == trend.updated && self.count == trend.samples.len() {
            return;
        }
        self.count = trend.samples.len();
        self.updated = trend.updated;
        let samples: Vec<_> = trend
            .samples
            .iter()
            .map(|s| [s.down as f32, s.up as f32])
            .collect();
        self.wave = wave_points(&samples);
        self.previous = wave_ceiling(&self.wave[..self.wave.len().saturating_sub(SUBDIVISIONS)]);
        self.ceiling = wave_ceiling(&self.wave);
        self.amplitude = trace_amplitude(&samples);
    }

    fn motion_is_visible(&self, physical_height: f32) -> bool {
        // Below half a physical pixel, only repaint on the next sample.
        self.amplitude > 0. && self.amplitude * physical_height >= self.ceiling * 0.5
    }
}

fn trace_amplitude(samples: &[[f32; 2]]) -> f32 {
    // Once traffic stops, let the last segment settle. Old peaks continue
    // to scroll out once per sample rather than requesting a minute of frames.
    if samples.len() < 2 || samples.iter().rev().take(2).all(|s| *s == [0., 0.]) {
        return 0.;
    }
    // A partial trace has a moving leading edge. A full, flat trace does
    // not move, even when upload and download have different steady rates.
    let mut low = if samples.len() <= crate::state::TREND_SAMPLES {
        [0., 0.]
    } else {
        samples[0]
    };
    let mut high = samples[0];
    for point in samples {
        for i in 0..2 {
            low[i] = low[i].min(point[i]);
            high[i] = high[i].max(point[i]);
        }
    }
    (high[0] - low[0]).max(high[1] - low[1])
}

impl TrafficPlot {
    fn slot(&self, trend: &crate::state::TrafficTrend) -> impl IntoElement + use<> {
        self.data.borrow_mut().update(trend);
        let slot = self.slot.clone();
        gpui_kit::canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let clip = window
                    .content_mask()
                    .intersect(&gpui_kit::ContentMask { bounds });
                slot.set((!clip.bounds.is_empty()).then_some(PlotSlot { bounds, clip }));
            },
        )
        .size_full()
    }

    pub(super) fn overlay(&self, cx: &App) -> impl IntoElement + use<> {
        let slot = self.slot.clone();
        let data = self.data.clone();
        let wake_pending = self.wake_pending.clone();
        let t = cx.theme();
        let (down, up) = (t.chart_1, t.chart_2);
        gpui_kit::canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                let Some(PlotSlot { bounds, clip }) = slot.get() else {
                    return;
                };
                let data = data.borrow();
                if data.count < 2 {
                    return;
                }
                let pad = dp(2.);
                let graph_height = bounds.size.height - pad * 2.;
                let animate = !cx.reduce_motion()
                    && window.is_window_active()
                    && window.is_visible()
                    && data.motion_is_visible(graph_height.as_f32() * window.scale_factor());
                let phase = if animate {
                    data.updated
                        .map_or(1., |at| at.elapsed().as_secs_f32().min(1.))
                } else {
                    1.
                };
                let step = bounds.size.width / (crate::state::TREND_SAMPLES - 1) as f32;
                let start = bounds.right() - step * (data.count as f32 - 2. + phase);
                let scale = data.previous * (1. - phase) + data.ceiling * phase;
                let height = graph_height / scale;
                window.with_content_mask(Some(clip), |window| {
                    for (channel, color) in [(1, up), (0, down)] {
                        paint_wave(
                            &data.wave,
                            channel,
                            color,
                            gpui_kit::point(start, bounds.bottom() - pad),
                            step,
                            height,
                            window,
                        );
                    }
                });
                if phase < 1. && !wake_pending.replace(true) {
                    let due = std::time::Instant::now()
                        + plot_interval(step.as_f32() * window.scale_factor());
                    let owner = window.current_view();
                    wake_plot(window, owner, wake_pending, due);
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

// The plot moves one sample width per second. Aim for about two frames
// per physical pixel. Allow a little headroom for vsync and scheduling jitter.
// Input and other animations still draw the curve at their native cadence.
fn plot_interval(pixels_per_sample: f32) -> std::time::Duration {
    let hz = (pixels_per_sample * 2.).clamp(30., 60.);
    // At 165 Hz, a 24 px step is normally presented every 3–4 ticks.
    // The callback runs before drawing, while the deadline starts after it.
    const VSYNC_HEADROOM: f32 = 0.84;
    std::time::Duration::from_secs_f32(VSYNC_HEADROOM / hz)
}

// Reuse GPUI's frame source, but only request a draw when the curve is due.
// Keep one pending wake even if other views redraw the window in between.
fn wake_plot(
    window: &Window,
    owner: gpui_kit::EntityId,
    pending: std::rc::Rc<std::cell::Cell<bool>>,
    due: std::time::Instant,
) {
    window.on_next_frame(move |window, cx| {
        if !window.is_visible()
            || !window.is_window_active()
            || cx.reduce_motion()
            || AppState::global(cx).read(cx).page != Page::Dashboard
        {
            pending.set(false);
        } else if std::time::Instant::now() >= due {
            pending.set(false);
            cx.notify(owner);
        } else {
            wake_plot(window, owner, pending, due);
        }
    });
}

type WavePoint = (f32, [f32; 2]);
const SUBDIVISIONS: usize = 12;

fn wave_ceiling(wave: &[WavePoint]) -> f32 {
    wave.iter()
        .rev()
        .take(crate::state::TREND_SAMPLES * SUBDIVISIONS + 1)
        .fold(64. * 1024., |max: f32, (_, y)| max.max(y[0]).max(y[1]))
        * 1.15
}

/// A short binomial filter followed by a uniform cubic B-spline. Each span
/// depends only on samples already received, so new data cannot reshape an
/// existing wave. The trend lags by two ticks; all numeric readings stay raw.
fn wave_points(samples: &[[f32; 2]]) -> Vec<WavePoint> {
    let Some(&start) = samples.first() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(1 + SUBDIVISIONS * (samples.len() - 1));
    out.push((0., start));
    let mut controls = [start; 4];
    for i in 1..samples.len() {
        controls.rotate_left(1);
        controls[3] = [0, 1].map(|c| {
            (samples[i.saturating_sub(2)][c] + 2. * samples[i - 1][c] + samples[i][c]) * 0.25
        });
        let [a, b, c, d] = controls;
        for k in 1..=SUBDIVISIONS {
            let t = k as f32 / SUBDIVISIONS as f32;
            let u = 1. - t;
            let x = (i - 1) as f32 + t;
            let value = [0, 1].map(|ch| {
                (u * u * u * a[ch]
                    + (4. - 6. * t * t + 3. * t * t * t) * b[ch]
                    + (4. - 6. * u * u + 3. * u * u * u) * c[ch]
                    + t * t * t * d[ch])
                    / 6.
            });
            out.push((x, value));
        }
    }
    out
}

fn paint_wave(
    run: &[WavePoint],
    channel: usize,
    color: Hsla,
    origin: gpui_kit::Point<gpui_kit::Pixels>,
    step: gpui_kit::Pixels,
    height: gpui_kit::Pixels,
    window: &mut Window,
) {
    use gpui_kit::{PathBuilder, point};
    let (start, floor) = (origin.x, origin.y);
    let mut fill = PathBuilder::fill();
    let mut edge = PathBuilder::stroke(dp(1.8));
    fill.move_to(point(start + step * run[0].0, floor));
    for (i, &(x, y)) in run.iter().enumerate() {
        let pos = point(start + step * x, floor - height * y[channel]);
        fill.line_to(pos);
        if i == 0 {
            edge.move_to(pos)
        } else {
            edge.line_to(pos)
        }
    }
    fill.line_to(point(start + step * run.last().unwrap().0, floor));
    fill.close();
    if let Ok(area) = fill.build() {
        window.paint_path(area, color.opacity(0.24));
    }
    if let Ok(line) = edge.build() {
        window.paint_path(line, color);
    }
}

#[cfg(test)]
mod wave_tests {
    use super::*;

    #[test]
    fn high_refresh_displays_only_pace_the_autonomous_chart() {
        use std::time::Duration;
        // Typical 150% scaled window. Only the chart wake-up is delayed;
        // the native input loop receives every display tick.
        let interval = plot_interval(24.);
        let step = Duration::from_secs_f64(1. / 165.);
        assert!(step * 3 >= interval && step * 2 < interval);
        for refresh in [60, 90, 120, 144, 165, 240] {
            let period = Duration::from_secs_f64(1. / refresh as f64);
            let mut elapsed = Duration::ZERO;
            let mut draws = 0;
            for _ in 0..refresh {
                elapsed += period;
                if elapsed >= interval {
                    elapsed = Duration::ZERO;
                    draws += 1;
                }
            }
            assert!(
                (30..=60).contains(&draws),
                "unexpected cadence at {refresh} Hz: {draws}"
            );
        }
        assert_eq!(plot_interval(10.), plot_interval(15.));
        assert_eq!(plot_interval(100.), plot_interval(30.));
        assert!(plot_interval(30.) < interval && interval < plot_interval(15.));
    }

    #[test]
    fn animation_stops_for_flat_history_and_after_the_last_segment() {
        let moving = [0., 1024.];
        let zero = [0., 0.];
        assert_eq!(trace_amplitude(&[]), 0.);
        assert_eq!(trace_amplitude(&[moving]), 0.);
        assert_eq!(trace_amplitude(&[zero, zero]), 0.);
        assert_eq!(trace_amplitude(&[moving, moving]), 1024.);
        assert_eq!(trace_amplitude(&[moving, zero]), 1024.);
        assert_eq!(trace_amplitude(&[moving, zero, zero]), 0.);
        assert_eq!(trace_amplitude(&[moving, zero, zero, moving]), 1024.);

        let mut steady = [[100_000., 30_000.]; crate::state::TREND_SAMPLES + 1];
        assert_eq!(trace_amplitude(&steady), 0.);
        steady[1][0] += 80.;
        let plot = PlotData {
            amplitude: trace_amplitude(&steady),
            ceiling: 115_000.,
            ..Default::default()
        };
        assert!(!plot.motion_is_visible(180.));
        assert!(plot.motion_is_visible(800.));
    }

    #[test]
    fn burst_is_rounded_without_overshoot_or_channel_bleed() {
        let mut samples = [[0., 0.5]; 12];
        samples[3][0] = 1.;
        let points = wave_points(&samples);
        assert!(
            points
                .iter()
                .all(|(_, y)| (0.0..0.5).contains(&y[0]) && (y[1] - 0.5).abs() < 1e-6)
        );
        assert!(points[5 * SUBDIVISIONS].1[0] > 0.4);
        assert_eq!(points.last().unwrap().1[0], 0.);
        let sum: f32 = points.iter().step_by(SUBDIVISIONS).map(|p| p.1[0]).sum();
        assert!((sum - 1.).abs() < 1e-6);
    }

    #[test]
    fn appending_and_rolling_preserve_visible_history_and_scale() {
        let samples: Vec<_> = (0..67)
            .map(|i| [((i * 29) % 13) as f32 * 1e5, i as f32])
            .collect();
        let before = wave_points(&samples[..66]);
        let after = wave_points(&samples[1..]);
        let old = &after[..after.len() - SUBDIVISIONS];
        assert_eq!(wave_ceiling(&before), wave_ceiling(old));
        for i in 4 * SUBDIVISIONS..old.len() {
            assert_eq!(before[i + SUBDIVISIONS].1, old[i].1);
        }
    }
}

fn status_key(s: &CoreStatus) -> u8 {
    match s {
        CoreStatus::Stopped => 0,
        CoreStatus::Starting => 1,
        CoreStatus::Running => 2,
        CoreStatus::Stopping => 3,
        CoreStatus::Failed(_) => 4,
    }
}

impl Render for DashboardPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let engine = st.engine.clone();
        let last = st.traffic;
        let (sup, sdown) = (st.session_up, st.session_down);
        let t = cx.theme();
        let (c_up, c_down, c_total, c_nodes) = (t.chart_2, t.chart_1, t.info, t.success);
        let subs = engine.subscriptions().len();
        page(t!("nav.dashboard"), None, vec![], cx)
            .child(self.hero(cx))
            .child(
                h_flex()
                    .gap_4()
                    .flex_wrap()
                    .child(Self::stat(
                        IconName::ArrowUp,
                        t!("stat.upload"),
                        fmt_speed(last.up),
                        t!("stat.current").into(),
                        c_up,
                        cx,
                    ))
                    .child(Self::stat(
                        IconName::ArrowDown,
                        t!("stat.download"),
                        fmt_speed(last.down),
                        t!("stat.current").into(),
                        c_down,
                        cx,
                    ))
                    .child(Self::stat(
                        extra_icon(Lucide::ArrowDownUp),
                        t!("stat.session"),
                        fmt_bytes(sup + sdown),
                        format!("↑ {}  ↓ {}", fmt_bytes(sup), fmt_bytes(sdown)),
                        c_total,
                        cx,
                    ))
                    .child(Self::stat(
                        extra_icon(Lucide::Earth),
                        t!("stat.nodes"),
                        engine.total_nodes().to_string(),
                        t!("stat.from_subs", subs),
                        c_nodes,
                        cx,
                    )),
            )
            .child(self.chart(cx))
            .child(
                // Columns share the row height, so neither leaves a hole.
                h_flex()
                    .gap_4()
                    .flex_wrap()
                    .items_stretch()
                    .child(self.controls(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(dp(340.))
                            .gap_4()
                            .child(self.now_using(cx))
                            .child(self.subscriptions(cx)),
                    ),
            )
    }
}
