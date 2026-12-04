// Ported from the owner's glass shader (private) @ 8bba8d9: shader.ts (`FRAG`'s tap pulse `reach` and `fade`, and the
// held-touch bloom's `uTouch`) and engine.ts (`touch.s` easing at 22 and 5.5 per second, `touch.reach` growing 520 px
// a second from 34 px, the press handlers). The owner's own code, Apache-2.0, see third_party/owner-glass/PORTED.md.
//
// Dropped: the second pulse mode (a travelling ring that bends the surface, `uRipple`), the held touch's breathing and
// swells (`sin(uTime * 3.6)`: the material has one bloom), the lamp, and the global pulse list (a material has one
// glow slot: the brighter of the held touch and the newest tap shows).

//! G13: glow, light from within where a press lands. A pressable part whose material is a backdrop
//! ([`BackdropMaterial::glow_at`]) lights under the finger while it is held, with the light spreading for as long as
//! it stays, and blooms once more when it lets go (a tap). The curves are the owner's; this file holds them as pure
//! functions, the per-part state that steps them, and the wiring that puts a press on a part. Frames are asked for
//! only while light shows. See docs/widgets-glass.md.

use gpui::{
    App, Backdrop, BackdropMaterial, Bounds, ElementId, Entity, InteractiveElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Styled, Window,
    canvas, point, px,
};
use web_time::Instant;

/// A tap's light (`shader.ts`): it starts `TAP_REACH` wide and spreads `REACH_SPEED` px a second, and fades as
/// `e^(-TAP_DECAY·age)` after a `TAP_RAMP` s rise.
const TAP_REACH: f32 = 46.;
const REACH_SPEED: f32 = 520.;
const TAP_DECAY: f32 = 3.4;
const TAP_RAMP: f32 = 0.05;
/// The held touch's light (`engine.ts`): it eases to 1 at `HELD_RISE` a second and back at `HELD_FALL`, and spreads
/// from `HELD_START` at `REACH_SPEED` up to `HELD_MAX`; below `HELD_OFF` it is gone.
const HELD_START: f32 = 34.;
const HELD_MAX: f32 = 900.;
const HELD_RISE: f32 = 22.;
const HELD_FALL: f32 = 5.5;
const HELD_OFF: f32 = 0.004;
/// A press's tap, in the shader's `pulse(x, y, strength)` units: 1 is a firm tap.
const TAP_STRENGTH: f32 = 1.;

/// A tap's light `age` seconds after it landed, at `strength`: (radius in px, intensity).
pub(crate) fn tap(age: f32, strength: f32) -> (f32, f32) {
    let ramp = (age / TAP_RAMP).clamp(0., 1.);
    let smooth = ramp * ramp * (3. - 2. * ramp);
    (
        TAP_REACH + REACH_SPEED * age,
        strength * (-TAP_DECAY * age).exp() * smooth,
    )
}

/// Whether a finger is on the part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Finger {
    Up,
    Down,
}

/// The held touch's light: how lit (`s`) and how far it has spread (`reach`, px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held {
    pub s: f32,
    pub reach: f32,
}

impl Held {
    pub(crate) const OFF: Held = Held {
        s: 0.,
        reach: HELD_START,
    };

    /// One frame of `dt` seconds with the finger `finger`: the light comes up at once and goes down more slowly, and
    /// spreads at a steady pace while it shows.
    pub(crate) fn step(self, finger: Finger, dt: f32) -> Held {
        let (target, rate) = match finger {
            Finger::Down => (1., HELD_RISE),
            Finger::Up => (0., HELD_FALL),
        };
        let s = self.s + (target - self.s) * (1. - (-dt * rate).exp());
        let reach = match s > HELD_OFF {
            true => (self.reach + dt * REACH_SPEED).min(HELD_MAX),
            false => self.reach,
        };
        Held { s, reach }
    }
}

/// One tap's place and start.
#[derive(Clone, Copy)]
struct Tap {
    at: Point<Pixels>,
    since: Instant,
}

/// What the material shows this frame: where (from the part's top-left), how wide, how bright.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlowFrame {
    pub at: Point<Pixels>,
    pub radius: f32,
    pub intensity: f32,
}

/// A pressable glass part's light, kept in keyed state.
pub(crate) struct Glow {
    /// The part's bounds as last painted (a probe canvas records them): presses arrive in window coordinates.
    bounds: Bounds<Pixels>,
    finger: Finger,
    /// Window position of the finger, kept after it lifts while the held light fades.
    at: Point<Pixels>,
    held: Held,
    taps: Vec<Tap>,
    last: Option<Instant>,
}

impl Glow {
    fn new() -> Self {
        Glow {
            bounds: Bounds::default(),
            finger: Finger::Up,
            at: Point::default(),
            held: Held::OFF,
            taps: Vec::new(),
            last: None,
        }
    }

    fn press(&mut self, at: Point<Pixels>) {
        self.finger = Finger::Down;
        self.at = at;
        self.held = Held::OFF;
    }

    fn release(&mut self, now: Instant) {
        if self.finger == Finger::Down {
            self.finger = Finger::Up;
            self.taps.push(Tap {
                at: self.at,
                since: now,
            });
        }
    }

    /// Steps the light to `now` and returns what shows, `None` when no light remains.
    fn frame(&mut self, now: Instant) -> Option<GlowFrame> {
        let dt = self
            .last
            .map_or(0., |last| (now - last).as_secs_f32().min(0.05));
        self.last = Some(now);
        self.held = self.held.step(self.finger, dt);
        self.taps.retain(|t| {
            let age = (now - t.since).as_secs_f32();
            tap(age, TAP_STRENGTH).1 > HELD_OFF || age < TAP_RAMP
        });
        let local = |window_at: Point<Pixels>| {
            point(
                window_at.x - self.bounds.origin.x,
                window_at.y - self.bounds.origin.y,
            )
        };
        let held = (self.held.s > HELD_OFF).then(|| GlowFrame {
            at: local(self.at),
            radius: self.held.reach,
            intensity: self.held.s,
        });
        let newest = self.taps.last().map(|t| {
            let (radius, intensity) = tap((now - t.since).as_secs_f32(), TAP_STRENGTH);
            GlowFrame {
                at: local(t.at),
                radius,
                intensity,
            }
        });
        [held, newest]
            .into_iter()
            .flatten()
            .max_by(|a, b| a.intensity.total_cmp(&b.intensity))
    }

    /// Whether light shows or is about to: frames are asked for only then.
    fn lit(&self) -> bool {
        self.finger == Finger::Down || self.held.s > HELD_OFF || !self.taps.is_empty()
    }
}

impl Glow {
    /// `material` with the light that shows at `now`; asks for the next frame while any light remains.
    pub(crate) fn light(
        &mut self,
        material: BackdropMaterial,
        now: Instant,
        window: &mut Window,
    ) -> BackdropMaterial {
        let shown = self.frame(now);
        if self.lit() {
            window.request_animation_frame();
        }
        match shown {
            Some(frame) => material.glow_at(frame.at, px(frame.radius), frame.intensity),
            None => material,
        }
    }

    /// Sets where the part is, for a widget that knows its own bounds (a thumb a row's layout places).
    pub(crate) fn place(&mut self, bounds: Bounds<Pixels>) {
        self.bounds = bounds;
    }
}

/// The keyed state of one part's light.
pub(crate) fn track(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Entity<Glow> {
    window.use_keyed_state(id, cx, |_, _| Glow::new())
}

/// `element` listening to presses: the finger's place and lift feed `state`. A part that is not the element pressed
/// (a thumb under a row's track) places itself with [`Glow::place`].
pub(crate) fn listen<E: InteractiveElement>(element: E, state: &Entity<Glow>) -> E {
    let (down, mv, up, up_out) = (state.clone(), state.clone(), state.clone(), state.clone());
    element
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                down.update(cx, |glow, _| glow.press(event.position));
                window.refresh();
            },
        )
        .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
            mv.update(cx, |glow, _| {
                if glow.finger == Finger::Down {
                    glow.at = event.position;
                }
            });
        })
        .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
            let now = cx.background_executor().now();
            up.update(cx, |glow, _| glow.release(now));
            window.refresh();
        })
        .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
            let now = cx.background_executor().now();
            up_out.update(cx, |glow, _| glow.release(now));
            window.refresh();
        })
}

/// `element` with light from a press, when `backdrop` (the part's resolved backdrop) is the built-in glass: it
/// listens to presses, records its own bounds and paints `backdrop` with the glow at the press point. Anything else
/// (no backdrop, a custom material) comes back unchanged. Call it last, after the part's style is applied.
pub(crate) fn glow_surface<E>(
    element: E,
    id: impl Into<ElementId>,
    backdrop: Option<Backdrop>,
    window: &mut Window,
    cx: &mut App,
) -> E
where
    E: InteractiveElement + ParentElement + Styled,
{
    let Some(Backdrop::Material(material)) = backdrop else {
        return element;
    };
    let state = track(id, window, cx);
    let probe = state.clone();
    let now = cx.background_executor().now();
    let material = state.update(cx, |glow, _| glow.light(material, now, window));
    listen(element.relative().backdrop(material), &state).child(
        canvas(
            move |bounds, _, cx| probe.update(cx, |glow, _| glow.place(bounds)),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .top_0()
        .left_0(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    /// The owner's tap curves. (name, age s, strength, radius px, intensity)
    #[test]
    fn a_tap_blooms_and_fades() {
        let rows = [
            ("the instant it lands", 0., 1., 46., 0.),
            ("risen", 0.05, 1., 72., (-3.4f32 * 0.05).exp()),
            ("a tenth of a second", 0.1, 1., 98., (-0.34f32).exp()),
            ("a firm tap", 0.1, 1.8, 98., 1.8 * (-0.34f32).exp()),
            ("half a second", 0.5, 1., 306., (-1.7f32).exp()),
        ];
        for (name, age, strength, radius, intensity) in rows {
            let (r, i) = tap(age, strength);
            assert!(close(r, radius), "{name}: radius {r}");
            assert!(close(i, intensity), "{name}: intensity {i}");
        }
    }

    /// The held touch: up at 22 a second, down at 5.5, spreading 520 px a second from 34. (name, finger, frames of
    /// 1/60 s, lit, reach)
    #[test]
    fn a_held_touch_comes_up_fast_and_goes_slowly() {
        let dt = 1. / 60.;
        let run =
            |finger, frames: usize, from: Held| (0..frames).fold(from, |h, _| h.step(finger, dt));
        let up = run(Finger::Down, 30, Held::OFF);
        let rows = [
            (
                "one frame down",
                run(Finger::Down, 1, Held::OFF),
                1. - (-22. * dt).exp(),
                34. + 520. * dt,
            ),
            (
                "half a second down",
                up,
                1. - (-11.0f32).exp(),
                34. + 520. * 0.5,
            ),
            (
                "half a second after the lift",
                run(Finger::Up, 30, up),
                up.s * (-2.75f32).exp(),
                34. + 520. * 1.,
            ),
        ];
        for (name, held, s, reach) in rows {
            assert!(close(held.s, s), "{name}: lit {}", held.s);
            assert!(close(held.reach, reach), "{name}: reach {}", held.reach);
        }
        let never = run(Finger::Down, 600, Held::OFF);
        assert!(close(never.reach, HELD_MAX), "the reach stops at 900");
    }

    /// The part's state: a press lights it, a release blooms a tap and the light dies away.
    #[test]
    fn a_press_lights_a_part_and_the_light_dies_away() {
        let t0 = Instant::now();
        let step = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let mut glow = Glow::new();
        glow.bounds = Bounds::new(point(px(10.), px(20.)), gpui::size(px(100.), px(40.)));
        assert!(glow.frame(step(0)).is_none() && !glow.lit(), "rest");
        glow.press(point(px(30.), px(30.)));
        assert!(glow.lit(), "a finger is down");
        let held = glow.frame(step(100)).expect("held light shows");
        assert_eq!(held.at, point(px(20.), px(10.)), "from the part's corner");
        glow.release(step(120));
        assert!(glow.frame(step(140)).is_some(), "the tap blooms");
        // Frames come every 16 ms, as a display delivers them: the held light fades at 5.5 a second.
        let gone = (0..400)
            .map(|n| glow.frame(step(160 + 16 * n)))
            .last()
            .flatten();
        assert!(gone.is_none() && !glow.lit(), "gone, no frame asked");
    }

    struct Glassy(bool);

    impl gpui::Render for Glassy {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            let glass = self.0;
            gpui::div()
                .size(px(100.))
                .child(crate::Button::new("glass").size_full().part(
                    crate::ButtonPart::Surface,
                    move |s| match glass {
                        true => s.backdrop(BackdropMaterial::glass()),
                        false => s,
                    },
                ))
        }
    }

    /// Frames the window asks for (at rest, held, a while after the release) with a button that is `glass` or not.
    fn frames_asked(cx: &mut gpui::TestAppContext, glass: bool) -> [usize; 3] {
        use gpui::Modifiers;
        cx.update(crate::test_support::init_with_theme);
        let (_, cx) = cx.add_window_view(|_, _| Glassy(glass));
        let frames = |cx: &mut gpui::VisualTestContext| {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                window.simulate_next_frame(cx)
            })
        };
        let rest = (0..4).map(|_| frames(cx)).last().unwrap_or_default();
        cx.simulate_mouse_move(point(px(50.), px(50.)), None, Modifiers::default());
        cx.simulate_mouse_down(
            point(px(50.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        let held = frames(cx);
        cx.simulate_mouse_up(
            point(px(50.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        // The light fades in frames of at most 50 ms each: run them until it is gone.
        let gone = (0..400).map(|_| frames(cx)).last().unwrap_or_default();
        [rest, held, gone]
    }

    /// Motion row: a glass button asks for frames while its light shows and no more than a plain button once it is
    /// gone.
    #[gpui::test]
    fn a_glass_button_asks_for_frames_only_while_it_glows(cx: &mut gpui::TestAppContext) {
        let plain = frames_asked(cx, false);
        let glass = frames_asked(cx, true);
        assert!(glass[1] > plain[1], "held: light shows");
        assert_eq!(
            glass[0], plain[0],
            "at rest it asks for what a plain one does"
        );
        assert_eq!(glass[2], plain[2], "gone: no frame is asked for");
    }
}
