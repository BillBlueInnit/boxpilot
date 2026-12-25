//! Small building blocks shared by the pages.

use std::rc::Rc;

use boxpilot_core::geo::{Country, Origin};
use gpui_kit::assets::IconName as Lucide;

use gpui_kit::AnimationExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::popover::{Popover, PopoverState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, Div, ElementId, FontWeight, Hsla, SharedString, SpringAnimation,
    Window, div, px, relative, rems,
};

use super::anim;
use super::layout::dp;
use crate::t;

/// Creates a button whose line-height is an exact `1.0 rem` so labels stay
/// optically and geometrically centered inside `Size::Small` (`1.5 rem`) and
/// `Size::Medium` (`2.0 rem`) buttons at every DPI / UI scale without the
/// `.25 px` vertical rounding drift of `line_height(relative(1.25))`.
#[expect(
    clippy::disallowed_methods,
    reason = "The shared constructor sets the button line height"
)]
pub fn btn(id: impl Into<ElementId>) -> Button {
    Button::new(id).secondary().line_height(rems(1.0))
}

/// All BoxPilot hints use the same opaque surface, including on translucent windows.
#[expect(
    clippy::disallowed_methods,
    reason = "Shared tooltip style is applied here"
)]
pub fn text_hint(
    label: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> gpui_kit::AnyView {
    gpui_kit::component::tooltip::Tooltip::new(label.into())
        .shadow_none()
        .bg(cx.theme().popover)
        .build(window, cx)
}

pub fn hinted_button(
    id: impl Into<ElementId>,
    label: &'static str,
    configure: impl FnOnce(Button) -> Button,
) -> impl IntoElement {
    let id = id.into();
    div()
        .id(id.clone())
        .flex_none()
        .child(configure(btn(id)).accessibility_label(label))
        .tooltip(move |window, cx| text_hint(label, window, cx))
}

/// Removes `gpui-component`'s hardcoded `min_w(8 rem)` so popup menus hug
/// their actual content with symmetrical left/right padding and no trailing
/// blank void on the right.
pub fn compact_menu(menu: PopupMenu) -> PopupMenu {
    menu.min_w(px(0.))
}

pub fn extra_icon(name: gpui_kit::assets::IconName) -> Icon {
    Icon::new(name)
}

/// Wraps a focusable text input so clicking outside its bounds clears focus
/// (GPUI keeps focus on the last focused handle when clicking non-focusable UI).
pub fn blur_on_outside_click<T: gpui_kit::Focusable + 'static>(
    state: &gpui_kit::Entity<T>,
    el: impl IntoElement,
    cx: &App,
) -> Div {
    let focus = state.read(cx).focus_handle(cx);
    div()
        .w_full()
        .on_mouse_down_out(move |_, window, cx| {
            if focus.contains_focused(window, cx) {
                window.blur(cx);
            }
        })
        .child(el)
}

/// Keeps a search box's hint in the current language.
pub fn sync_placeholder(
    input: &gpui_kit::Entity<gpui_kit::component::input::InputState>,
    text: &'static str,
    window: &mut Window,
    cx: &mut App,
) {
    if input.read(cx).presentation().placeholder().as_ref() != text {
        input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
    }
}

pub fn card(cx: &App) -> Div {
    let t = cx.theme();
    v_flex()
        .min_w_0()
        .gap_3()
        .p_4()
        .rounded(t.radius_lg)
        .when(!super::layout::frosted_style(), |d| {
            d.border_1().border_color(hairline(cx))
        })
        // No shadow: Fluent cards are a fill and a stroke, and a shadow would
        // show through the translucent fill and grey it (badly so in light mode).
        .bg(surface(cx))
}

/// Hairlines belong to the same palette as the row separators.
pub fn hairline(cx: &App) -> Hsla {
    cx.theme().border
}

/// The raised content layer behind the pages, as in Windows 11: solid on an
/// opaque window, a light veil over Mica (Transparency sets how light).
pub fn layer(cx: &App) -> Hsla {
    let dark = cx.theme().is_dark();
    if super::layout::translucent() {
        // The base tone over Mica: Mica is no lighter or darker than it, so
        // Transparency changes only how much wallpaper colour shows through.
        // (A lighter layer made higher Transparency look darker, more solid.)
        cx.theme()
            .background
            .opacity(super::layout::surface_alpha())
    } else {
        gpui_kit::rgb(if dark { 0x272727 } else { 0xF9F9F9 }).into()
    }
}

/// Page header with title, optional subtitle and right-aligned actions that
/// wrap below the title when space runs out (long translations).
pub fn page(title: &str, subtitle: Option<String>, actions: Vec<AnyElement>, cx: &App) -> Div {
    let t = cx.theme();
    v_flex().gap_4().w_full().min_w_0().child(
        h_flex()
            .w_full()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(dp(220.))
                    .gap_0p5()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(relative(1.4))
                            .child(title.to_string()),
                    )
                    .when_some(subtitle, |d, s| {
                        d.child(div().text_sm().text_color(t.muted_foreground).child(s))
                    }),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .items_center()
                    .children(actions),
            ),
    )
}

pub fn section_title(title: &str, cx: &App) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(title.to_string())
}

/// A settings row: title + description on the left, control on the right.
/// The text column shrinks and wraps; the control keeps its size.
pub fn setting_row(
    title: &str,
    description: Option<&str>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let t = cx.theme();
    // When the control and a readable text column don't fit side by side
    // (long translations, wide controls), the control wraps onto its own line.
    h_flex()
        .w_full()
        .flex_wrap()
        .gap_x_4()
        .gap_y_2()
        .py_2()
        .justify_between()
        .items_center()
        .child(
            v_flex()
                .flex_1()
                .min_w(dp(220.))
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .line_height(relative(1.4))
                        .child(title.to_string()),
                )
                .when_some(description, |d, s| {
                    d.child(
                        div()
                            .text_xs()
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(s.to_string()),
                    )
                }),
        )
        .child(div().flex_shrink_0().ml_auto().child(control))
}

pub fn divider(cx: &App) -> Div {
    div().h(dp(1.)).w_full().bg(cx.theme().border)
}

/// A dropdown button that shows `current` and lets the user pick one of `options`.
pub fn choice<T: Copy + PartialEq + 'static>(
    id: impl Into<SharedString>,
    current: T,
    options: Vec<(SharedString, T)>,
    on_select: impl Fn(T, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    choice_anchored(id, Anchor::TopLeft, current, options, on_select)
}

/// Same as [`choice`], right-aligned to its trigger so menus on the right edge
/// of rows and toolbars never overhang into the window margin.
pub fn choice_right<T: Copy + PartialEq + 'static>(
    id: impl Into<SharedString>,
    current: T,
    options: Vec<(SharedString, T)>,
    on_select: impl Fn(T, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    choice_anchored(id, Anchor::TopRight, current, options, on_select)
}

/// Renders a crisp, shadow-free dropdown popover (`Popover::appearance(false)`)
/// so GPUI's DirectX premultiplied swapchain never paints a white/blurry shadow
/// halo around menus over translucent Windows 11 Mica / Acrylic / Frosted windows.
pub fn dropdown_popover<T: gpui_kit::component::Selectable + IntoElement + 'static>(
    id: impl Into<SharedString>,
    anchor: Anchor,
    trigger: T,
    build: impl Fn(&gpui_kit::Entity<PopoverState>, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> impl IntoElement {
    let id: SharedString = id.into();
    let build = Rc::new(build);
    let list_id = SharedString::from(format!("bp-options:{id}"));
    Popover::new(SharedString::from(format!("bp-pop:{id}")))
        .appearance(false)
        .anchor(anchor)
        .trigger(trigger)
        .content(move |_, window, cx| {
            let menu_height = (window.viewport_size().height * 0.55).min(dp(364.));
            let menu_width = (window.viewport_size().width * 0.72).min(dp(480.));
            let popover = cx.entity().clone();
            let items = build(&popover, window, cx);
            let t = cx.theme();
            v_flex()
                .id(list_id.clone())
                .max_h(menu_height)
                .max_w(menu_width)
                .overflow_y_scroll()
                .p_1()
                .gap_y_0p5()
                .rounded(t.radius + dp(3.))
                .bg(t.popover)
                .border_1()
                .border_color(hairline(cx))
                .text_color(t.popover_foreground)
                .children(items)
        })
}

/// One clickable option row inside [`dropdown_popover`], with an optional
/// checkmark/icon slot and centered single-line typography.
pub fn dropdown_item(
    id: impl Into<ElementId>,
    leading: Option<AnyElement>,
    label: AnyElement,
    popover: gpui_kit::Entity<PopoverState>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let t = cx.theme();
    let hover = t.list_hover;
    h_flex()
        .id(id)
        .h(dp(29.))
        .flex_none()
        .px_2()
        .gap_2()
        .items_center()
        .rounded(t.radius)
        .cursor_pointer()
        .text_sm()
        .line_height(rems(1.0))
        .text_color(t.popover_foreground)
        .hover(move |d| d.bg(hover))
        .on_click(move |_, window, cx| {
            popover.update(cx, |s, cx| s.dismiss(window, cx));
            on_click(window, cx);
        })
        .when_some(leading, |d, el| d.child(el))
        .child(label)
        .into_any_element()
}

/// Fixed-width leading checkmark slot so checked and unchecked menu rows align.
pub fn check_slot(checked: bool, cx: &App) -> AnyElement {
    let fg = cx.theme().popover_foreground;
    div()
        .w(dp(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .text_color(fg)
        .when(checked, |d| d.child(Icon::new(IconName::Check).xsmall()))
        .into_any_element()
}

/// A single rounded fill. Avoid splitting a translucent 1 dp outline
/// across the four edges of a short, fractional-DPI control.
pub fn picker_trigger(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    let trigger = btn(id)
        .small()
        .h(dp(28.))
        .max_w(dp(360.))
        .pl(dp(10.))
        .pr(dp(8.))
        .label(label);
    if super::layout::frosted_style() {
        trigger.child(extra_icon(Lucide::ChevronsUpDown).size(dp(14.)))
    } else {
        trigger.child(Icon::new(IconName::ChevronDown).size(dp(13.)))
    }
}

fn choice_anchored<T: Copy + PartialEq + 'static>(
    id: impl Into<SharedString>,
    anchor: Anchor,
    current: T,
    options: Vec<(SharedString, T)>,
    on_select: impl Fn(T, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id: SharedString = id.into();
    let label = options
        .iter()
        .find(|(_, v)| *v == current)
        .map(|(l, _)| l.clone())
        .unwrap_or_default();
    let on_select = Rc::new(on_select);
    let trigger = picker_trigger(id.clone(), label);
    let item_prefix = id.clone();
    dropdown_popover(id, anchor, trigger, move |popover, _, cx| {
        options
            .iter()
            .enumerate()
            .map(|(idx, (opt_label, value))| {
                let on_select = on_select.clone();
                let value = *value;
                dropdown_item(
                    SharedString::from(format!("{item_prefix}-opt-{idx}")),
                    Some(check_slot(value == current, cx)),
                    div()
                        .min_w_0()
                        .line_height(relative(1.4))
                        .truncate()
                        .child(opt_label.clone())
                        .into_any_element(),
                    popover.clone(),
                    move |window, cx| on_select(value, window, cx),
                    cx,
                )
            })
            .collect()
    })
}

/// Approximate rendered width of `s` at `text_sm`, for equal-width segments.
pub fn text_width(s: &str) -> f32 {
    s.chars()
        .map(|c| {
            if c.is_ascii() {
                7.4
            } else if (c as u32) < 0x2E80 {
                8.2
            } else {
                14.0
            }
        })
        .sum()
}

/// Width of one segment, and the inset around the row of segments.
fn segment_width(labels: impl Iterator<Item = &'static str>) -> f32 {
    (labels.map(text_width).fold(0.0f32, f32::max) + 26.0).clamp(56.0, 170.0)
}
const SEGMENT_PAD: f32 = 3.0;

/// Width in `dp` of a [`segmented`] control with these labels.
pub fn segmented_width(labels: &[&'static str]) -> f32 {
    segment_width(labels.iter().copied()) * labels.len() as f32 + SEGMENT_PAD * 2.0
}

/// Segmented control whose selection thumb slides on a spring.
pub fn segmented<T: Copy + PartialEq + 'static, F: Fn(T, &mut Window, &mut App) + 'static>(
    id: &str,
    options: &[(&'static str, T)],
    current: T,
    on_select: F,
    cx: &App,
) -> impl IntoElement + use<T, F> {
    let t = cx.theme();
    let on_select = Rc::new(on_select);
    let seg_w = segment_width(options.iter().map(|(l, _)| *l));
    let pad = SEGMENT_PAD;
    let idx = options.iter().position(|(_, v)| *v == current).unwrap_or(0);
    let thumb_x = pad + idx as f32 * seg_w;
    let frost =
        super::layout::frosted_style() || matches!(id, "appearance-level" | "appearance-theme");
    let thumb = if !frost {
        t.primary
    } else if t.is_dark() {
        gpui_kit::rgb(0x636368).into()
    } else {
        gpui_kit::white()
    };
    let track = if !frost {
        t.muted
    } else if t.is_dark() {
        gpui_kit::rgb(0x252528).into()
    } else if cfg!(windows) && super::layout::is_glass() && !super::layout::is_frosted() {
        gpui_kit::rgb(0xD8DCE3).into()
    } else {
        gpui_kit::rgb(0xe9e9ed).into()
    };
    h_flex()
        .relative()
        .flex_none()
        .h(dp(32.))
        .w(dp(seg_w * options.len() as f32 + pad * 2.0))
        .rounded(t.radius + dp(2.))
        .bg(track)
        .child(
            div()
                .absolute()
                .top(dp(pad))
                .bottom(dp(pad))
                .w(dp(seg_w))
                .rounded(t.radius)
                .bg(thumb)
                .when(!frost, |d| d.shadow_xs())
                .with_spring(
                    ElementId::from(SharedString::from(format!("{id}-thumb"))),
                    SpringAnimation::new(anim::BOUNCY).to(dp(thumb_x)),
                    |d, x| d.left(x),
                ),
        )
        .child(
            h_flex()
                .absolute()
                .left(dp(pad))
                .top_0()
                .bottom_0()
                .children(options.iter().enumerate().map(|(i, (label, value))| {
                    let selected = i == idx;
                    let value = *value;
                    let on_select = on_select.clone();
                    div()
                        .id(SharedString::from(format!("{id}-{i}")))
                        .w(dp(seg_w))
                        .h_full()
                        .px_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .line_height(relative(1.35))
                        .cursor_pointer()
                        .when(selected, |d| {
                            d.font_weight(FontWeight::MEDIUM).text_color(if frost {
                                t.foreground
                            } else {
                                t.primary_foreground
                            })
                        })
                        .when(!selected, |d| {
                            d.text_color(t.muted_foreground)
                                .hover(|d| d.text_color(t.foreground))
                        })
                        .on_click(move |_, window, cx| on_select(value, window, cx))
                        .child(
                            div()
                                .min_w_0()
                                .line_height(gpui_kit::relative(1.4))
                                .truncate()
                                .child(*label),
                        )
                })),
        )
}

/// A thin progress bar whose fill grows from zero on a spring.
pub fn progress_bar(id: impl Into<ElementId>, pct: f32, color: Hsla, cx: &App) -> impl IntoElement {
    let t = cx.theme();
    div()
        .w_full()
        .h(dp(6.))
        .rounded_full()
        .bg(t.muted)
        .overflow_hidden()
        .child(div().h_full().rounded_full().bg(color).with_spring(
            id,
            SpringAnimation::new(anim::GENTLE).to(pct / 100.0).from(0.0),
            |d, v| d.w(relative(v.clamp(0.0, 1.0))),
        ))
}

pub fn dot(color: Hsla) -> Div {
    div().size(dp(8.)).rounded_full().bg(color).flex_none()
}

pub fn pill(text: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .justify_center()
        .px_2()
        .py(dp(1.5))
        .rounded_full()
        .text_xs()
        .line_height(relative(1.25))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(fg)
        .bg(bg)
        .child(text.into())
}

pub fn delay_color(delay: Option<u32>, cx: &App) -> Hsla {
    let t = cx.theme();
    match delay {
        None => t.danger,
        Some(d) if d < 300 => t.success,
        Some(d) if d < 800 => t.warning,
        Some(_) => t.danger,
    }
}

pub fn empty_state(
    icon: impl Into<Icon>,
    title: &str,
    hint: &str,
    action: Option<AnyElement>,
    cx: &App,
) -> Div {
    let t = cx.theme();
    v_flex()
        .w_full()
        .py_12()
        .px_4()
        .gap_2()
        .items_center()
        .justify_center()
        .child(
            div()
                .p_3()
                .rounded_full()
                .bg(selected_surface(cx, 0.12))
                .text_color(t.primary)
                .child(icon.into().size(dp(22.))),
        )
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_center()
                .child(title.to_string()),
        )
        .when(!hint.is_empty(), |d| {
            d.child(
                div()
                    .text_sm()
                    .text_color(t.muted_foreground)
                    .max_w(dp(460.))
                    .text_center()
                    .child(hint.to_string()),
            )
        })
        .when_some(action, |d, a| d.child(div().pt_2().child(a)))
}

pub fn fmt_bytes(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{b} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", UNITS[u])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

pub fn fmt_speed(b: u64) -> String {
    format!("{}/s", fmt_bytes(b))
}

pub fn fmt_span(secs: i64) -> String {
    let s = secs.abs();
    if s < 60 {
        t!("time.s", s)
    } else if s < 3600 {
        t!("time.m", s / 60)
    } else if s < 86400 {
        let (h, m) = (s / 3600, s % 3600 / 60);
        if m == 0 {
            t!("time.h", h)
        } else {
            t!("time.hm", h, m)
        }
    } else {
        t!("time.d", s / 86400)
    }
}

pub fn fmt_ago(ts: i64) -> String {
    let d = boxpilot_core::model::now_unix() - ts;
    if d < 45 {
        t!("time.just_now").to_string()
    } else {
        t!("time.ago", fmt_span(d))
    }
}

pub fn fmt_date(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y-%m-%d")
                .to_string()
        })
        .unwrap_or_default()
}

pub fn fmt_interval(min: u32) -> String {
    if min == 0 {
        t!("time.manual").to_string()
    } else {
        fmt_span(min as i64 * 60)
    }
}

pub fn mode_label(mode: boxpilot_core::model::ProxyMode) -> &'static str {
    use boxpilot_core::model::ProxyMode;
    match mode {
        ProxyMode::Rule => t!("mode.rule"),
        ProxyMode::Global => t!("mode.global"),
        ProxyMode::Direct => t!("mode.direct"),
    }
}

/// Display name for built-in outbound tags and curated service groups.
pub fn outbound_label(tag: &str) -> String {
    match tag {
        "Proxy" => t!("group.proxy").to_string(),
        "Auto" => t!("group.auto").to_string(),
        "direct" => t!("group.direct").to_string(),
        boxpilot_core::model::LOCAL_NODES_NAME => t!("local.title").to_string(),
        "AI Services" => t!("svc.ai").to_string(),
        "Bilibili" => t!("svc.bilibili").to_string(),
        "Apple CN" => t!("svc.apple").to_string(),
        "Microsoft CN" => t!("svc.microsoft").to_string(),
        "Overseas Sites" => t!("svc.overseas").to_string(),
        other => strip_flags(other),
    }
}

/// Removes flag emoji (regional-indicator pairs): Windows draws them as bare
/// letters, and the country badge already says where a node is.
fn strip_flags(name: &str) -> String {
    let is_flag = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c);
    if !name.chars().any(is_flag) {
        return name.to_string();
    }
    let cleaned: String = name.chars().filter(|c| !is_flag(*c)).collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        name.to_string()
    } else {
        cleaned
    }
}

fn mix(a: Hsla, b: Hsla, p: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let l = |x: f32, y: f32| x + (y - x) * p;
    gpui_kit::Rgba {
        r: l(a.r, b.r),
        g: l(a.g, b.g),
        b: l(a.b, b.b),
        a: l(a.a, b.a),
    }
    .into()
}

/// A soft-filled pill switch with a spring-eased circular knob. Focus,
/// Space/Enter and the accessibility role come from gpui-base's headless switch.
#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    checked: bool,
    tooltip: Option<SharedString>,
    on_change: Option<ToggleChange>,
}

type ToggleChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

impl Toggle {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            tooltip: None,
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let dark = t.is_dark();
        let (accent, on_accent, ring) = (t.primary, t.primary_foreground, t.ring);
        let checked = self.checked;
        let (white, black, clear) = (
            gpui_kit::white(),
            gpui_kit::black(),
            gpui_kit::transparent_black(),
        );
        // Track and knob dimensions in dp: 2 dp uniform inset on all four sides
        // (exact integer pixels at 100%, 150%, 200% DPI).
        let (w, h, size) = (38.0_f32, 22.0_f32, 18.0_f32);
        let pad = (h - size) / 2.0;
        let travel = w - size - pad * 2.0;
        let off_fill = if dark {
            white.opacity(0.23)
        } else {
            black.opacity(0.20)
        };
        let off_knob = if dark { white.opacity(0.94) } else { white };
        // Keep the circular knob crisp white across all coloured accents in both
        // light and dark mode; only switch to dark on near-white tracks (e.g.
        // dark-mode Graphite #EDEDED) so the knob stays clearly visible.
        let rgb = accent.to_rgb();
        let accent_luma = 0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b;
        let on_knob = if accent_luma > 0.78 { on_accent } else { white };
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus.is_focused(window);
        let child_id = |name: &'static str| {
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), name.into())
        };
        let on_change = self.on_change.clone();
        let tooltip = self.tooltip.clone();

        let knob = div()
            .flex_none()
            .size(dp(size))
            .rounded_full()
            .shadow_xs()
            .with_spring(
                child_id("knob"),
                SpringAnimation::new(anim::SNAPPY).to(checked),
                move |d, p| {
                    let p = p.0.clamp(0.0, 1.0);
                    d.ml(dp(pad + travel * p)).bg(mix(off_knob, on_knob, p))
                },
            );
        // Flex vertical centering inside a borderless pill guarantees the knob
        // stays dead-center at every DPI; focus renders as an outer ring.
        let track = h_flex()
            .flex_none()
            .items_center()
            .w(dp(w))
            .h(dp(h))
            .rounded_full()
            .child(knob)
            .with_spring(
                child_id("track"),
                SpringAnimation::new(anim::SNAPPY).to(checked),
                move |d, p| {
                    let p = p.0.clamp(0.0, 1.0);
                    d.bg(mix(off_fill, accent, p))
                },
            );
        let framed = div()
            .flex_none()
            .p(dp(1.5))
            .rounded_full()
            .border_1()
            .border_color(if focused { ring } else { clear })
            .child(track);
        gpui_kit::base::Switch::new(self.id.clone())
            .checked(checked)
            .track_focus(&focus)
            .when_some(tooltip.clone(), |s, label| s.accessibility_label(label))
            .when_some(on_change, |s, f| {
                s.on_change(move |next, _, window, cx| f(&next, window, cx))
            })
            .cursor_pointer()
            .child(framed)
            .when_some(tooltip, |s, text| {
                s.tooltip(move |window, cx| text_hint(text.clone(), window, cx))
            })
    }
}

// Light cards need their own opacity floor. Mica is already tinted by Windows,
// whereas Acrylic and host blur can sit directly on high-contrast content.
fn light_card_levels(glass: bool, frosted: bool) -> [f32; 5] {
    if frosted || (glass && cfg!(target_os = "macos")) {
        [1.00, 0.94, 0.86, 0.74, 0.57]
    } else if glass && cfg!(windows) {
        // Light Acrylic already has a neutral underlay below GPUI.
        [1.00, 0.73, 0.52, 0.39, 0.30]
    } else if glass {
        [1.00, 0.95, 0.88, 0.78, 0.68]
    } else {
        [1.00, 0.92, 0.81, 0.69, 0.53]
    }
}

pub fn surface(cx: &App) -> Hsla {
    use super::layout;
    let dark = cx.theme().is_dark();
    let white = gpui_kit::white();
    if !layout::translucent() {
        return white.opacity(if dark { 0.05 } else { 0.75 });
    }
    if !dark {
        return white.opacity(layout::pick_tier(light_card_levels(
            layout::is_glass(),
            layout::is_frosted(),
        )));
    }
    if layout::frosted_style() {
        return Hsla::from(gpui_kit::rgb(0x353539))
            .opacity(layout::pick_tier([1., 0.93, 0.85, 0.73, 0.55]));
    }
    let levels = if layout::is_glass() && cfg!(windows) {
        [0.080, 0.068, 0.054, 0.040, 0.028]
    } else if layout::is_glass() {
        [0.12, 0.105, 0.089, 0.073, 0.054]
    } else {
        [0.096, 0.088, 0.078, 0.065, 0.052]
    };
    white.opacity(layout::pick_tier(levels))
}

/// Replace the card fill with one pale accent tint. A near-transparent
/// primary fill alone would expose more wallpaper when the row is selected.
pub fn selected_surface(cx: &App, regular_alpha: f32) -> Hsla {
    let theme = cx.theme();
    if !theme.is_dark() && super::layout::translucent() {
        mix(gpui_kit::white(), theme.primary, 0.065)
    } else {
        theme.primary.opacity(regular_alpha)
    }
}

/// Human readable rule target (`proxy` / `direct` / `reject` / group name).
pub fn target_label(target: &str) -> String {
    match target.to_ascii_lowercase().as_str() {
        "proxy" => t!("target.proxy").to_string(),
        "direct" => t!("target.direct").to_string(),
        "reject" | "block" => t!("target.reject").to_string(),
        _ => outbound_label(target),
    }
}

/// Translates well-known core errors; others are shown as reported.
pub fn core_error_text(reason: &boxpilot_core::CoreFailure) -> String {
    use boxpilot_core::CoreFailure;
    match reason {
        CoreFailure::TunPermission => t!("err.tun_admin").to_string(),
        CoreFailure::Missing => t!("err.core_missing").to_string(),
        CoreFailure::Other(message) => message.clone(),
    }
}

/// Multi-select state for list pages (subscriptions, rule-sets).
#[derive(Default)]
pub struct Selection {
    pub active: bool,
    pub ids: std::collections::HashSet<String>,
}

impl Selection {
    pub fn toggle(&mut self, id: &str) {
        if !self.ids.remove(id) {
            self.ids.insert(id.to_string());
        }
    }

    /// Drops ids that no longer exist.
    pub fn retain(&mut self, existing: &[String]) {
        self.ids.retain(|id| existing.contains(id));
    }

    /// Selected ids in display order.
    pub fn ordered(&self, order: &[String]) -> Vec<String> {
        order
            .iter()
            .filter(|id| self.ids.contains(*id))
            .cloned()
            .collect()
    }
}

type Action = Rc<dyn Fn(&mut Window, &mut App)>;
type BulkToggle = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// What the selection toolbar does; each closure acts on the current selection.
pub struct BulkOps {
    pub select_all: BulkToggle,
    pub enable: BulkToggle,
    pub update: Action,
    pub delete: Action,
    pub done: Action,
}

/// Page-header actions shown while selecting.
pub fn bulk_actions(count: usize, all: bool, ops: BulkOps, cx: &App) -> Vec<AnyElement> {
    use gpui_kit::component::Disableable as _;
    let muted = cx.theme().muted_foreground;
    let BulkOps {
        select_all,
        enable,
        update,
        delete,
        done,
    } = ops;
    let disable = enable.clone();
    vec![
        h_flex()
            .items_center()
            .text_sm()
            .line_height(relative(1.35))
            .text_color(muted)
            .child(t!("bulk.selected", count))
            .into_any_element(),
        btn("bulk-all")
            .small()
            .ghost()
            .label(if all {
                t!("btn.select_none")
            } else {
                t!("btn.select_all")
            })
            .on_click(move |_, window, cx| select_all(!all, window, cx))
            .into_any_element(),
        btn("bulk-enable")
            .small()
            .label(t!("btn.enable"))
            .disabled(count == 0)
            .on_click(move |_, window, cx| enable(true, window, cx))
            .into_any_element(),
        btn("bulk-disable")
            .small()
            .label(t!("btn.disable"))
            .disabled(count == 0)
            .on_click(move |_, window, cx| disable(false, window, cx))
            .into_any_element(),
        btn("bulk-update")
            .small()
            .icon(gpui_kit::component::IconName::RefreshCw)
            .label(t!("btn.update"))
            .disabled(count == 0)
            .on_click(move |_, window, cx| update(window, cx))
            .into_any_element(),
        btn("bulk-delete")
            .small()
            .danger()
            .icon(extra_icon(gpui_kit::assets::IconName::Trash))
            .label(t!("btn.delete"))
            .disabled(count == 0)
            .on_click(move |_, window, cx| delete(window, cx))
            .into_any_element(),
        btn("bulk-done")
            .small()
            .primary()
            .label(t!("btn.done"))
            .on_click(move |_, window, cx| done(window, cx))
            .into_any_element(),
    ]
}

/// One measurement on a node card.
#[derive(Clone, Copy)]
pub enum Metric {
    Untested,
    Testing,
    Failed,
    Ms(u32),
    Speed(u64),
}

/// A small clickable value: shows the result, runs its test on click.
pub fn metric_chip(
    id: SharedString,
    icon: Lucide,
    value: Metric,
    tip: &'static str,
    cx: &App,
    on_test: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let t = cx.theme();
    let (text, color) = match value {
        Metric::Untested => ("—".to_string(), t.muted_foreground),
        Metric::Testing => ("…".to_string(), t.muted_foreground),
        Metric::Failed => (t!("latency.timeout").to_string(), t.danger),
        Metric::Ms(ms) => (format!("{ms} ms"), delay_color(Some(ms), cx)),
        Metric::Speed(b) => (fmt_speed(b), t.foreground),
    };
    div()
        .id(id)
        .flex_none()
        .px_1()
        .py_0p5()
        .rounded(dp(4.))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .cursor_pointer()
        .hover(|d| d.bg(t.muted))
        .tooltip(move |window, cx| text_hint(tip, window, cx))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_test(window, cx);
        })
        .child(
            h_flex()
                .gap_1()
                .items_center()
                .line_height(relative(1.3))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .text_color(t.muted_foreground)
                        .child(extra_icon(icon).xsmall()),
                )
                .child(text),
        )
}

/// A two-letter country code; hovering tells where it came from.
pub fn country_badge(c: &Country, id: SharedString, cx: &App) -> impl IntoElement + use<> {
    let t = cx.theme();
    let tip: SharedString = match &c.origin {
        Origin::Name => t!("geo.from_name").into(),
        Origin::Ip(ip) => t!("geo.from_ip", ip).into(),
        Origin::Exit(ip) => t!("geo.from_exit", ip).into(),
    };
    h_flex()
        .id(id)
        .flex_none()
        .items_center()
        .justify_center()
        .px_1p5()
        .py(dp(1.5))
        .rounded(dp(4.))
        .border_1()
        .border_color(t.border)
        .bg(t.muted)
        .text_xs()
        .line_height(relative(1.0))
        .font_family(t.mono_font_family.clone())
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.muted_foreground)
        .tooltip(move |window, cx| text_hint(tip.clone(), window, cx))
        .child(c.code.clone())
}

#[cfg(test)]
mod glass_tests {
    #[cfg(windows)]
    #[test]
    fn acrylic_balances_the_canvas_and_cards_over_dark_applications() {
        let levels = super::light_card_levels(true, false);
        let mut last = 256.0;
        for (tier, alpha) in levels.iter().enumerate() {
            let brush = crate::frosted::acrylic_tint(tier);
            // DWM Acrylic sampled over a dark application in the regression screenshot.
            let canvas = 143.0 + (f32::from(brush.G) - 143.0) * f32::from(brush.A) / 255.0;
            let card = canvas + (255.0 - canvas) * alpha;
            assert!(canvas < last);
            assert!(card >= 188.0);
            if tier == 2 {
                assert!((200.0..=222.0).contains(&canvas));
                assert!((15.0..=30.0).contains(&(card - canvas)));
            }
            last = canvas;
        }
    }

    #[test]
    fn light_materials_keep_distinct_opacity_tiers() {
        for (glass, frosted) in [(false, false), (true, false), (true, true)] {
            let levels = super::light_card_levels(glass, frosted);
            assert!(levels.windows(2).all(|pair| pair[0] > pair[1]));
            assert!(levels[0] <= 1.0 && levels[4] >= 0.28);
            if glass && !frosted && !cfg!(any(windows, target_os = "macos")) {
                assert!(levels[4] >= 0.65);
            }
        }
    }
}
