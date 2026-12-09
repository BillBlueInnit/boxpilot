//! Smooth scrolling for any GPUI scroll container.
//!
//! GPUI applies wheel deltas instantly. This wrapper watches the container's
//! [`gpui_kit::ScrollHandle`]: whenever the offset jumps (wheel notch, keyboard, scrollbar,
//! programmatic scroll), the jump becomes the new *target* and the visible
//! offset follows it on a critically damped spring. Consecutive notches add to
//! the target, so a fast spin travels the full distance.
//!
//! Direct manipulation is never smoothed: dragging the scrollbar thumb and
//! precision touchpads (whose deltas are already continuous) track 1:1.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::component::scroll::{Scrollbar, ScrollbarAxis, ScrollbarHandle};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseUpEvent, Pixels,
    Point, ScrollWheelEvent, SpringConfig, SpringState, Window, point, px,
};
use gpui_kit::{Div, div};

/// Width of the scrollbar strip at the right edge: presses there drag the thumb.
const SCROLLBAR_ZONE: f32 = 18.0;

/// ζ = 1.0 (critically damped): fast, no overshoot past the scroll target.
const SCROLL_SPRING: SpringConfig = SpringConfig::new(520.0, 45.6, 1.0);
/// Distance (px) under which the spring is considered settled.
const EPSILON: f32 = 0.35;

pub struct SmoothScroll<H> {
    id: ElementId,
    handle: H,
    child: Option<AnyElement>,
}

/// Wraps `child`, a scroll container tracking `handle`, with spring smoothing.
pub fn smooth_scroll<H: ScrollbarHandle + Clone>(
    id: impl Into<ElementId>,
    handle: &H,
    child: impl IntoElement,
) -> SmoothScroll<H> {
    SmoothScroll {
        id: id.into(),
        handle: handle.clone(),
        child: Some(child.into_any_element()),
    }
}

#[derive(Clone, Copy)]
struct Axis {
    spring: SpringState,
    target: f32,
}

struct State {
    x: Axis,
    y: Axis,
    /// The offset this element last wrote; anything else is a new jump.
    written: Point<Pixels>,
    updated: Instant,
    /// The last wheel event came from a precision touchpad.
    precise: Rc<Cell<bool>>,
    /// The scrollbar thumb or track is being pressed.
    dragging: Rc<Cell<bool>>,
}

impl<H: ScrollbarHandle + Clone> IntoElement for SmoothScroll<H> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

fn step(axis: &mut Axis, jump: f32, min: f32, dt: f32) -> bool {
    if jump != 0.0 {
        axis.target = (axis.target + jump).clamp(min, 0.0);
    } else {
        axis.target = axis.target.clamp(min, 0.0);
    }
    axis.spring = SCROLL_SPRING.step(axis.spring, axis.target, dt);
    let settled =
        (axis.spring.position - axis.target).abs() < EPSILON && axis.spring.velocity.abs() < 5.0;
    if settled {
        axis.spring = SpringState {
            position: axis.target,
            velocity: 0.0,
        };
    }
    settled
}

impl<H: ScrollbarHandle + Clone> Element for SmoothScroll<H> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = (Rc<Cell<bool>>, Rc<Cell<bool>>);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("request_layout runs once");
        (child.request_layout(window, cx), child)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let handle = self.handle.clone();
        let reduce_motion = cx.reduce_motion();
        let (flags, scrolled) =
            window.with_element_state(id.unwrap(), |state: Option<State>, window| {
                let now = Instant::now();
                let actual = handle.offset();
                let max = handle.content_size() - handle.viewport_bounds().size;
                let mut state = state.unwrap_or_else(|| State {
                    x: Axis {
                        spring: SpringState {
                            position: actual.x.as_f32(),
                            velocity: 0.0,
                        },
                        target: actual.x.as_f32(),
                    },
                    y: Axis {
                        spring: SpringState {
                            position: actual.y.as_f32(),
                            velocity: 0.0,
                        },
                        target: actual.y.as_f32(),
                    },
                    written: actual,
                    updated: now,
                    precise: Rc::default(),
                    dragging: Rc::default(),
                });
                let jump = actual - state.written;
                let scrolled = jump != Point::default();
                let dt = now
                    .duration_since(state.updated)
                    .as_secs_f32()
                    .min(1.0 / 20.0);
                let settled_x = step(
                    &mut state.x,
                    jump.x.as_f32(),
                    -max.width.as_f32().max(0.),
                    dt,
                );
                let settled_y = step(
                    &mut state.y,
                    jump.y.as_f32(),
                    -max.height.as_f32().max(0.),
                    dt,
                );
                let direct = state.precise.get() || state.dragging.get();
                if reduce_motion || (direct && scrolled) {
                    state.x.spring = SpringState {
                        position: state.x.target,
                        velocity: 0.0,
                    };
                    state.y.spring = SpringState {
                        position: state.y.target,
                        velocity: 0.0,
                    };
                } else if !(settled_x && settled_y) {
                    window.request_animation_frame();
                }
                let visual = point(px(state.x.spring.position), px(state.y.spring.position));
                if actual != visual {
                    handle.set_offset(visual);
                }
                state.written = visual;
                state.updated = now;
                let flags = (state.precise.clone(), state.dragging.clone());
                ((flags, scrolled), state)
            });
        // Dismiss any open dropdown/popover as soon as its underlying scroll
        // container moves so menus never float orphaned away from their trigger.
        if scrolled && gpui_kit::base::GlobalState::is_in_deferred_context(cx) {
            window.defer(cx, |window, cx| {
                window.dispatch_action(Box::new(gpui_kit::base::actions::Cancel), cx);
            });
        }
        child.prepaint(window, cx);
        flags
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        (precise, dragging): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
        let precise = precise.clone();
        window.on_mouse_event(move |e: &ScrollWheelEvent, phase, _, _| {
            if phase == DispatchPhase::Capture && bounds.contains(&e.position) {
                precise.set(e.delta.precise());
            }
        });
        let pressing = dragging.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, _, _| {
            if phase == DispatchPhase::Capture
                && e.button == MouseButton::Left
                && bounds.contains(&e.position)
                && e.position.x >= bounds.right() - px(SCROLLBAR_ZONE)
            {
                pressing.set(true);
            }
        });
        let released = dragging.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, _| {
            if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                released.set(false);
            }
        });
    }
}

/// Puts a scrollbar beside `scroller` as an overlay, the way gpui-component
/// mounts it: the bar measures its own (non-scrolling) box as the viewport.
/// Size the returned container like the scroll area it replaces.
pub fn with_scrollbar<H: ScrollbarHandle + Clone + 'static>(
    id: impl Into<ElementId>,
    handle: &H,
    scroller: impl IntoElement,
) -> Div {
    div().relative().flex().flex_col().child(scroller).child(
        div().absolute().inset_0().child(
            Scrollbar::new(handle)
                .id(id)
                .axis(ScrollbarAxis::Vertical)
                .viewport_from_layout(),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulate(jumps: &[(usize, f32)], frames: usize) -> Vec<f32> {
        let mut axis = Axis {
            spring: SpringState::default(),
            target: 0.0,
        };
        (0..frames)
            .map(|f| {
                let jump = jumps
                    .iter()
                    .filter(|(at, _)| *at == f)
                    .map(|(_, d)| d)
                    .sum();
                step(&mut axis, jump, -10_000.0, 1.0 / 60.0);
                axis.spring.position
            })
            .collect()
    }

    #[test]
    fn notches_accumulate_without_overshoot() {
        // Two wheel notches 2 frames apart: travel the full 240 px.
        let path = simulate(&[(0, -120.0), (2, -120.0)], 40);
        assert!(
            path.windows(2).all(|w| w[1] <= w[0] + 1e-3),
            "monotonic: {path:?}"
        );
        assert!(path.iter().all(|p| *p >= -240.0 - 0.01), "no overshoot");
        // Visibly animated: the first frame covers only part of the distance...
        assert!(
            path[0] > -120.0 && path[0] < -5.0,
            "first frame {}",
            path[0]
        );
        // ...is nearly there after a quarter second and settled by half a second.
        assert!((path[15] + 240.0).abs() < 10.0, "at 250 ms: {}", path[15]);
        assert_eq!(path[30], -240.0);
    }

    #[test]
    fn clamps_to_content_bounds() {
        let mut axis = Axis {
            spring: SpringState::default(),
            target: 0.0,
        };
        for _ in 0..30 {
            step(&mut axis, 50.0, -300.0, 1.0 / 60.0);
        }
        assert_eq!(axis.target, 0.0);
        assert!(axis.spring.position <= 0.0);
    }
}
