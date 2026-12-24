//! One policy summary, followed by the three editable layers in match order.
use super::*;
use boxpilot_core::model::ProxyMode;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Module {
    Priority,
    Custom,
    Services,
}

impl Module {
    fn label(self) -> &'static str {
        match self {
            Self::Priority => t!("route.priority"),
            Self::Custom => t!("route.groups"),
            Self::Services => t!("route.services"),
        }
    }
    fn icon(self) -> Lucide {
        match self {
            Self::Priority => Lucide::Route,
            Self::Custom => Lucide::FilePen,
            Self::Services => Lucide::ListFilter,
        }
    }
}

pub(super) fn module_title(module: Module, count: usize, cx: &App) -> Div {
    let t = cx.theme();
    h_flex()
        .gap_2()
        .items_center()
        .min_w_0()
        .child(
            extra_icon(module.icon())
                .size(dp(17.))
                .text_color(t.primary),
        )
        .child(section_title(module.label(), cx))
        .when(count > 0, |row| {
            row.child(pill(count.to_string(), t.muted_foreground, t.muted))
        })
}

pub(super) fn detail(value: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .min_w_0()
        .text_xs()
        .line_height(gpui_kit::relative(1.45))
        .text_color(cx.theme().muted_foreground)
        .child(value.into())
}

impl RulesPage {
    pub(super) fn overview(&self, window: &Window, cx: &Context<Self>) -> Div {
        let engine = self.state.read(cx).engine.clone();
        let s = engine.settings();
        let active = engine.active_rule_profile();
        let profile = active.map(profile_title).unwrap_or(t!("route.customized"));
        let summary = active
            .map(profile_desc)
            .unwrap_or(t!("route.custom_summary"));
        let label = if s.mode == ProxyMode::Rule {
            t!("route.intro")
        } else {
            t!("route.inactive")
        };
        let actions = vec![
            btn("route-test")
                .small()
                .icon(IconName::Search)
                .label(t!("btn.test_rules"))
                .on_click(|_, w, cx| open_rule_tester(w, cx))
                .into_any_element(),
            btn("route-pools")
                .small()
                .icon(extra_icon(Lucide::Waypoints))
                .label(if self.managing_pool() {
                    t!("route.back_rules")
                } else {
                    t!("route.manage")
                })
                .on_click(cx.listener(|page, _, window, cx| page.toggle_pools(window, cx)))
                .into_any_element(),
        ];
        let toggle = btn("profiles-disclosure")
            .small()
            .label(profile)
            .child(if self.profiles_open {
                IconName::ChevronUp
            } else {
                IconName::ChevronDown
            })
            .on_click(cx.listener(|page, _, _, cx| {
                page.profiles_open = !page.profiles_open;
                page.scroll.remeasure_items(0..1);
                cx.notify();
            }));
        let fallback = segmented(
            "rule-default-exit",
            &[(t!("target.proxy"), false), (t!("target.direct"), true)],
            s.final_direct,
            {
                let engine = engine.clone();
                move |direct, _, _| engine.update_settings(|s| s.final_direct = direct)
            },
            cx,
        );
        let base = card(cx)
            .gap_3()
            .child(
                h_flex()
                    .items_start()
                    .flex_wrap()
                    .gap_4()
                    .justify_between()
                    .child(
                        v_flex()
                            .min_w(dp(235.))
                            .flex_1()
                            .gap_1()
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .items_center()
                                    .min_h(dp(32.))
                                    .child(section_title(t!("route.base"), cx))
                                    .child(toggle),
                            )
                            .child(detail(summary, cx)),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .items_center()
                                    .child(section_title(t!("route.fallback"), cx))
                                    .child(fallback),
                            )
                            .child(detail(t!("route.unmatched"), cx)),
                    ),
            )
            .when(self.profiles_open, |d| {
                d.child(self.render_profiles(&engine.rule_providers(), window, cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_x_4()
                            .gap_y_1()
                            .child(div().min_w(dp(298.)).flex_1().child(switch_row(
                                "cn",
                                t!("rules.bypass_cn"),
                                t!("rules.bypass_cn_desc"),
                                s.bypass_cn,
                                |s, v| s.bypass_cn = v,
                                cx,
                            )))
                            .child(div().min_w(dp(298.)).flex_1().child(switch_row(
                                "ads",
                                t!("rules.block_ads"),
                                t!("rules.block_ads_desc"),
                                s.block_ads,
                                |s, v| s.block_ads = v,
                                cx,
                            ))),
                    )
            });
        page(t!("nav.rules"), Some(label.into()), actions, cx).child(base)
    }

    pub(super) fn disclosure(
        &self,
        module: Module,
        count: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let open = match module {
            Module::Custom => self.custom_open,
            Module::Services => self.providers_open,
            Module::Priority => false,
        };
        let id = if module == Module::Custom {
            "rule-groups"
        } else {
            "rule-services"
        };
        let muted = cx.theme().muted_foreground;
        h_flex()
            .id(id)
            .gap_2()
            .items_center()
            .cursor_pointer()
            .min_h(dp(28.))
            .child(module_title(module, count, cx))
            .child(div().text_color(muted).child(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            }))
            .on_click(cx.listener(move |page, _, _, cx| page.toggle_section(module, cx)))
    }

    pub(super) fn toggle_section(&mut self, module: Module, cx: &mut Context<Self>) {
        let (open, index) = match module {
            Module::Custom => (&mut self.custom_open, 2),
            Module::Services => (&mut self.providers_open, 3),
            Module::Priority => return,
        };
        *open = !*open;
        self.scroll.remeasure_items(index..index + 1);
        if *open {
            self.scroll.scroll_to_reveal_item(index);
        }
        cx.notify();
    }

    pub(super) fn collapsed_services(&self, cx: &Context<Self>) -> Div {
        let engine = self.state.read(cx).engine.clone();
        let (count, description) = {
            let providers = engine.rule_providers();
            let enabled = providers.iter().filter(|p| p.enabled).count();
            let names = providers
                .iter()
                .filter(|p| p.enabled)
                .take(4)
                .map(|p| {
                    p.preset
                        .as_deref()
                        .and_then(service_label)
                        .unwrap_or(&p.name)
                        .to_owned()
                })
                .collect::<Vec<_>>()
                .join(" · ");
            let summary = if names.is_empty() {
                t!("route.service_hint").to_owned()
            } else {
                t!("route.service_count", enabled, names)
            };
            (providers.len(), summary)
        };
        card(cx)
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .justify_between()
                    .child(self.disclosure(Module::Services, count, cx))
                    .child(
                        btn("library-open")
                            .small()
                            .icon(IconName::Star)
                            .label(t!("btn.service_library"))
                            .on_click(cx.listener(|page, _, w, cx| {
                                page.toggle_section(Module::Services, cx);
                                open_service_library(w, cx);
                            })),
                    ),
            )
            .child(detail(description, cx))
    }

    pub(super) fn service_actions(&self, _cx: &App) -> Div {
        h_flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .pb_2()
            .child(
                btn("open-library")
                    .small()
                    .icon(IconName::Star)
                    .label(t!("btn.service_library"))
                    .on_click(|_, window, cx| open_service_library(window, cx)),
            )
            .child(
                btn("add-ruleset")
                    .small()
                    .icon(IconName::Plus)
                    .label(t!("btn.add_ruleset"))
                    .on_click(|_, window, cx| open_rule_editor(None, window, cx)),
            )
            .child(
                btn("import-acl")
                    .small()
                    .label(t!("btn.import_acl"))
                    .on_click(|_, window, cx| open_acl_import(window, cx)),
            )
    }
}
