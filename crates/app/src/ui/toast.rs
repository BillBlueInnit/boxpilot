//! Shadow-free Fluent toast notifications.
//!
//! `gpui-component`'s built-in `Notification` hardcodes blurred `BoxShadow`
//! layers (`toast_shadow`) that ignore `theme.shadow = false`. On Windows 11
//! translucent backdrops (Mica / Acrylic / Frosted), GPUI's DirectX swapchain
//! composites blurred shadows over translucent cards as a visible light halo.
//! Rendering our own opaque, border-only toasts eliminates the halo completely
//! while keeping toasts above both pages and modal dialogs via `deferred`.

use std::time::Duration;

use gpui_kit::AnimationExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, App, Context, ElementId, Entity, Global, MouseButton, SharedString, WeakEntity,
    Window, div, px, rems, rgb,
};

use super::chrome;
use super::layout::dp;
use super::widgets::btn;

const MAX_TOASTS: usize = 5;
const TICK_INTERVAL: Duration = Duration::from_millis(50);
const AUTO_HIDE_DURATION: Duration = Duration::from_secs(5);
const ENTER_DURATION: Duration = Duration::from_millis(180);
const EXIT_DURATION: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Plain,
    Info,
    Success,
    Warning,
    Error,
}

struct ToastItem {
    id: u64,
    kind: ToastKind,
    message: SharedString,
    remaining: Duration,
    closing: bool,
    close_elapsed: Duration,
}

struct GlobalToastHost(WeakEntity<ToastHost>);

impl Global for GlobalToastHost {}

pub struct ToastHost {
    items: Vec<ToastItem>,
    next_id: u64,
    hovered: bool,
    tick_running: bool,
}

impl ToastHost {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            next_id: 1,
            hovered: false,
            tick_running: false,
        }
    }

    pub fn register_global(host: &Entity<Self>, cx: &mut App) {
        cx.set_global(GlobalToastHost(host.downgrade()));
    }

    fn push(
        &mut self,
        kind: ToastKind,
        message: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.items.push(ToastItem {
            id,
            kind,
            message,
            remaining: AUTO_HIDE_DURATION,
            closing: false,
            close_elapsed: Duration::ZERO,
        });
        while self.items.len() > MAX_TOASTS {
            self.items.remove(0);
        }
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn dismiss(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.items.iter_mut().find(|t| t.id == id) {
            if !item.closing {
                item.closing = true;
                item.close_elapsed = Duration::ZERO;
                self.ensure_ticker(window, cx);
                cx.notify();
            }
        }
    }

    fn ensure_ticker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tick_running {
            return;
        }
        self.tick_running = true;
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK_INTERVAL).await;
                let keep_going = this.update(cx, |host, cx| host.tick(cx)).unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        for item in &mut self.items {
            if item.closing {
                item.close_elapsed = item.close_elapsed.saturating_add(TICK_INTERVAL);
            } else if !self.hovered {
                item.remaining = item.remaining.saturating_sub(TICK_INTERVAL);
                if item.remaining.is_zero() {
                    item.closing = true;
                    item.close_elapsed = Duration::ZERO;
                    changed = true;
                }
            }
        }
        let before = self.items.len();
        self.items
            .retain(|item| !item.closing || item.close_elapsed < EXIT_DURATION);
        if self.items.len() != before {
            changed = true;
        }
        if self.items.is_empty() {
            self.hovered = false;
            self.tick_running = false;
        }
        if changed {
            cx.notify();
        }
        self.tick_running
    }
}

fn push_global(
    kind: ToastKind,
    message: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) {
    let msg: SharedString = message.into();
    let Some(host) = cx
        .try_global::<GlobalToastHost>()
        .and_then(|g| g.0.upgrade())
    else {
        return;
    };
    host.update(cx, |host, cx| host.push(kind, msg, window, cx));
}

pub fn show(kind: ToastKind, message: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push_global(kind, message, window, cx);
}

pub fn info(message: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push_global(ToastKind::Plain, message, window, cx);
}

pub fn success(message: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push_global(ToastKind::Success, message, window, cx);
}

pub fn warning(message: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push_global(ToastKind::Warning, message, window, cx);
}

pub fn error(message: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push_global(ToastKind::Error, message, window, cx);
}

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

impl Render for ToastHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.items.is_empty() {
            return div().absolute().into_any_element();
        }

        let t = cx.theme();
        let dark = t.is_dark();
        // Both fill and 1px border are 100% opaque with zero BoxShadow so GPUI's
        // DirectX swapchain never produces a translucent halo over underlying cards.
        let bg = t.popover;
        let border: gpui_kit::Hsla = rgb(if dark { 0x3A3D45 } else { 0xE4E5E9 }).into();
        let fg = t.popover_foreground;
        let radius = t.radius_lg;
        let (info_c, success_c, warn_c, danger_c) = (t.info, t.success, t.warning, t.danger);
        let max_w = (window.viewport_size().width - dp(32.0)).max(dp(180.0));

        let cards = self.items.iter().map(|item| {
            let id = item.id;
            let closing = item.closing;
            let icon = match item.kind {
                ToastKind::Plain => None,
                ToastKind::Info => Some(Icon::new(IconName::Info).small().text_color(info_c)),
                ToastKind::Success => Some(
                    Icon::new(IconName::CircleCheck)
                        .small()
                        .text_color(success_c),
                ),
                ToastKind::Warning => Some(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .text_color(warn_c),
                ),
                ToastKind::Error => Some(Icon::new(IconName::CircleX).small().text_color(danger_c)),
            };
            let group_name: SharedString = format!("bp-toast-grp-{id}").into();
            let anim_id = ElementId::NamedInteger(
                if closing {
                    "bp-toast-out".into()
                } else {
                    "bp-toast-in".into()
                },
                id,
            );

            h_flex()
                .id(ElementId::NamedInteger("bp-toast".into(), id))
                .group(group_name.clone())
                .occlude()
                .relative()
                .w_full()
                .items_start()
                .gap_2p5()
                .py_2p5()
                .pl_3p5()
                .pr_2p5()
                .rounded(radius)
                .bg(bg)
                .border_1()
                .border_color(border)
                .text_color(fg)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.dismiss(id, window, cx);
                    }),
                )
                .when_some(icon, |d, icon| {
                    d.child(
                        div()
                            .flex_none()
                            .h(rems(1.25))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .line_height(rems(1.25))
                        .child(item.message.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .h(rems(1.25))
                        .flex()
                        .items_center()
                        .opacity(0.65)
                        .group_hover(group_name, |d| d.opacity(1.0))
                        .child(
                            btn(ElementId::NamedInteger("bp-toast-close".into(), id))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.dismiss(id, window, cx);
                                })),
                        ),
                )
                .with_animation(
                    anim_id,
                    Animation::new(if closing {
                        EXIT_DURATION
                    } else {
                        ENTER_DURATION
                    })
                    .with_easing(ease_out_cubic),
                    move |el, delta| {
                        if closing {
                            let opacity = (1.0 - delta).clamp(0.0, 1.0);
                            el.opacity(opacity).top(px(-8.0 * delta))
                        } else {
                            let opacity = delta.clamp(0.0, 1.0);
                            el.opacity(opacity).top(px(-10.0 * (1.0 - delta)))
                        }
                    },
                )
        });

        v_flex()
            .id("bp-toast-stack")
            .absolute()
            .top(dp(chrome::CAPTION_H + 12.0))
            .right(dp(16.0))
            .w(dp(360.0))
            .max_w(max_w)
            .gap_2()
            .on_hover(cx.listener(|this, hovered, _, _| {
                this.hovered = *hovered;
            }))
            .children(cards)
            .into_any_element()
    }
}
