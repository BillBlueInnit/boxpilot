use super::*;
use crate::state::Page;
use crate::ui::{cancel_button, toast};
use boxpilot_core::engine::privacy::{DnsVerdict, Report};
use gpui_kit::{AsyncApp, Div, PathPromptOptions, WeakEntity};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Panel {
    checking: bool,
    failed: bool,
    report: Option<Report>,
}

pub(in crate::ui) fn browse_app(window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    let dialog = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok(Ok(Some(paths))) = dialog.await
            && let Some(path) = paths.into_iter().next()
        {
            let _ = handle.update(cx, |_, window, cx| confirm_app(path, window, cx));
        }
    })
    .detach();
}

pub(in crate::ui) fn confirm_app(path: PathBuf, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, cx| {
        let path = path.clone();
        dialog
            .title(t!("privacy.guard"))
            .w(dp(520.))
            .child(
                v_flex()
                    .gap_3()
                    .text_sm()
                    .child(path.display().to_string())
                    .child(t!("privacy.guard_desc"))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(t!("privacy.confirm")),
                    ),
            )
            .footer(
                DialogFooter::new().child(cancel_button()).child(
                    btn("privacy-protect")
                        .primary()
                        .label(t!("privacy.enable"))
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            change_guard(path.clone(), true, window, cx);
                        }),
                ),
            )
    });
}

fn change_guard(path: PathBuf, enable: bool, window: &mut Window, cx: &mut App) {
    let engine = AppState::engine(cx);
    let handle = window.window_handle();
    let task = engine.runtime().spawn_blocking({
        let engine = engine.clone();
        move || {
            if enable {
                engine.protect_app(&path)
            } else {
                engine.release_app(&path)
            }
        }
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let result = task.await.map_err(anyhow::Error::from).and_then(|r| r);
        let _ = handle.update(cx, |_, window, cx| match result {
            Ok(()) => {
                AppState::global(cx).update(cx, |_, cx| cx.emit(Page::Settings));
                if enable {
                    toast::success(t!("privacy.enabled"), window, cx);
                }
            }
            Err(e) => toast::error(t!("privacy.failed", e), window, cx),
        });
    })
    .detach();
}

fn add_app_menu() -> impl IntoElement {
    dropdown_popover(
        "privacy-add",
        gpui_kit::Anchor::TopRight,
        btn("privacy-add")
            .small()
            .label(t!("privacy.add"))
            .child(IconName::ChevronDown),
        |popover, _, cx| {
            vec![
                dropdown_item(
                    "privacy-browse",
                    None,
                    div()
                        .whitespace_nowrap()
                        .child(t!("privacy.browse"))
                        .into_any_element(),
                    popover.clone(),
                    browse_app,
                    cx,
                ),
                dropdown_item(
                    "privacy-from-connections",
                    None,
                    div()
                        .whitespace_nowrap()
                        .child(t!("privacy.from_connections"))
                        .into_any_element(),
                    popover.clone(),
                    |window, cx| {
                        AppState::global(cx).update(cx, |s, cx| s.set_page(Page::Connections, cx));
                        toast::info(t!("privacy.right_click"), window, cx);
                    },
                    cx,
                ),
            ]
        },
    )
}

impl SettingsPage {
    fn check_privacy(&mut self, cx: &mut Context<Self>) {
        let engine = self.state.read(cx).engine.clone();
        if self.privacy.checking || !engine.status().is_running() {
            return;
        }
        self.privacy.checking = true;
        self.privacy.failed = false;
        self.privacy.report = None;
        cx.notify();
        let task = engine.runtime().spawn({
            let engine = engine.clone();
            async move { engine.check_privacy().await }
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let report = task.await.ok().and_then(Result::ok);
            let _ = this.update(cx, |this, cx| {
                this.privacy.checking = false;
                this.privacy.failed = report.is_none();
                this.privacy.report = report;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn privacy_section(&self, cx: &mut Context<Self>) -> Div {
        let engine = self.state.read(cx).engine.clone();
        let running = engine.status().is_running();
        let state = self.state.clone();
        let panel = &self.privacy;
        let report = panel
            .report
            .as_ref()
            .filter(|r| running && r.generation == engine.privacy_generation());
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let settings = engine.settings();
        let dns_mode = if !running {
            t!("privacy.offline")
        } else if !settings.tun_enabled {
            t!("privacy.no_tun")
        } else if !settings.tun_strict_route || settings.game_direct_bypass {
            t!("privacy.relaxed")
        } else {
            t!("privacy.strict")
        };
        super::settings_card(t!("privacy.title"), cx)
            .child(div().text_sm().child(dns_mode))
            .child(setting_row(
                t!("privacy.check"),
                Some(t!("privacy.disclosure")),
                btn("run-privacy")
                    .small()
                    .label(t!("privacy.run"))
                    .loading(panel.checking)
                    .disabled(!running || panel.checking)
                    .on_click(cx.listener(|this, _, _, cx| this.check_privacy(cx))),
                cx,
            ))
            .when(panel.failed && running, |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(t!("privacy.retry")),
                )
            })
            .when_some(report, |d, report| {
                let ip = |value: Option<std::net::IpAddr>| {
                    value
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| t!("privacy.unavailable").into())
                };
                let verdict = match report.dns.verdict {
                    DnsVerdict::NoAnomaly => t!("privacy.dns_ok"),
                    DnsVerdict::Split => t!("privacy.dns_split"),
                    DnsVerdict::Inconclusive => t!("privacy.dns_unknown"),
                };
                let proxy = if report.system_proxy_matches {
                    t!("privacy.proxy_on")
                } else {
                    t!("privacy.proxy_off")
                };
                d.child(
                    v_flex()
                        .gap_1()
                        .text_sm()
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(t!("privacy.checked", report.checked_at.format("%H:%M:%S"))),
                        )
                        .child(t!("privacy.ips", ip(report.ipv4), ip(report.ipv6)))
                        .child(proxy)
                        .child(verdict)
                        .when(!report.dns.operators.is_empty(), |d| {
                            d.child(
                                div().text_xs().text_color(muted).child(t!(
                                    "privacy.operators",
                                    report.dns.operators.join(", ")
                                )),
                            )
                        })
                        .child(
                            btn("privacy-clear")
                                .ghost()
                                .small()
                                .label(t!("privacy.clear"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.privacy.report = None;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(setting_row(
                t!("privacy.audit"),
                Some(&report.and_then(|r| r.audit.as_ref()).map_or_else(
                    || t!("privacy.audit_desc").to_string(),
                    |a| t!("privacy.audit_stats", a.total, a.direct, a.unidentified),
                )),
                btn("privacy-conns")
                    .small()
                    .label(t!("nav.connections"))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |s, cx| s.set_page(Page::Connections, cx));
                    }),
                cx,
            ))
            .when(!engine.is_isolated(), |d| {
                d.child(setting_row(
                    t!("privacy.guard"),
                    Some(t!("privacy.guard_desc")),
                    add_app_menu(),
                    cx,
                ))
                .children(
                    engine
                        .protected_apps()
                        .into_iter()
                        .enumerate()
                        .map(|(i, path)| {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            setting_row(
                                &name,
                                Some(&path.display().to_string()),
                                btn(("privacy-release", i))
                                    .small()
                                    .label(t!("privacy.release"))
                                    .on_click({
                                        let selected = path.clone();
                                        move |_, window, cx| {
                                            change_guard(selected.clone(), false, window, cx)
                                        }
                                    }),
                                cx,
                            )
                        }),
                )
            })
            .child(div().text_xs().text_color(muted).child(t!("privacy.logs")))
    }
}
