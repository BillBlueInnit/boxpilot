use boxpilot_core::CoreFailure;
use boxpilot_core::clash_api::Traffic;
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
    AnyElement, App, Context, ElementId, Entity, FontWeight, Hsla, SharedString, SpringAnimation,
    Subscription, Window, div, relative,
};

use super::anim;
use super::layout::dp;
use super::widgets::*;
use crate::state::{AppState, Page, TREND_SAMPLES};
use crate::t;

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Down,
    Up,
}

impl Direction {
    fn of(self, traffic: Traffic) -> u64 {
        match self {
            Self::Down => traffic.down,
            Self::Up => traffic.up,
        }
    }
}

pub struct DashboardPage {
    state: Entity<AppState>,
    /// The bar under the pointer, counted in seconds from now.
    hovered: Option<(Direction, usize)>,
    _sub: Subscription,
}

impl DashboardPage {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let state = AppState::global(cx);
        let _sub = cx.subscribe(&state, |_, _, changed: &Page, cx| {
            if *changed == Page::Dashboard {
                cx.notify();
            }
        });
        Self {
            state,
            hovered: None,
            _sub,
        }
    }

    /// The node traffic actually leaves through and the groups on the way
    /// there, followed from Proxy.
    fn exit(&self, cx: &App) -> Option<(Vec<String>, String)> {
        let groups = self.state.read(cx).engine.groups();
        let mut now = groups.iter().find(|g| g.name == "Proxy")?.now.clone();
        let mut path = Vec::new();
        while let Some(g) = groups.iter().find(|g| g.name == now && !g.now.is_empty()) {
            if path.len() > 4 {
                break;
            }
            path.push(outbound_label(&g.name));
            now = g.now.clone();
        }
        (!now.is_empty()).then_some((path, now))
    }

    /// The quick tests of the Proxies page for the node in use.
    fn node_tests(&self, node: &str, cx: &App) -> impl IntoElement + use<> {
        let engine = self.state.read(cx).engine.clone();
        let latency = match engine.delay(node) {
            _ if engine.is_testing(node) => Metric::Testing,
            None => Metric::Untested,
            Some(None) => Metric::Failed,
            Some(Some(d)) => Metric::Ms(d),
        };
        let real = match engine.real_delay(node) {
            _ if engine.is_real_testing(node) || engine.is_speed_testing(node) => Metric::Testing,
            None => Metric::Untested,
            Some(None) => Metric::Failed,
            Some(Some(d)) => Metric::Ms(d),
        };
        let speed = match engine.speed(node) {
            _ if engine.is_speed_testing(node) => Metric::Testing,
            None => Metric::Untested,
            Some(r) => r.bytes_per_sec.map_or(Metric::Failed, Metric::Speed),
        };
        let (e1, e2, e3) = (engine.clone(), engine.clone(), engine);
        let (n1, n2, n3) = (node.to_string(), node.to_string(), node.to_string());
        h_flex()
            .flex_none()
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
            ))
    }

    fn hero(&self, fit: Fit, cx: &mut Context<Self>) -> impl IntoElement {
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
        let exit = status.is_running().then(|| self.exit(cx)).flatten();
        let detail = match &status {
            CoreStatus::Running => {
                let node = exit.as_ref().map_or_else(String::new, |(path, node)| {
                    let mut steps = path.clone();
                    steps.push(outbound_label(node));
                    steps.join(" → ")
                });
                let via = if settings.tun_enabled {
                    "TUN".to_string()
                } else if settings.system_proxy {
                    t!("dash.via_sysproxy", settings.mixed_port)
                } else {
                    format!("127.0.0.1:{}", settings.mixed_port)
                };
                // The core reports its groups a moment after it is running.
                t!("dash.detail_running", mode, node, via)
                    .trim_start_matches(" · ")
                    .to_string()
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
                        b.secondary()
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
            .size(dp(if fit.compact { 40. } else { 48. }))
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
            .child(extra_icon(Lucide::ShieldCheck).size(dp(if fit.compact { 21. } else { 24. })));
        // Re-mount the ring when the status colour changes so the spring replays.
        let ring = div()
            .id(ElementId::from(SharedString::from(format!(
                "ring-{:?}",
                status_key(&status)
            ))))
            .child(ring);

        let country = exit
            .as_ref()
            .and_then(|(_, node)| engine.country(node))
            .map(|c| country_badge(&c, "dash-cc".into(), cx));
        let tests = exit
            .as_ref()
            .filter(|(_, node)| node != "direct")
            .map(|(_, node)| self.node_tests(node, cx));
        let state = self.state.clone();
        let mut c = fit.card(cx).child(
            h_flex()
                .gap(fit.gap())
                .items_center()
                .flex_wrap()
                .child(ring)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(dp(200.))
                        .child(
                            div()
                                .when(!fit.compact, |d| d.text_lg())
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(relative(1.4))
                                .child(title),
                        )
                        .child(
                            h_flex()
                                .min_w_0()
                                .gap_1p5()
                                .items_center()
                                .children(country)
                                .child(
                                    div()
                                        .min_w_0()
                                        .text_sm()
                                        .text_color(t.muted_foreground)
                                        .line_height(relative(1.4))
                                        .truncate()
                                        .child(detail),
                                ),
                        ),
                )
                .children(tests)
                .child(
                    h_flex()
                        .flex_none()
                        .gap_2()
                        .items_center()
                        .when(exit.is_some(), |d| {
                            d.child(
                                btn("dash-change-node")
                                    .ghost()
                                    .label(t!("btn.change_node"))
                                    .on_click(move |_, _, cx| {
                                        state.update(cx, |s, cx| s.set_page(Page::Proxies, cx))
                                    }),
                            )
                        })
                        .child(action),
                ),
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

    /// One line with the reading and, below it, a graphic or a detail.
    fn tile(
        icon: impl Into<gpui_kit::component::Icon>,
        color: Hsla,
        label: String,
        note: Option<String>,
        value: String,
        foot: AnyElement,
        fit: Fit,
        cx: &App,
    ) -> AnyElement {
        let t = cx.theme();
        fit.card(cx)
            .flex_1()
            .min_w(dp(210.))
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_none()
                            .text_color(color)
                            .child(icon.into().size(dp(15.))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_sm()
                            .text_color(t.muted_foreground)
                            .line_height(relative(1.4))
                            .child(label),
                    )
                    .when_some(note, |d, note| d.child(Self::fine_print(note, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xl()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(relative(1.4))
                            .truncate()
                            .child(value),
                    ),
            )
            .child(foot)
            .into_any_element()
    }

    fn fine_print(text: String, cx: &App) -> gpui_kit::Div {
        div()
            .min_w_0()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .line_height(relative(1.4))
            .truncate()
            .child(text)
    }

    /// The current speed over its last minute, or the speed and its peak when
    /// the chart is turned off. Pointing at a bar reads that second instead.
    fn speed_tile(
        &self,
        direction: Direction,
        chart: bool,
        fit: Fit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let trend = &self.state.read(cx).trend;
        let hovered = self
            .hovered
            .filter(|(d, _)| chart && *d == direction)
            .and_then(|(_, age)| Some((age, trend.at(age)?)));
        let (seconds, sample) = hovered.unwrap_or((0, trend.latest()));
        let highest = direction.of(trend.peak());
        let peak = t!("chart.peak", fmt_speed(highest));
        let t = cx.theme();
        let (icon, color, name) = match direction {
            Direction::Down => (IconName::ArrowDown, t.chart_1, t!("stat.download")),
            Direction::Up => (IconName::ArrowUp, t.chart_2, t!("stat.upload")),
        };
        let label = if seconds == 0 {
            name.to_string()
        } else {
            t!("time.ago", fmt_span(seconds as i64))
        };
        let (note, foot) = if chart {
            let bars = self.bars(direction, hovered.map(|(age, _)| age), color, fit, cx);
            (
                (highest > 0 && note_fits(name, fit.content)).then_some(peak),
                bars.into_any_element(),
            )
        } else {
            (None, Self::fine_print(peak, cx).into_any_element())
        };
        let value = fmt_speed(direction.of(sample));
        Self::tile(icon, color, label, note, value, foot, fit, cx)
    }

    /// The total since BoxPilot started and how it splits by direction.
    fn session_tile(&self, chart: bool, fit: Fit, cx: &App) -> AnyElement {
        let st = self.state.read(cx);
        let (down, up) = (st.session_down, st.session_up);
        let t = cx.theme();
        let (down_text, up_text) = (
            format!("↓ {}", fmt_bytes(down)),
            format!("↑ {}", fmt_bytes(up)),
        );
        let foot = if chart {
            let part = |share: f32, color: Hsla| {
                div()
                    .h_full()
                    .flex_basis(relative(share))
                    .flex_shrink_1()
                    .rounded_full()
                    .bg(color)
            };
            let total = down + up;
            v_flex()
                .h(dp(fit.bars()))
                .justify_end()
                .gap(dp(5.))
                .child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .child(Self::fine_print(down_text, cx))
                        .child(Self::fine_print(up_text, cx)),
                )
                .child(h_flex().h(dp(4.)).gap(dp(2.)).map(|d| {
                    if total == 0 {
                        d.child(part(1., t.muted_foreground.opacity(0.22)))
                    } else {
                        // Both ends stay visible, however lopsided the split.
                        let share = (down as f32 / total as f32).clamp(0.02, 0.98);
                        d.child(part(share, t.chart_1))
                            .child(part(1. - share, t.chart_2))
                    }
                }))
                .into_any_element()
        } else {
            Self::fine_print(format!("{down_text}  {up_text}"), cx).into_any_element()
        };
        Self::tile(
            extra_icon(Lucide::ArrowDownUp),
            t.muted_foreground,
            t!("stat.session").to_string(),
            None,
            fmt_bytes(down + up),
            foot,
            fit,
            cx,
        )
    }

    /// One bar per second, the newest on the right. It redraws with the
    /// figures, once per sample, and needs no frames of its own.
    fn bars(
        &self,
        direction: Direction,
        hovered: Option<usize>,
        color: Hsla,
        fit: Fit,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let trend = &self.state.read(cx).trend;
        let ceiling = bar_ceiling(direction.of(trend.peak()));
        let speeds: Vec<Option<u64>> = (0..TREND_SAMPLES)
            .map(|age| trend.at(age).map(|s| direction.of(s)))
            .collect();
        let known = speeds.iter().flatten().count();
        let idle = cx.theme().muted_foreground.opacity(0.22);
        let page = cx.entity();
        gpui_kit::canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui_kit::HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                // Whole device pixels keep every bar and gap crisp at any scale.
                let scale = window.scale_factor();
                let snap = |v: gpui_kit::Pixels| (v.as_f32() * scale).round();
                let (left, floor) = (snap(bounds.left()), snap(bounds.bottom()));
                let (width, height) = (snap(bounds.size.width), snap(bounds.size.height));
                let gap = snap(dp(1.)).max(1.);
                let stub = snap(dp(2.)).max(1.);
                let radius = dp(1.);
                for (age, speed) in speeds.iter().enumerate() {
                    let (start, end) = bar_span(TREND_SAMPLES - 1 - age, width, gap);
                    let speed = speed.unwrap_or(0);
                    let tall = (speed as f32 / ceiling as f32 * height).round().max(stub);
                    let fill = if hovered == Some(age) {
                        color
                    } else if speed == 0 {
                        idle
                    } else if age == 0 && hovered.is_none() {
                        color
                    } else {
                        color.opacity(0.7)
                    };
                    let px = |v: f32| gpui_kit::px(v / scale);
                    window.paint_quad(
                        gpui_kit::fill(
                            gpui_kit::Bounds::new(
                                gpui_kit::point(px(left + start), px(floor - tall)),
                                gpui_kit::size(px(end - start), px(tall)),
                            ),
                            fill,
                        )
                        .corner_radii(gpui_kit::Corners {
                            top_left: radius,
                            top_right: radius,
                            ..Default::default()
                        }),
                    );
                }

                let point_at = move |age: Option<usize>, cx: &mut App| {
                    page.update(cx, |page, cx| {
                        let next = match age {
                            Some(age) => Some((direction, age)),
                            // Leaving one chart must not clear the other.
                            None => page.hovered.filter(|(d, _)| *d != direction),
                        };
                        if page.hovered != next {
                            page.hovered = next;
                            cx.notify();
                        }
                    })
                };
                let leave = point_at.clone();
                window.on_mouse_event(move |e: &gpui_kit::MouseMoveEvent, phase, window, cx| {
                    if phase == gpui_kit::DispatchPhase::Bubble {
                        let x = (e.position.x - bounds.left()) / bounds.size.width;
                        let age = hitbox.is_hovered(window).then(|| bar_age(x));
                        point_at(age.filter(|age| *age < known), cx);
                    }
                });
                window.on_mouse_event(move |_: &gpui_kit::MouseExitEvent, _, _, cx| {
                    leave(None, cx);
                });
            },
        )
        .w_full()
        .h(dp(fit.bars()))
    }

    fn controls(&self, fit: Fit, cx: &mut Context<Self>) -> impl IntoElement {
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
        let modes = [
            (t!("mode.rule"), ProxyMode::Rule),
            (t!("mode.global"), ProxyMode::Global),
            (t!("mode.direct"), ProxyMode::Direct),
        ];
        let rows = v_flex()
            .flex_1()
            .justify_between()
            .child(line_row(
                "quick-mode",
                // Wide translations need the whole row for the three modes.
                if text_width(t!("quick.mode")) + 12. + segmented_width(&modes.map(|(l, _)| l))
                    <= (fit.content - 16.) / 2. - 34.
                {
                    t!("quick.mode")
                } else {
                    ""
                },
                t!("quick.mode_desc"),
                segmented("mode", &modes, s.mode, move |m, _, _| e1.set_mode(m), cx),
            ))
            .when(engine.is_isolated(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .line_height(relative(1.4))
                        .text_color(cx.theme().muted_foreground)
                        .child(t!("route.isolated", s.mixed_port)),
                )
            })
            .when(!engine.is_isolated(), |d| {
                d.child(quick_row(
                    fit,
                    "quick-sysproxy",
                    t!("quick.sysproxy"),
                    t!("quick.sysproxy_desc"),
                    Toggle::new("sysproxy")
                        .checked(s.system_proxy)
                        .on_change(move |v, _, _| {
                            let v = *v;
                            e2.update_settings(|s| s.system_proxy = v)
                        }),
                    cx,
                ))
                .child(quick_row(
                    fit,
                    "quick-tun",
                    t!("quick.tun"),
                    if tun_ok {
                        t!("quick.tun_desc")
                    } else if cfg!(windows) {
                        t!("quick.tun_desc_admin")
                    } else {
                        t!("quick.tun_desc_grant")
                    },
                    Toggle::new("tun")
                        .checked(s.tun_enabled)
                        .on_change(|v, _, cx| super::toggle_tun(*v, cx)),
                    cx,
                ))
                .child(quick_row(
                    fit,
                    "quick-lan",
                    t!("quick.lan"),
                    t!("quick.lan_desc"),
                    Toggle::new("lan")
                        .checked(s.allow_lan)
                        .on_change(move |v, _, _| {
                            let v = *v;
                            e3.update_settings(|s| s.allow_lan = v)
                        }),
                    cx,
                ))
            });
        fit.card(cx)
            .flex_1()
            .min_w(dp(320.))
            .gap_1()
            .child(
                h_flex()
                    .h(dp(24.))
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(section_title(t!("quick.title"), cx).flex_none())
                    .when_some(rule_summary, |d, summary| {
                        d.child(
                            btn("dash-goto-rules")
                                .ghost()
                                .xsmall()
                                // The label, not its hover area, lines up with the card.
                                .mr(dp(-4.))
                                .label(t!("dash.manage_rules", summary))
                                .on_click(move |_, _, cx| {
                                    state_rules.update(cx, |s, cx| s.set_page(Page::Rules, cx))
                                }),
                        )
                    }),
            )
            .child(rows)
    }

    fn subscriptions(&self, fit: Fit, cx: &mut Context<Self>) -> impl IntoElement {
        let engine = self.state.read(cx).engine.clone();
        let subs = engine.subscriptions();
        let t = cx.theme();
        let updating = engine.any_updating();
        let e = engine.clone();
        let state = self.state.clone();
        let rows = fit.subscriptions();
        fit.card(cx)
            .flex_1()
            .min_w(dp(320.))
            .child(
                h_flex()
                    .h(dp(24.))
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap_2()
                            .items_center()
                            .child(section_title(t!("nav.subscriptions"), cx).flex_none())
                            .when(!subs.is_empty(), |d| {
                                d.child(
                                    div()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(t.muted_foreground)
                                        .line_height(relative(1.4))
                                        .truncate()
                                        .child(t!("meta.nodes", engine.total_nodes())),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .mr(dp(-5.))
                            .gap_1()
                            .items_center()
                            .when(subs.len() > rows, |d| {
                                d.child(
                                    btn("dash-more")
                                        .small()
                                        .ghost()
                                        .label(t!("btn.view_all", subs.len()))
                                        .on_click(move |_, _, cx| {
                                            state.update(cx, |s, cx| {
                                                s.set_page(Page::Subscriptions, cx)
                                            })
                                        }),
                                )
                            })
                            .child(hinted_button(
                                "dash-update-all",
                                t!("btn.update_all"),
                                |b| {
                                    b.small()
                                        .ghost()
                                        .icon(IconName::RefreshCw)
                                        .loading(updating)
                                        .disabled(subs.is_empty())
                                        .on_click(move |_, _, _| e.update_all())
                                },
                            )),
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
            .children(subs.iter().take(rows).enumerate().map(|(i, sub)| {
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
                    .gap_0p5()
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
    }
}

/// Sizes that keep the whole page in view. A short window gets tighter cards
/// and moves the explanations into tooltips rather than starting to scroll.
#[derive(Clone, Copy)]
struct Fit {
    /// Width available to the page, in `dp`.
    content: f32,
    /// Window height in `dp`, less what an error message takes.
    height: f32,
    compact: bool,
}

impl Fit {
    /// The page needs about 600 dp with its explanations and 480 without.
    const ROOMY: f32 = 630.;
    const ERROR: f32 = 72.;

    fn new(content: f32, window_height: f32, failed: bool) -> Self {
        let height = window_height - if failed { Self::ERROR } else { 0. };
        Self {
            content,
            height,
            compact: height < Self::ROOMY,
        }
    }

    fn gap(self) -> gpui_kit::Pixels {
        dp(if self.compact { 12. } else { 16. })
    }

    fn card(self, cx: &App) -> gpui_kit::Div {
        card(cx).when(self.compact, |d| d.py(dp(12.)))
    }

    /// Height of the graphic under a reading. It takes a share of a tall
    /// window, so the lower part does not stay empty.
    fn bars(self) -> f32 {
        (26. + (self.height - 560.) * 0.25).clamp(26., 96.)
    }

    /// Rows that match the height of the quick settings beside them.
    fn subscriptions(self) -> usize {
        if self.compact { 3 } else { 4 }
    }
}

/// A setting with its explanation, on one line in a compact window.
fn quick_row(
    fit: Fit,
    id: &'static str,
    title: &'static str,
    hint: &'static str,
    control: impl IntoElement,
    cx: &App,
) -> AnyElement {
    if fit.compact {
        line_row(id, title, hint, control).into_any_element()
    } else {
        setting_row(title, Some(hint), control, cx).into_any_element()
    }
}

/// A setting on a single line; the explanation waits in the tooltip.
fn line_row(
    id: &'static str,
    title: &'static str,
    hint: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    h_flex()
        .h(dp(38.))
        .justify_between()
        .items_center()
        .gap_3()
        .when(!title.is_empty(), |d| {
            d.child(
                div()
                    .id(id)
                    .min_w_0()
                    .text_sm()
                    .line_height(relative(1.4))
                    .truncate()
                    .tooltip(move |window, cx| text_hint(hint, window, cx))
                    .child(title),
            )
        })
        .child(div().flex_none().child(control))
}

/// Whether the peak fits between a tile's label and its reading. Decided from
/// the widest reading, so it never comes and goes with the digits.
fn note_fits(label: &str, content: f32) -> bool {
    let tile = (content - 2. * 12.) / 3. - 34.;
    let note = text_width(&t!("chart.peak", "1023 KB/s")) * 12. / 14.;
    15. + text_width(label) + note + 104. + 3. * 8. <= tile
}

/// The scale moves in powers of two, so bars keep their height until the
/// traffic really changes. The floor stops background chatter from filling it.
fn bar_ceiling(peak: u64) -> u64 {
    peak.clamp(64 << 10, 1 << 62).next_power_of_two()
}

/// Left and right edge of a bar in whole device pixels. Spare pixels widen
/// single bars, never the gaps, and the last bar ends flush with the card.
fn bar_span(slot: usize, width: f32, gap: f32) -> (f32, f32) {
    let edge = |i: usize| (i as f32 * (width + gap) / TREND_SAMPLES as f32).round();
    let start = edge(slot);
    (start, (edge(slot + 1) - gap).max(start + 1.))
}

/// The age in seconds of the bar at a fraction of the chart's width.
fn bar_age(x: f32) -> usize {
    let slot = (x.clamp(0., 1.) * TREND_SAMPLES as f32) as usize;
    TREND_SAMPLES - 1 - slot.min(TREND_SAMPLES - 1)
}

#[cfg(test)]
mod bar_tests {
    use super::*;

    #[test]
    fn scale_holds_between_steps_and_ignores_chatter() {
        assert_eq!(bar_ceiling(0), 64 << 10);
        assert_eq!(bar_ceiling(5_000), 64 << 10);
        assert_eq!(bar_ceiling(2_200_000), bar_ceiling(4_000_000));
        for peak in [70_000, 1 << 20, 123_456_789, u64::MAX >> 2] {
            let ceiling = bar_ceiling(peak);
            assert!(ceiling >= peak && ceiling / 2 < peak);
        }
    }

    #[test]
    fn bars_fill_the_card_with_even_gaps() {
        // Tile widths from the smallest window at 100% up to a wide one at 200%.
        for width in 176..1100 {
            for gap in [1., 2.] {
                let width = width as f32;
                let spans: Vec<_> = (0..TREND_SAMPLES)
                    .map(|slot| bar_span(slot, width, gap))
                    .collect();
                assert_eq!(spans[0].0, 0.);
                assert_eq!(spans[TREND_SAMPLES - 1].1, width);
                assert!(spans.iter().all(|(a, b)| b - a >= 1.));
                if width / TREND_SAMPLES as f32 >= gap + 2. {
                    assert!(spans.windows(2).all(|p| p[1].0 - p[0].1 == gap));
                }
            }
        }
    }

    #[test]
    fn page_tightens_before_it_would_scroll() {
        // The smallest window BoxPilot allows, then an everyday one.
        assert!(Fit::new(748., 560., false).compact);
        assert!(!Fit::new(956., 800., false).compact);
        // An error message takes room of its own.
        assert!(!Fit::new(956., 680., false).compact);
        assert!(Fit::new(956., 680., true).compact);
        let bars: Vec<_> = (400..1600)
            .map(|h| Fit::new(956., h as f32, false).bars())
            .collect();
        assert!(bars.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!((bars[0], bars[bars.len() - 1]), (26., 96.));
    }

    #[test]
    fn pointer_finds_the_newest_bar_on_the_right() {
        assert_eq!(bar_age(1.), 0);
        assert_eq!(bar_age(0.999), 0);
        assert_eq!(bar_age(0.), TREND_SAMPLES - 1);
        assert_eq!(bar_age(-1.), TREND_SAMPLES - 1);
        assert_eq!(bar_age(0.5), TREND_SAMPLES / 2 - 1);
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chart = self.state.read(cx).desktop.settings().traffic_chart;
        let height = window.viewport_size().height.as_f32() / super::layout::scale();
        let failed = matches!(self.state.read(cx).engine.status(), CoreStatus::Failed(_));
        let fit = Fit::new(super::layout::metrics(window).content, height, failed);
        page(t!("nav.dashboard"), None, vec![], cx)
            .gap(fit.gap())
            .child(self.hero(fit, cx))
            .child(
                h_flex()
                    .gap(fit.gap())
                    .flex_wrap()
                    .items_stretch()
                    .child(self.speed_tile(Direction::Down, chart, fit, cx))
                    .child(self.speed_tile(Direction::Up, chart, fit, cx))
                    .child(self.session_tile(chart, fit, cx)),
            )
            .child(
                // Both cards share the row height, so neither leaves a hole.
                h_flex()
                    .gap(fit.gap())
                    .flex_wrap()
                    .items_stretch()
                    .child(self.controls(fit, cx))
                    .child(self.subscriptions(fit, cx)),
            )
    }
}
