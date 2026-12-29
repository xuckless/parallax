// After flutter/flutter packages/flutter/lib/src/material/card.dart @ 3.50.1 (a surface with elevation, a rounded
// clip, `semanticContainer`) and its `Card.outlined`; the slots after gpui-kit crates/component (header, content,
// footer). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! A card: a surface with header, media, content and footer slots; pressable as one button when given a click. See
//! docs/widgets-lists.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, transparent_black,
};
use parallax_motion::{Motion, Transition};

use crate::{
    ActiveTheme as _, Customize, Material, MotionTokens, State, StyleSheet, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    part_draw::ring_shadows,
    part_style::{Pointer, apply_part},
    pointer::hover_by_touch,
    press_morph::{give, telling},
    surface::{Child, SurfaceTier},
    theme_tokens::MaterialExt as _,
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

const GROUP: &str = "parallax-card";

/// A card's pieces, for [`Card::part`] and [`Card::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CardPart {
    /// The surface: fill, border, radius, shadow, the focus ring (GPUI's [`Styled`] on the card styles it too).
    Root,
    /// The header slot's box.
    Header,
    /// The media slot's box: edge to edge, clipped to the card's corners.
    Media,
    /// The content's box.
    Content,
    /// The footer slot's box (actions).
    Footer,
}

/// The transitions a card runs; defaults from `theme.motion`. Change them with [`Card::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct CardMotion {
    /// A pressable card's fill following the pointer (`theme.motion.hover`).
    pub highlight: Transition,
}

impl CardMotion {
    /// The theme's transitions for a card.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            highlight: motion.hover.clone(),
        }
    }

    /// Moves a pressable card's fill with `transition`.
    pub fn highlight(mut self, transition: impl Into<Transition>) -> Self {
        self.highlight = transition.into();
        self
    }
}

/// What a card does with input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Activity {
    /// No click: a group of content.
    Static,
    /// A button: focus, Enter and Space, pointer and touch.
    Pressable,
    Disabled,
}

struct CardState {
    focus: FocusHandle,
    hovered: bool,
    fill: Motion<Hsla>,
    target: Hsla,
}

/// A card. Without a click it is a group (its children are read and reached one by one); with
/// [`on_click`](Self::on_click) the whole card is one button, so put no other controls inside a pressable card.
///
/// ```ignore
/// Card::new("trip").header("Lisbon").media(img(photo)).child("Three days by the sea").footer(book_button)
/// ```
#[derive(IntoElement)]
pub struct Card {
    id: ElementId,
    style: StyleRefinement,
    parts: StyleSheet<CardPart>,
    motion: Option<Customize<CardMotion>>,
    header: Option<AnyElement>,
    media: Option<AnyElement>,
    children: Vec<Child>,
    footer: Option<AnyElement>,
    on_click: Option<ClickHandler>,
    disabled: bool,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    tier: SurfaceTier,
}

impl Card {
    /// An empty, static card; `id` keys its state.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            header: None,
            media: None,
            children: Vec::new(),
            footer: None,
            on_click: None,
            disabled: false,
            label: None,
            accessibility_id: None,
            tier: SurfaceTier::Ground,
        }
    }

    /// The tier the card sits on (Ground unless it sits in another container); it paints the next one up, and
    /// controls inside take `tier.up()` (docs/widgets-surface.md).
    pub fn tier(mut self, tier: SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// Content built when the card renders, given the tier inside it (`tier.up()`): hand it to the controls.
    /// `Card::new("c").content(|tier, _, _| Switch::new("s", on).tier(tier))`.
    pub fn content<E: IntoElement>(
        mut self,
        content: impl FnOnce(SurfaceTier, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.children.push(Child::on_tier(content));
        self
    }

    /// The header slot at the top (a title).
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// An image or other media, edge to edge.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }

    /// The footer slot at the bottom (actions).
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Makes the whole card a button.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Greys a pressable card out and ignores presses on it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The card's accessible name (a pressable card's button label; a group's name).
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[deprecated(
        since = "0.4.0",
        note = "renamed to `accessibility_label`, as on every widget"
    )]
    /// Renamed to `accessibility_label`.
    pub fn label(self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label(label)
    }

    /// The identifier accessibility clients and UI tests see for the card.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }
}

crate::state_style::stylable!(
    Card,
    CardPart,
    parts,
    "Refines `part` while the card is in `state`: `Hovered`, `Pressed`, `FocusVisible` or `Disabled`.",
    CardMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements.into_iter().map(Child::Built));
    }
}

impl RenderOnce for Card {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx
            .theme()
            .styles
            .card
            .then(&StyleSheet::instance(CardPart::Root, &self.style))
            .then(&self.parts);
        let inner = self.tier.up();
        let children: Vec<AnyElement> = std::mem::take(&mut self.children)
            .into_iter()
            .map(|child| child.build(inner, window, cx))
            .collect();
        let theme = cx.theme();
        // The card's own surface is the tier above the one it sits on; everything on it resolves against that.
        let (colors, radius) = (theme.colors_on(inner), theme.radius);
        let ring = ring_shadows(theme, &theme.shadow.sm);
        let (padding, related) = (theme.lists.card_padding, theme.space.related);
        let edge = theme.raised(&theme.shadow.sm, colors.border);
        let reduce_motion = theme.motion.reduce_motion;
        let motion = CardMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let activity = match (self.disabled, self.on_click.is_some()) {
            (true, _) => Activity::Disabled,
            (false, true) => Activity::Pressable,
            (false, false) => Activity::Static,
        };
        let material = match activity {
            Activity::Disabled => Material::Solid(colors.muted),
            Activity::Static | Activity::Pressable => {
                theme.material_on(theme.material.card, self.tier)
            }
        };
        // Over glass the fill is a veil under the pointer, as strong as the solid step from `surface`.
        let (rest, lit, held) = match material {
            Material::Solid(fill) => (fill, colors.accent, colors.muted),
            Material::Backdrop(_) => {
                let step = |to: Hsla| (to.l - colors.surface.l).abs();
                let veil = |to: Hsla| {
                    let strength = step(to) / step(colors.foreground).max(f32::EPSILON);
                    colors.foreground.opacity(strength.min(1.))
                };
                (
                    veil(colors.surface),
                    veil(colors.accent),
                    veil(colors.muted),
                )
            }
        };
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| CardState {
            focus: cx.focus_handle().tab_stop(true),
            hovered: false,
            fill: Motion::new(rest)
                .with_reduce_motion(reduce_motion)
                .keeping_speed(),
            target: rest,
        });
        let hovered = activity == Activity::Pressable && state.read(cx).hovered;
        let pressing = window.use_keyed_state((self.id.clone(), "held"), cx, |_, _| false);
        let down = activity == Activity::Pressable && *pressing.read(cx);
        let give_key = (self.id.clone(), "give");
        let press = cx.theme().motion.toggle.clone();
        let target = if hovered { lit } else { rest };
        let (fill, focus) = state.update(cx, |state, cx| {
            if state.target != target {
                state.target = target;
                state.fill.to(target, motion.highlight.clone());
            }
            (state.fill.sample(window, cx), state.focus.clone())
        });
        let states: Vec<State> = [
            hovered.then_some(State::Hovered),
            (activity == Activity::Disabled).then_some(State::Disabled),
        ]
        .into_iter()
        .flatten()
        .collect();
        let resolve = |part| self.parts.resolve(part, &states);
        // GPUI's paint-time states, on the theme's look: only a pressable card with a click handler takes them.
        let pointer = match (activity, self.on_click.is_some()) {
            (Activity::Pressable, true) => {
                let pressed = StyleRefinement::default().bg(held);
                vec![
                    (State::FocusVisible, Pointer::FocusVisible, ring),
                    (State::Pressed, Pointer::Press, pressed),
                ]
            }
            (Activity::Pressable, false) | (Activity::Static | Activity::Disabled, _) => Vec::new(),
        };
        // One padding round the card's edge and over its footer; the words stand closer to their title. Each part pads
        // above itself, the last below too.
        let (body, foot) = (!children.is_empty(), self.footer.is_some());
        let under_title = match self.header {
            Some(_) => related,
            None => padding,
        };
        let slot = |content: Vec<AnyElement>, part: CardPart, last: bool| {
            div()
                .px(padding)
                .pt(match part {
                    CardPart::Content => under_title,
                    _ => padding,
                })
                .when(last, |this| this.pb(padding))
                .children(content)
                .refine_style(&resolve(part))
        };
        let media = self
            .media
            .map(|media| div().child(media).refine_style(&resolve(CardPart::Media)));
        let header = self
            .header
            .map(|header| slot(vec![header], CardPart::Header, !body && !foot));
        let content = body.then(|| slot(children, CardPart::Content, !foot));
        let footer = self
            .footer
            .map(|footer| slot(vec![footer], CardPart::Footer, true));
        let role = match activity {
            Activity::Pressable => Role::Button,
            Activity::Static | Activity::Disabled => Role::Group,
        };
        let card = div()
            .id(self.id)
            .group(GROUP)
            .flex()
            .flex_col()
            .overflow_hidden()
            .corners(radius.card, radius.shape)
            .material(material)
            .bg(fill)
            // A disabled card lies flat on the page.
            .when(activity != Activity::Disabled, |this| {
                this.refine_style(&edge)
            })
            .role(role)
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .when_some(self.label, |this, label| this.aria_label(label))
            .children(media)
            .children(header)
            .children(content)
            .children(footer)
            .map(|this| match (activity, self.on_click) {
                (Activity::Pressable, Some(on_click)) => telling(this, &pressing)
                    .track_focus(&focus)
                    .cursor_pointer()
                    .on_hover({
                        let state = state.clone();
                        move |hovered, window, cx| {
                            if *hovered && hover_by_touch(window) {
                                return;
                            }
                            state.update(cx, |state, _| state.hovered = *hovered);
                            window.refresh();
                        }
                    })
                    .on_click(move |event, window, cx| on_click(event, window, cx)),
                (Activity::Disabled, _) => this
                    .bg(colors.muted)
                    .text_color(colors.muted_foreground)
                    .border_color(transparent_black())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                (Activity::Static | Activity::Pressable, _) => this,
            })
            .map(|this| {
                apply_part(
                    &self.parts,
                    CardPart::Root,
                    this,
                    &states,
                    &pointer,
                    Some(GROUP.into()),
                )
            })
            .a11y_disabled(activity == Activity::Disabled);
        give(card.into_any_element(), give_key, down, press, window, cx)
    }
}

#[cfg(test)]
mod tests;
