use super::*;
use crate::state::Page;
use boxpilot_core::engine::privacy::{DnsVerdict, Report};
use gpui_kit::{AsyncApp, Div, PathPromptOptions, WeakEntity};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Panel {
    checking: bool,
    failed: bool,
    report: Option<Report>,
    pending: Option<PathBuf>,
    applying: bool,
    error: Option<String>,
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

    fn choose_app(&mut self, cx: &mut Context<Self>) {
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok(Ok(Some(paths))) = dialog.await {
                let _ = this.update(cx, |this, cx| {
                    this.privacy.pending = paths.into_iter().next();
                    this.privacy.error = None;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn change_guard(&mut self, path: PathBuf, enable: bool, cx: &mut Context<Self>) {
        if self.privacy.applying {
            return;
        }
        let engine = self.state.read(cx).engine.clone();
        self.privacy.applying = true;
        self.privacy.error = None;
        cx.notify();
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
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let result = task.await.map_err(anyhow::Error::from).and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.privacy.applying = false;
                match result {
                    Ok(()) => this.privacy.pending = None,
                    Err(e) => this.privacy.error = Some(t!("privacy.failed", e)),
                }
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
        card(cx)
            .gap_1()
            .child(section_title(t!("privacy.title"), cx))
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
            .child(divider(cx))
            .child(setting_row(
                t!("privacy.guard"),
                Some(t!("privacy.guard_desc")),
                btn("privacy-pick")
                    .small()
                    .label(t!("privacy.pick"))
                    .disabled(panel.applying || panel.pending.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.choose_app(cx))),
                cx,
            ))
            .when_some(panel.pending.clone(), |d, path| {
                d.child(div().text_sm().child(path.display().to_string()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("privacy.confirm")),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                btn("privacy-cancel")
                                    .small()
                                    .label(t!("btn.cancel"))
                                    .disabled(panel.applying)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.privacy.pending = None;
                                        this.privacy.error = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                btn("privacy-protect")
                                    .small()
                                    .primary()
                                    .label(t!("privacy.enable"))
                                    .disabled(panel.applying)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.change_guard(path.clone(), true, cx)
                                    })),
                            ),
                    )
            })
            .when_some(panel.error.clone(), |d, e| {
                d.child(div().text_sm().text_color(danger).child(e))
            })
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
                                .disabled(panel.applying)
                                .on_click(cx.listener({
                                    let selected = path.clone();
                                    move |this, _, _, cx| {
                                        this.change_guard(selected.clone(), false, cx)
                                    }
                                })),
                            cx,
                        )
                    }),
            )
            .child(div().text_xs().text_color(muted).child(t!("privacy.logs")))
    }
}
