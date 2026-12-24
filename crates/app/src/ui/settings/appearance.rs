//! Compact, text-only appearance controls using the live window palette.
use super::*;

fn theme_picker(desktop: &std::sync::Arc<Desktop>, theme: ThemePref, cx: &App) -> impl IntoElement {
    let owner = desktop.clone();
    segmented(
        "appearance-theme",
        &[
            (t!("theme.light"), ThemePref::Light),
            (t!("theme.dark"), ThemePref::Dark),
            (t!("theme.system"), ThemePref::System),
        ],
        theme,
        move |mode, _, _| owner.update_settings(|s| s.theme = mode),
        cx,
    )
}

impl SettingsPage {
    pub(super) fn appearance_section(&self, width: f32, cx: &App) -> impl IntoElement {
        let desktop = self.state.read(cx).desktop.clone();
        let s = desktop.settings();
        let span = if width >= 1180. {
            (width - 16.) / 2.
        } else {
            width
        };
        let e_material = desktop.clone();
        let e_tier = desktop.clone();
        let native =
            crate::platform::translucency() == crate::platform::Translucency::WindowsMaterials;
        let tier = (crate::ui::layout::transparency_tier_for(s.transparency) as u32) * 20;
        let options = [
            (t!("trans.solid"), 0u32),
            (t!("trans.subtle"), 20),
            (t!("trans.balanced"), 40),
            (t!("trans.clear"), 60),
            (t!("trans.ultra"), 80),
        ];
        let broadest = options
            .iter()
            .map(|(l, _)| text_width(l))
            .fold(0.0f32, f32::max);
        // Keep long translations and narrow or high-DPI windows on a popup.
        let use_segments = (broadest + 26.).max(56.) * 5. + 6. + 276. <= span;
        let transparency = if use_segments {
            segmented(
                "appearance-level",
                &options,
                tier,
                move |v, _, _| e_tier.update_settings(|s| s.transparency = v),
                cx,
            )
            .into_any_element()
        } else {
            choice_right(
                "transparency",
                tier,
                options
                    .into_iter()
                    .map(|(l, v)| (SharedString::from(l), v))
                    .collect(),
                move |v, _, _| e_tier.update_settings(|s| s.transparency = v),
            )
            .into_any_element()
        };
        let materials = Backdrop::ALL
            .into_iter()
            .map(|m| {
                let title = match m {
                    Backdrop::Mica => t!("backdrop.mica"),
                    Backdrop::MicaAlt => t!("backdrop.mica_alt"),
                    Backdrop::Acrylic => t!("backdrop.acrylic"),
                    Backdrop::Frosted => t!("backdrop.frosted"),
                };
                (SharedString::from(title), m)
            })
            .collect();
        let mic = desktop.clone();
        let theme = theme_picker(&desktop, s.theme, cx);
        let accent = accent_swatches(s.accent, &desktop, cx);
        let card = settings_card(t!("set.appearance"), cx);
        let card = if span >= 840. {
            let pair = |label: &'static str| {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .line_height(gpui_kit::relative(1.4))
                            .child(label),
                    )
            };
            card.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .py_2()
                    .gap_8()
                    .child(pair(t!("set.theme")).child(theme))
                    .child(pair(t!("set.accent")).child(accent)),
            )
        } else {
            card.child(setting_row(t!("set.theme"), None, theme, cx))
                .child(setting_row(t!("set.accent"), None, accent, cx))
        };
        card.when(crate::ui::platform_mica_supported(), |d| {
            d.child(setting_row(
                t!("set.mica"),
                None,
                Toggle::new("mica")
                    .checked(s.mica)
                    .on_change(move |v, _, _| mic.update_settings(|s| s.mica = *v)),
                cx,
            ))
            .when(s.mica && native, |d| {
                d.child(setting_row(
                    t!("set.backdrop"),
                    None,
                    choice_right("backdrop", s.backdrop, materials, move |v, _, _| {
                        e_material.update_settings(|s| s.backdrop = v)
                    }),
                    cx,
                ))
            })
            .when(s.mica, |d| {
                d.child(setting_row(t!("set.transparency"), None, transparency, cx))
            })
        })
    }
}
