#![allow(dead_code)]

use std::cell::Cell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    canvas, ease_in_out, ease_out_quint, px, Animation, AnimationElement, AnimationExt, App,
    ElementId, Entity, InteractiveElement, MouseButton, ParentElement, Pixels, SpringConfig,
    SpringState, Styled, Window,
};

/// Standard motion durations for UI transitions.
pub const CONTROL: Duration = Duration::from_millis(110);
pub const QUICK: Duration = Duration::from_millis(140);
pub const BASE: Duration = Duration::from_millis(220);
pub const SLOW: Duration = Duration::from_millis(320);
pub const ENTRANCE_EXTRA: Duration = Duration::from_millis(60);

pub const ENTRANCE_BLUR: Pixels = px(1.5);
pub const ENTRANCE_ZOOM: f32 = 0.018;
pub const PRESS_SCALE: f32 = 0.96;
pub const PRESS_SCALE_CARD: f32 = 0.978;
const PRESS_REACH: Pixels = px(120.);
const SCALE_REST: f32 = 1e-4;
const PRESS_LANDED: f32 = 0.85;
const STEP_STALL: Duration = Duration::from_millis(64);
const STAGGER_STEP_MS: u64 = 28;
const MAX_STAGGER_INDEX: u64 = 8;

/// Shared physical spring presets.
pub enum Springs {}

impl Springs {
    pub const RESPONSIVE: SpringConfig = SpringConfig::new(360., 38., 1.);
    pub const SETTLE: SpringConfig = SpringConfig::new(160., 17., 1.);
    pub const PRESS: SpringConfig = spring(0.10, 0.);
    pub const RELEASE: SpringConfig = spring(0.25, 0.15);
    pub const RESIZE: SpringConfig = spring(0.18, 0.);
    pub const SWAP_IN: SpringConfig = spring(0.30, 0.);
    pub const SWAP_OUT: SpringConfig = spring(0.24, 0.);
    pub const FLIGHT: SpringConfig = spring(0.42, 0.);
    pub const UNFOLD: SpringConfig = spring(0.33, 0.20);

    pub const fn shell() -> SpringConfig {
        spring(0.30, 0.)
    }
}

/// Constructs a spring from perceptual duration (seconds) and bounce [0..1).
pub const fn spring(duration: f32, bounce: f32) -> SpringConfig {
    let omega = TAU / duration;
    SpringConfig::new(omega * omega, 2. * (1. - bounce) * omega, 1.)
}

pub fn ease_out_expo(progress: f32) -> f32 {
    if progress >= 1. {
        1.
    } else {
        1. - 2f32.powf(-10. * progress)
    }
}

pub fn entrance_span() -> Duration {
    BASE + ENTRANCE_EXTRA
}

fn entrance() -> Animation {
    Animation::new(entrance_span()).with_easing(ease_out_expo)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Control,
    Quick,
    Base,
    Slow,
}

impl Motion {
    pub fn span(self) -> Duration {
        match self {
            Self::Control => CONTROL,
            Self::Quick => QUICK,
            Self::Base => BASE,
            Self::Slow => SLOW,
        }
    }

    pub fn animation(self) -> Animation {
        let animation = Animation::new(self.span());
        match self {
            Self::Control | Self::Base => animation.with_easing(ease_in_out),
            Self::Quick | Self::Slow => animation.with_easing(ease_out_quint()),
        }
    }
}

/// Spring state stepper for smooth frame-by-frame motion.
pub struct Sprung {
    state: SpringState,
    beat: Option<Instant>,
}

impl Sprung {
    pub fn at(position: f32) -> Self {
        Self {
            state: SpringState {
                position,
                velocity: 0.,
            },
            beat: None,
        }
    }

    pub fn position(&self) -> f32 {
        self.state.position
    }

    pub fn jump(&mut self, position: f32) {
        *self = Self::at(position);
    }

    pub fn follow(
        &mut self,
        target: f32,
        config: SpringConfig,
        epsilon: f32,
        window: &Window,
        cx: &App,
    ) -> f32 {
        if cx.reduce_motion() || config.is_settled(self.state, target, epsilon) {
            self.jump(target);
            return target;
        }
        let now = Instant::now();
        let elapsed = self.beat.map_or(Duration::ZERO, |beat| {
            now.duration_since(beat).min(STEP_STALL)
        });
        self.beat = Some(now);
        self.state = config.step(self.state, target, elapsed.as_secs_f32());
        if config.is_settled(self.state, target, epsilon) {
            self.jump(target);
        } else {
            window.request_animation_frame();
        }
        self.state.position
    }
}

struct Held {
    down: bool,
    landing: bool,
    scale: Sprung,
    length: Rc<Cell<Pixels>>,
    _activation: gpui::Subscription,
}

fn sized_depth(depth: f32, length: Pixels) -> f32 {
    let l = length.to_f64() as f32;
    let reach = PRESS_REACH.to_f64() as f32;
    if l <= reach || l <= 0. {
        depth
    } else {
        1. - (1. - depth) * (reach / l)
    }
}

/// Paint-only spring press-and-release animation.
pub trait Pressing: InteractiveElement + Styled + ParentElement + Sized {
    fn pressing(
        self,
        id: impl Into<ElementId>,
        depth: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let base_id: ElementId = id.into();
        let key = ElementId::NamedChild(Arc::new(base_id), "press".into());
        let held = window.use_keyed_state(key, cx, |window, cx| {
            let activation = cx.observe_window_activation(window, |held: &mut Held, window, cx| {
                if !window.is_window_active() && (held.down || held.landing) {
                    held.down = false;
                    held.landing = false;
                    cx.notify();
                }
            });
            Held {
                down: false,
                landing: false,
                scale: Sprung::at(1.),
                length: Rc::default(),
                _activation: activation,
            }
        });

        let length = held.read(cx).length.clone();
        let depth = sized_depth(depth, length.get());
        let scale = held.update(cx, |held, cx| {
            let (target, config) = if held.down || held.landing {
                (depth, Springs::PRESS)
            } else {
                (1., Springs::RELEASE)
            };
            let scale = held.scale.follow(target, config, SCALE_REST, window, cx);
            if held.landing && 1. - scale >= (1. - depth) * PRESS_LANDED {
                held.landing = false;
                if !held.down {
                    window.request_animation_frame();
                }
            }
            scale
        });

        let release = |held: &Entity<Held>, cx: &mut App| {
            if held.read(cx).down {
                held.update(cx, |held, cx| {
                    held.down = false;
                    cx.notify();
                });
            }
        };
        let (down, up, out, moved, exited) =
            (held.clone(), held.clone(), held.clone(), held.clone(), held);

        let element = if (scale - 1.).abs() > SCALE_REST {
            self.layer_scale(scale)
        } else {
            self
        };

        element
            .child(
                canvas(
                    move |bounds, _, _| length.set(bounds.size.width.max(bounds.size.height)),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                down.update(cx, |held, cx| {
                    held.down = true;
                    held.landing = true;
                    let at = held.scale.position();
                    held.scale.jump(at);
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| release(&up, cx))
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| release(&out, cx))
            .on_mouse_move(move |event, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    release(&moved, cx);
                }
            })
            .on_mouse_exit(move |_, _, cx| release(&exited, cx))
    }
}

impl<E: InteractiveElement + Styled + ParentElement> Pressing for E {}

/// Zoom + subtle micro-blur entrance helper.
pub trait Veiled: Styled + Sized {
    fn veiled(self, hidden: f32) -> Self {
        let hidden = hidden.clamp(0., 1.);
        self.layer_scale(1. - ENTRANCE_ZOOM * hidden)
            .blur(ENTRANCE_BLUR * hidden)
    }

    fn entering(self, hidden: f32) -> Self {
        self.veiled(hidden).opacity(1. - hidden.clamp(0., 1.))
    }
}

impl<E: Styled> Veiled for E {}

/// Opacity-only fade (safe for backdrop_blur surfaces so the renderer keeps the blur!).
pub trait Fading: Sized {
    fn fading(self, id: impl Into<ElementId>) -> AnimationElement<Self>;
}

impl<E: Styled + IntoElement + 'static> Fading for E {
    fn fading(self, id: impl Into<ElementId>) -> AnimationElement<Self> {
        self.with_animation(id, entrance(), |element, delta| {
            element.opacity(delta.clamp(0., 1.))
        })
    }
}

/// Full entrance animation: zoom + subtle blur + opacity fade on `ease_out_expo`.
pub trait Rising: Sized {
    fn rising(self, id: impl Into<ElementId>) -> AnimationElement<Self>;
    fn rising_staggered(self, id: impl Into<ElementId>, index: usize) -> AnimationElement<Self>;
}

impl<E: Styled + IntoElement + 'static> Rising for E {
    fn rising(self, id: impl Into<ElementId>) -> AnimationElement<Self> {
        self.with_animation(id, entrance(), |element, delta| {
            element.entering(1. - delta)
        })
    }

    fn rising_staggered(self, id: impl Into<ElementId>, index: usize) -> AnimationElement<Self> {
        let clamped = (index as u64).min(MAX_STAGGER_INDEX);
        let delay = clamped * STAGGER_STEP_MS;
        let total = entrance_span() + Duration::from_millis(delay);
        let delay_frac = delay as f32 / total.as_secs_f32().max(0.001);
        let anim = Animation::new(total);

        self.with_animation(id, anim, move |element, raw_t| {
            let local = ((raw_t - delay_frac) / (1. - delay_frac).max(0.001)).clamp(0., 1.);
            let eased = ease_out_expo(local);
            element.entering(1. - eased)
        })
    }
}

pub trait MotionExt: Styled + AnimationExt + Sized {
    fn fade_in(self, id: impl Into<ElementId>, motion: Motion) -> AnimationElement<Self> {
        self.with_animation(id, motion.animation(), |this, delta| {
            this.opacity(delta.clamp(0., 1.))
        })
    }
}

impl<T: Styled + gpui::Element> MotionExt for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_helper_produces_positive_stiffness_and_damping() {
        let cfg = spring(0.25, 0.15);
        assert!(cfg.stiffness > 0.0);
        assert!(cfg.damping > 0.0);
        assert!(cfg.mass > 0.0);
    }

    #[test]
    fn motion_durations_are_ordered() {
        assert!(CONTROL <= QUICK);
        assert!(QUICK < BASE);
        assert!(BASE < SLOW);
    }
}
