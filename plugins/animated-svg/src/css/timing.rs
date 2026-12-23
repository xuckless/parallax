//! Animations: the `animation` shorthand and its longhands, easings, and how far one is at a time.

use std::collections::HashMap;

use parallax::motion::{Curve as _, curves::Cubic};

use super::value::{number, split};

/// A timing function.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Easing {
    Linear,
    Cubic(Cubic),
    Steps {
        count: f64,
        /// Jumps at each step's start, not its end.
        at_start: bool,
    },
}

/// CSS's named curves. `cubic-bezier()` and `steps()` are read in [`Easing::parse`].
const EASINGS: &[(&str, Easing)] = &[
    ("linear", Easing::Linear),
    ("ease", EASE),
    ("ease-in", Easing::Cubic(Cubic::new(0.42, 0., 1., 1.))),
    ("ease-out", Easing::Cubic(Cubic::new(0., 0., 0.58, 1.))),
    ("ease-in-out", Easing::Cubic(Cubic::new(0.42, 0., 0.58, 1.))),
    (
        "step-start",
        Easing::Steps {
            count: 1.,
            at_start: true,
        },
    ),
    (
        "step-end",
        Easing::Steps {
            count: 1.,
            at_start: false,
        },
    ),
];

/// What CSS eases with when nothing else is said.
pub(crate) const EASE: Easing = Easing::Cubic(Cubic::new(0.25, 0.1, 0.25, 1.));

impl Easing {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some((_, easing)) = EASINGS.iter().find(|(name, _)| *name == s) {
            return Some(*easing);
        }
        let (name, args) = s.strip_suffix(')')?.split_once('(')?;
        let args: Vec<&str> = args.split(',').map(str::trim).collect();
        let arg = |i: usize| args.get(i)?.parse::<f32>().ok();
        match name {
            "cubic-bezier" => Some(Self::Cubic(Cubic::new(arg(0)?, arg(1)?, arg(2)?, arg(3)?))),
            "steps" => Some(Self::Steps {
                count: f64::from(arg(0).filter(|count| *count >= 1.)?),
                at_start: matches!(args.get(1), Some(&"start" | &"jump-start")),
            }),
            _ => None,
        }
    }

    pub(crate) fn ease(self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::Cubic(cubic) => f64::from(cubic.transform(t as f32)),
            Self::Steps { count, at_start } => {
                let step = (t * count).floor() + if at_start && t < 1. { 1. } else { 0. };
                step.min(count) / count
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Direction {
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

/// `animation-direction`'s words.
const DIRECTIONS: &[(&str, Direction)] = &[
    ("normal", Direction::Normal),
    ("reverse", Direction::Reverse),
    ("alternate", Direction::Alternate),
    ("alternate-reverse", Direction::AlternateReverse),
];

/// Which side of its run an animation shows on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FillMode {
    None,
    Forwards,
    Backwards,
    Both,
}

/// `animation-fill-mode`'s words, `none` aside: in the shorthand that is the missing name.
const FILL_MODES: &[(&str, FillMode)] = &[
    ("forwards", FillMode::Forwards),
    ("backwards", FillMode::Backwards),
    ("both", FillMode::Both),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PlayState {
    Running,
    Paused,
}

const PLAY_STATES: &[(&str, PlayState)] = &[
    ("running", PlayState::Running),
    ("paused", PlayState::Paused),
];

fn word<T: Copy>(table: &[(&str, T)], s: &str) -> Option<T> {
    table.iter().find(|(name, _)| *name == s).map(|(_, v)| *v)
}

fn count(s: &str) -> Option<f64> {
    match s {
        "infinite" => Some(f64::INFINITY),
        s => s.parse().ok().filter(|count| *count >= 0.),
    }
}

/// A time with its unit, or a `calc()`: a bare number is a repeat count.
fn time(s: &str) -> Option<f64> {
    (s.ends_with('s') || s.starts_with("calc(")).then(|| number(s, 1.))?
}

/// One animation of an element. Times are in seconds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Animation {
    pub(crate) name: String,
    pub(crate) duration: f64,
    pub(crate) delay: f64,
    /// How often it runs, infinity for ever.
    pub(crate) count: f64,
    pub(crate) easing: Easing,
    pub(crate) direction: Direction,
    pub(crate) fill: FillMode,
    pub(crate) state: PlayState,
}

impl Animation {
    const fn new() -> Self {
        Self {
            name: String::new(),
            duration: 0.,
            delay: 0.,
            count: 1.,
            easing: EASE,
            direction: Direction::Normal,
            fill: FillMode::None,
            state: PlayState::Running,
        }
    }

    /// One animation of the shorthand, its parts in any order.
    fn shorthand(s: &str) -> Self {
        let mut out = Self::new();
        let mut timed = false;
        for part in split(s, char::is_whitespace) {
            if let Some(seconds) = time(part) {
                // The first time is the duration, the second the delay.
                match std::mem::replace(&mut timed, true) {
                    false => out.duration = seconds,
                    true => out.delay = seconds,
                }
            } else if let Some(easing) = Easing::parse(part) {
                out.easing = easing;
            } else if let Some(times) = count(part) {
                out.count = times;
            } else if let Some(direction) = word(DIRECTIONS, part) {
                out.direction = direction;
            } else if let Some(fill) = word(FILL_MODES, part) {
                out.fill = fill;
            } else if let Some(state) = word(PLAY_STATES, part) {
                out.state = state;
            } else if part != "none" {
                out.name = part.into();
            }
        }
        out
    }

    /// Sets one longhand; a value it cannot read changes nothing.
    fn set(&mut self, longhand: &str, value: &str) {
        fn put<T>(to: &mut T, value: Option<T>) {
            if let Some(value) = value {
                *to = value;
            }
        }
        match longhand {
            "animation-name" if value == "none" => self.name.clear(),
            "animation-name" => self.name = value.into(),
            "animation-duration" => put(&mut self.duration, time(value)),
            "animation-delay" => put(&mut self.delay, time(value)),
            "animation-iteration-count" => put(&mut self.count, count(value)),
            "animation-timing-function" => put(&mut self.easing, Easing::parse(value)),
            "animation-direction" => put(&mut self.direction, word(DIRECTIONS, value)),
            "animation-fill-mode" if value == "none" => self.fill = FillMode::None,
            "animation-fill-mode" => put(&mut self.fill, word(FILL_MODES, value)),
            "animation-play-state" => put(&mut self.state, word(PLAY_STATES, value)),
            _ => {}
        }
    }

    /// When it is over, counted from its start; `None` for one that never is.
    pub(crate) fn end(&self) -> Option<f64> {
        let end = match self.state {
            PlayState::Running if self.duration > 0. => self.delay + self.duration * self.count,
            PlayState::Running => self.delay,
            PlayState::Paused => 0.,
        };
        end.is_finite().then_some(end.max(0.))
    }

    /// How far through its keyframes it is `seconds` after its start; `None` while it doesn't show.
    pub(crate) fn progress(&self, seconds: f64) -> Option<f64> {
        let seconds = match self.state {
            PlayState::Running => seconds,
            PlayState::Paused => 0.,
        } - self.delay;
        let shows_after = matches!(self.fill, FillMode::Forwards | FillMode::Both);
        let shows_before = matches!(self.fill, FillMode::Backwards | FillMode::Both);
        let laps = if self.duration > 0. {
            seconds / self.duration
        } else {
            self.count
        };
        let (lap, t) = if seconds < 0. {
            shows_before.then_some((0., 0.))?
        } else if laps < self.count {
            (laps.floor(), laps.fract())
        } else {
            // At the end of its last lap, which a count such as 1.5 cuts short.
            let whole = self.count.fract() == 0.;
            shows_after.then_some(match whole {
                true => ((self.count - 1.).max(0.), 1.),
                false => (self.count.floor(), self.count.fract()),
            })?
        };
        let odd = lap % 2. >= 1.;
        let backwards = match self.direction {
            Direction::Normal => false,
            Direction::Reverse => true,
            Direction::Alternate => odd,
            Direction::AlternateReverse => !odd,
        };
        Some(if backwards { 1. - t } else { t })
    }
}

/// An element's animations, from its declarations with their variables filled in.
pub(crate) fn animations(declared: &HashMap<String, String>) -> Vec<Animation> {
    let list = |name: &str| declared.get(name).map(|v| split(v, |c| c == ','));
    let mut out: Vec<Animation> = list("animation")
        .unwrap_or_default()
        .into_iter()
        .map(Animation::shorthand)
        .collect();
    // The names say how many there are.
    if let Some(names) = list("animation-name") {
        out.resize(names.len(), Animation::new());
    }
    for (longhand, _) in declared.iter().filter(|(k, _)| k.starts_with("animation-")) {
        let values = list(longhand).unwrap_or_default();
        // A shorter list repeats.
        for (animation, value) in out.iter_mut().zip(values.iter().cycle()) {
            animation.set(longhand, value);
        }
    }
    out.retain(|animation| !animation.name.is_empty());
    out
}
