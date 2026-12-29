// Behaviour from GTK's public `GtkLevelBar` documentation (docs.gtk.org/gtk4, read 2026-12-04, see
// third_party/libadwaita/PORTED.md): the default offsets low 0.25, high 0.75 and full 1.0, the offset whose interval
// tops the value names the fill (the last one past it), continuous and discrete modes (one block per unit of the
// range), the meter role. GTK (LGPL): docs only. Written for Parallax on the progress bar's shape
// (progress.rs).
//
// Changed: offsets are fractions of the range (GTK's are values, left to the app to move with the range), and each
// names a status colour from `theme.feedback.status` (`None`: the accent) instead of a CSS class.

//! A level bar: a value in a range shown as a fill or as blocks, coloured by the offset the value falls under
//! (a battery, a password's strength). See docs/widgets-feedback.md.

use gpui::{
    App, Div, ElementId, Hsla, InteractiveElement, Interactivity, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px, relative,
};
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, Customize, LayoutDirection, State, Status, StyleSheet, StyledExt as _,
    animate::Tracked, progress::fraction,
};

/// A level bar's pieces, for [`LevelBar::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LevelBarPart {
    /// The whole length behind the value (GTK's `trough`).
    Trough,
    /// The filled length, or each filled block (`block.filled`).
    Fill,
    /// Each empty block in discrete mode (`block.empty`).
    Empty,
}

/// Continuous (one fill) or discrete (one block per unit of the range, GTK's `discrete` mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelMode {
    /// One fill from the start edge.
    Continuous,
    /// A block per unit of the range; the value fills whole blocks.
    Discrete,
}

/// The transitions a level bar runs; defaults from `theme.feedback.motion`. Change them with [`LevelBar::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct LevelBarMotion {
    /// The fill moving to a new value (`theme.feedback.motion.progress`).
    pub value: Transition,
}

impl LevelBarMotion {
    /// The theme's value transition.
    pub fn from_theme(motion: &crate::FeedbackMotionTokens) -> Self {
        Self {
            value: motion.progress.clone(),
        }
    }

    /// Sets how the fill moves to a new value.
    pub fn value(mut self, transition: impl Into<Transition>) -> Self {
        self.value = transition.into();
        self
    }
}

/// One offset: the fraction of the range that tops its interval, and the colour its fill takes (`None`: the accent).
pub type LevelOffset = (f32, Option<Status>);

/// GTK's default offsets, as fractions of the range: low (0.25) warns, high (0.75) is the accent, full (1.0)
/// succeeds. To add a level: a row, in ascending order.
pub const DEFAULT_OFFSETS: [LevelOffset; 3] = [
    (0.25, Some(Status::Warning)),
    (0.75, None),
    (1., Some(Status::Success)),
];

/// The offset whose interval tops `at` (a fraction of the range): the first not below it, else the last one (GTK's
/// rule); `None` with no offsets. Offsets are read in ascending order whatever order the app gave.
pub(crate) fn level_of(at: f32, offsets: &[LevelOffset]) -> Option<LevelOffset> {
    let mut sorted = offsets.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    sorted
        .iter()
        .find(|(top, _)| at <= *top)
        .or(sorted.last())
        .copied()
}

/// The most blocks discrete mode draws: a wider range is drawn continuous (GTK draws one block per unit however many,
/// which past this are slivers thinner than their gaps).
pub(crate) const MAX_BLOCKS: usize = 64;

/// Discrete mode's blocks: (how many, how many filled), or `None` past [`MAX_BLOCKS`] (drawn continuous). One per
/// whole unit of the range, at least one; the value fills the blocks it reaches, rounded to the nearest.
pub(crate) fn blocks(value: f32, min: f32, max: f32) -> Option<(usize, usize)> {
    let count = (max - min).round().max(1.);
    if count > MAX_BLOCKS as f32 {
        return None;
    }
    let count = count as usize;
    let filled = (fraction(value, min, max) * count as f32).round() as usize;
    Some((count, filled.min(count)))
}

/// A level bar. Screen readers hear a meter with its value, minimum and maximum (and [`LevelBar::value_text`]).
#[derive(IntoElement)]
pub struct LevelBar {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<LevelBarPart>,
    value: f32,
    min: f32,
    max: f32,
    mode: LevelMode,
    offsets: Vec<LevelOffset>,
    label: Option<SharedString>,
    value_text: Option<SharedString>,
    motion: Option<Customize<LevelBarMotion>>,
}

impl LevelBar {
    /// An empty continuous bar in GTK's default range, 0 to 1, with [`DEFAULT_OFFSETS`].
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            value: 0.,
            min: 0.,
            max: 1.,
            mode: LevelMode::Continuous,
            offsets: DEFAULT_OFFSETS.to_vec(),
            label: None,
            value_text: None,
            motion: None,
        }
    }

    /// The value, clamped to the range.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    /// The range (default 0 to 1); in discrete mode, one block per unit, drawn continuous past 64 units.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Continuous (default) or discrete.
    pub fn mode(mut self, mode: LevelMode) -> Self {
        self.mode = mode;
        self
    }

    /// Replaces the offsets: (fraction of the range topping the interval, status colour or `None` for the accent).
    /// No offsets: the fill is always the accent.
    pub fn offsets(mut self, offsets: impl IntoIterator<Item = LevelOffset>) -> Self {
        self.offsets = offsets.into_iter().collect();
        self
    }

    /// What screen readers call it.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What screen readers read for the value ("Strong", "80 percent charged").
    pub fn value_text(mut self, text: impl Into<SharedString>) -> Self {
        self.value_text = Some(text.into());
        self
    }
}

crate::state_style::stylable!(
    LevelBar,
    LevelBarPart,
    parts,
    "Refines `part` in a state; a level bar sets none (it takes no input).",
    LevelBarMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl InteractiveElement for LevelBar {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for LevelBar {}

impl Styled for LevelBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for LevelBar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.parts = cx.theme().styles.level_bar.then(&self.parts);
        let theme = cx.theme();
        let (colors, radius, status) = (theme.colors, theme.radius, theme.feedback.status);
        let height = theme.feedback.progress.height;
        let gap = theme.size.border_width.max(px(1.));
        let reduce = theme.motion.reduce_motion;
        let motion = LevelBarMotion::from_theme(&theme.feedback.motion);
        let motion = match self.motion.take() {
            Some(build) => build(motion),
            None => motion,
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let LevelBar {
            id,
            base,
            style,
            parts,
            value,
            min,
            max,
            mode,
            offsets,
            label,
            value_text,
            motion: _,
        } = self;
        let target = fraction(value, min, max);
        let fill: Hsla = match level_of(target, &offsets) {
            Some((_, Some(status_of))) => status.of(status_of).fill,
            Some((_, None)) | None => colors.primary,
        };
        let resolve = |part| parts.resolve(part, &[] as &[State]);
        // As quiet as a slider's: both are the part not reached yet.
        let trough = colors.slider_track;

        let shape = match mode {
            LevelMode::Continuous => None,
            LevelMode::Discrete => blocks(value, min, max),
        };
        let body = match shape {
            None => {
                let shown = window.use_keyed_state((id.clone(), "value"), cx, |_, _| {
                    Tracked::at(target, reduce)
                });
                let shown = shown.update(cx, |shown, cx| {
                    shown.aim(target, &motion.value, true);
                    shown.motion.sample(window, cx).clamp(0., 1.)
                });
                div()
                    .debug_selector(|| "level-bar-trough".into())
                    .relative()
                    .size_full()
                    .rounded(radius.full)
                    .overflow_hidden()
                    .bg(trough)
                    .refine_style(&resolve(LevelBarPart::Trough))
                    .child(
                        div()
                            .debug_selector(|| "level-bar-fill".into())
                            .absolute()
                            .top_0()
                            .h_full()
                            .map(|this| match rtl {
                                true => this.right_0(),
                                false => this.left_0(),
                            })
                            .w(relative(shown))
                            .rounded(radius.full)
                            .bg(fill)
                            .refine_style(&resolve(LevelBarPart::Fill)),
                    )
            }
            // Square blocks; only the bar's two ends are round, cut by the trough (GNOME 51's discrete bar).
            Some((count, filled)) => div()
                .debug_selector(|| "level-bar-trough".into())
                .flex()
                .when(rtl, |this| this.flex_row_reverse())
                .gap(gap)
                .size_full()
                .rounded(radius.full)
                .overflow_hidden()
                .refine_style(&resolve(LevelBarPart::Trough))
                .children((0..count).map(|ix| {
                    let (part, bg) = match ix < filled {
                        true => (LevelBarPart::Fill, fill),
                        false => (LevelBarPart::Empty, trough),
                    };
                    div()
                        .debug_selector(move || format!("level-bar-block-{ix}"))
                        .flex_1()
                        .h_full()
                        .bg(bg)
                        .refine_style(&resolve(part))
                })),
        };

        base.role(Role::Meter)
            .when_some(label, |this, label| this.aria_label(label))
            .aria_min_numeric_value(f64::from(min))
            .aria_max_numeric_value(f64::from(max))
            // `max`/`min` rather than `clamp`, which panics on a NaN bound.
            .aria_numeric_value(f64::from(value.max(min).min(max.max(min))))
            .when_some(value_text, |this, text| this.aria_value(text))
            .w_full()
            .h(height)
            .child(body)
            .refine_style(&style)
    }
}

pub mod elastic;
#[cfg(test)]
mod tests; // the generic level bar: the fill glides and its colour morphs between levels
