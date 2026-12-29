// Behaviour from libadwaita's public `AdwExpanderRow` documentation (read 2026-12-04, see
// third_party/libadwaita/PORTED.md): a row with a title and subtitle whose nested rows show while `expanded`, an arrow
// image, and an optional switch (`show-enable-switch`) setting `enable-expansion`, which disables all the row contains.
// libadwaita (LGPL): docs only. Keys and the expanded state follow the WAI-ARIA disclosure pattern (Enter
// and Space on the button, `aria-expanded`). Written for Parallax on `Button`, `Switch` and the shared slide-down
// reveal (reveal.rs).
//
// Chosen where the docs are silent: turning the switch on expands the row, turning it off collapses it.

//! An expander row: a header button showing a title, a subtitle and an arrow that turns, the row's content revealed
//! below it; an optional switch turns the expansion off. See docs/widgets-expander-carousel.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};
use parallax_icons::Icon;
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, ControlSize, Customize, MotionTokens,
    Selectable as _, State, StyleSheet, StyledExt as _, Switch, reveal::reveal,
    theme_text::Typeset as _, toggle_control::ThumbMotion,
};

type ChangeHandler = Rc<dyn Fn(Disclosure, &mut Window, &mut App)>;

/// Where an expander row is: one value for the expansion and its enable switch, so "expanded but turned off" cannot
/// be said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disclosure {
    /// The enable switch is off: collapsed, and the header does not expand it.
    Off,
    /// Collapsed: the content is hidden.
    Collapsed,
    /// Expanded: the content shows.
    Expanded,
}

/// What a user does to an expander row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DisclosureEvent {
    /// A click, tap, Enter or Space on the header.
    Toggle,
    /// The enable switch turned on.
    Enable,
    /// The enable switch turned off.
    Disable,
}

impl Disclosure {
    /// The one transition table: `state × event → next`. A rejected event (the header while off, the switch to where it
    /// is) leaves the state as it is.
    pub(crate) fn next(self, event: DisclosureEvent) -> Self {
        use Disclosure::*;
        use DisclosureEvent::*;
        match (self, event) {
            (Collapsed, Toggle) => Expanded,
            (Expanded, Toggle) => Collapsed,
            (Off, Toggle) => Off,
            (Off, Enable) => Expanded,
            (Collapsed | Expanded, Enable) => self,
            (Off | Collapsed | Expanded, Disable) => Off,
        }
    }

    fn expanded(self) -> bool {
        self == Disclosure::Expanded
    }
}

/// An expander row's pieces, for [`Expander::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExpanderPart {
    /// The header button's surface (forwarded to its `ButtonPart::Surface`).
    Header,
    /// The title text.
    Title,
    /// The subtitle text.
    Subtitle,
    /// The arrow's box; its text colour is the arrow's colour.
    Arrow,
    /// The box holding the revealed content.
    Content,
}

/// The transitions an expander row runs; defaults from `theme.motion`. Change them with [`Expander::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ExpanderMotion {
    /// The content sliding in (`theme.motion.open`).
    pub reveal: Transition,
    /// The content sliding out (`theme.motion.close`: quicker).
    pub conceal: Transition,
    /// The arrow turning (`theme.motion.toggle`).
    pub arrow: Transition,
}

impl ExpanderMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            reveal: motion.open.clone(),
            conceal: motion.close.clone(),
            arrow: motion.toggle.clone(),
        }
    }

    /// Sets how the content slides, in and out.
    pub fn reveal(mut self, transition: impl Into<Transition>) -> Self {
        self.reveal = transition.into();
        self.conceal = self.reveal.clone();
        self
    }

    /// Sets how the content slides out, after [`ExpanderMotion::reveal`].
    pub fn conceal(mut self, transition: impl Into<Transition>) -> Self {
        self.conceal = transition.into();
        self
    }

    /// Sets how the arrow turns.
    pub fn arrow(mut self, transition: impl Into<Transition>) -> Self {
        self.arrow = transition.into();
        self
    }
}

/// An expander row, controlled: the app keeps its [`Disclosure`] and renders it back after
/// [`Expander::on_change`]. Screen readers hear a button named by the title, expanded or collapsed, then the switch
/// (named "Enable" and the title) and, while expanded, the content.
#[derive(IntoElement)]
pub struct Expander {
    id: ElementId,
    style: StyleRefinement,
    parts: StyleSheet<ExpanderPart>,
    title: SharedString,
    subtitle: Option<SharedString>,
    state: Disclosure,
    enable_switch: bool,
    on_change: Option<ChangeHandler>,
    children: Vec<AnyElement>,
    motion: Option<Customize<ExpanderMotion>>,
}

impl Expander {
    /// A collapsed row with no title, switch or content.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            title: SharedString::default(),
            subtitle: None,
            state: Disclosure::Collapsed,
            enable_switch: false,
            on_change: None,
            children: Vec::new(),
            motion: None,
        }
    }

    /// The title, also the header's accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// A second, dimmer line under the title.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The row's state.
    pub fn state(mut self, state: Disclosure) -> Self {
        self.state = state;
        self
    }

    /// Shows the switch that turns the expansion on and off (AdwExpanderRow's `show-enable-switch`).
    pub fn enable_switch(mut self, show: bool) -> Self {
        self.enable_switch = show;
        self
    }

    /// Runs with the next state when the header or the switch asks for one.
    pub fn on_change(
        mut self,
        handler: impl Fn(Disclosure, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

crate::state_style::stylable!(
    Expander,
    ExpanderPart,
    parts,
    "Refines `part` while the row is `Open` (expanded) or `Disabled` (its switch is off); the header button adds its own pointer states.",
    ExpanderMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl ParentElement for Expander {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Expander {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Expander {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.parts = cx.theme().styles.expander.then(&self.parts);
        let theme = cx.theme();
        let (colors, reduce) = (theme.colors, theme.motion.reduce_motion);
        let (body, caption) = (theme.text.body, theme.text.caption);
        let scale = cx.text_scale_factor();
        let mark = theme.size.control(ControlSize::Medium).icon_size;
        let motion = ExpanderMotion::from_theme(&theme.motion);
        let motion = match self.motion.take() {
            Some(build) => build(motion),
            None => motion,
        };
        let Expander {
            id,
            style,
            parts,
            title,
            subtitle,
            state,
            enable_switch,
            on_change,
            children,
            motion: _,
        } = self;
        let expanded = state.expanded();
        let states: Vec<State> = match state {
            Disclosure::Expanded => vec![State::Open],
            Disclosure::Collapsed => vec![],
            Disclosure::Off => vec![State::Disabled],
        };
        let resolve = |part| parts.resolve(part, &states);
        let turn = window.use_keyed_state((id.clone(), "arrow"), cx, |_, _| {
            ThumbMotion::new(if expanded { 1. } else { 0. }, reduce)
        });
        let turn = turn.update(cx, |turn, cx| {
            turn.sample(
                if expanded { 1. } else { 0. },
                Some(motion.arrow),
                window,
                cx,
            )
        });
        let send = |event: DisclosureEvent| {
            on_change.clone().map(move |on_change| {
                move |window: &mut Window, cx: &mut App| {
                    let next = state.next(event);
                    if next != state {
                        on_change(next, window, cx);
                    }
                }
            })
        };
        let dim = colors.muted_foreground;
        // Two lines need a list row's room above and below them.
        let room = match subtitle {
            Some(_) => cx.theme().lists.row_padding_y,
            None => gpui::px(0.),
        };
        let header = Button::new((id.clone(), "header"))
            .debug_selector(|| "expander-header".into())
            .firm()
            .variant(ButtonVariant::Ghost)
            .accessibility_label(title.clone())
            .open(expanded)
            .selected(false)
            .flex_1()
            .parts(
                StyleSheet::default()
                    .part(ButtonPart::Surface, move |s| s.justify_start().py(room))
                    .then(&parts.forward(ExpanderPart::Header, ButtonPart::Surface)),
            )
            .disabled(state == Disclosure::Off)
            .when_some(send(DisclosureEvent::Toggle), |button, toggle| {
                button.on_click(move |_, window, cx| toggle(window, cx))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .debug_selector(|| "expander-title".into())
                            .typeset(body, scale)
                            .child(title.clone())
                            .refine_style(&resolve(ExpanderPart::Title)),
                    )
                    .children(subtitle.map(|subtitle| {
                        div()
                            .debug_selector(|| "expander-subtitle".into())
                            .typeset(caption, scale)
                            .text_color(dim)
                            .child(subtitle)
                            .refine_style(&resolve(ExpanderPart::Subtitle))
                    })),
            )
            .child({
                let box_style = resolve(ExpanderPart::Arrow);
                let color = box_style.text.color.unwrap_or(dim);
                div()
                    .debug_selector(|| "expander-arrow".into())
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(mark)
                    .child(
                        Icon::morph("chevron-down", "chevron-up", turn)
                            .size(mark)
                            .color(color),
                    )
                    .refine_style(&box_style)
            });
        let switch = enable_switch.then(|| {
            let on = state != Disclosure::Off;
            Switch::new((id.clone(), "enable"))
                .checked(on)
                .accessibility_label(SharedString::from(format!("Enable {title}")))
                .when_some(
                    send(match on {
                        true => DisclosureEvent::Disable,
                        false => DisclosureEvent::Enable,
                    }),
                    |switch, change| switch.on_change(move |_, _, window, cx| change(window, cx)),
                )
        });
        let content = div()
            .debug_selector(|| "expander-content".into())
            .flex()
            .flex_col()
            .children(children)
            .refine_style(&resolve(ExpanderPart::Content))
            .into_any_element();
        div()
            .id(id.clone())
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(Pixels::ZERO)
                    .child(header)
                    .children(switch),
            )
            .children(reveal(
                (id, "reveal"),
                expanded,
                match expanded {
                    true => motion.reveal,
                    false => motion.conceal,
                },
                content,
                window,
                cx,
            ))
            .refine_style(&style)
    }
}

#[cfg(test)]
mod tests;
