// Behaviour from libadwaita's public `AdwBanner` documentation (read 2026-12-04, see third_party/libadwaita/PORTED.md):
// a title and an optional button (`button-label`, a gray or suggested `button-style`, `button-clicked`), hidden by
// default and shown with `revealed`. libadwaita (LGPL): docs only. The status role and polite live region
// follow WAI-ARIA's `status` role. Written for Parallax on the shared slide-down reveal (reveal.rs).

//! A banner: a strip under a header bar with a title and an optional button, sliding in and out with `revealed`.
//! See docs/widgets-feedback.md.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, Div, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, accesskit::Live, div, prelude::FluentBuilder as _,
};
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, ControlSize, Customize, MotionTokens,
    State, StyleSheet, StyledExt as _, part_draw::inline_control, reveal::reveal,
    theme_text::Typeset as _,
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A banner's pieces, for [`Banner::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BannerPart {
    /// The strip: background, padding, its row of title and button.
    Strip,
    /// The title text.
    Title,
    /// The button's surface (its rows reach the [`Button`] as `ButtonPart::Surface`).
    Button,
}

/// The transitions a banner runs; defaults from `theme.motion`. Change them with [`Banner::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct BannerMotion {
    /// Sliding in (`theme.motion.open`).
    pub show: Transition,
    /// Sliding out (`theme.motion.close`).
    pub hide: Transition,
}

impl BannerMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            show: motion.open.clone(),
            hide: motion.close.clone(),
        }
    }

    /// Sets how it slides in.
    pub fn show(mut self, transition: impl Into<Transition>) -> Self {
        self.show = transition.into();
        self
    }

    /// Sets how it slides out.
    pub fn hide(mut self, transition: impl Into<Transition>) -> Self {
        self.hide = transition.into();
        self
    }
}

/// A banner. Screen readers hear a status region named by the title, announced politely when it appears; the button
/// is an ordinary button after it.
#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<BannerPart>,
    title: SharedString,
    button_label: Option<SharedString>,
    button_variant: ButtonVariant,
    on_button: Option<ClickHandler>,
    revealed: bool,
    motion: Option<Customize<BannerMotion>>,
}

impl Banner {
    /// A hidden banner with no title or button (AdwBanner's defaults).
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            title: SharedString::default(),
            button_label: None,
            button_variant: ButtonVariant::Secondary,
            on_button: None,
            revealed: false,
            motion: None,
        }
    }

    /// The title, also its accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Shows a button with `label` at the end of the strip.
    pub fn button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.button_label = Some(label.into());
        self
    }

    /// The button's variant: `Secondary` (gray, the default) or `Primary` (suggested).
    pub fn button_variant(mut self, variant: ButtonVariant) -> Self {
        self.button_variant = variant;
        self
    }

    /// Runs when the button is activated.
    pub fn on_button(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_button = Some(Rc::new(handler));
        self
    }

    /// Shows (slides in) or hides (slides out) the banner.
    pub fn revealed(mut self, revealed: bool) -> Self {
        self.revealed = revealed;
        self
    }
}

crate::state_style::stylable!(
    Banner,
    BannerPart,
    parts,
    "Refines `part` in a state; the banner sets none itself (its button sets the button's).",
    BannerMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl InteractiveElement for Banner {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Banner {}

impl Styled for Banner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Banner {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.parts = cx.theme().styles.banner.then(&self.parts);
        let theme = cx.theme();
        let (colors, metrics) = (theme.colors, theme.size.control(ControlSize::Medium));
        let (small, target) = (
            theme.size.control(ControlSize::Small),
            theme.size.min_touch_target,
        );
        let title_role = theme.text.label;
        let scale = cx.text_scale_factor();
        let motion = BannerMotion::from_theme(&theme.motion);
        let motion = match self.motion.take() {
            Some(build) => build(motion),
            None => motion,
        };
        let transition = match self.revealed {
            true => motion.show,
            false => motion.hide,
        };
        let parts = self.parts;
        let resolve = |part| parts.resolve(part, &[] as &[State]);
        let button = self.button_label.map(|label| {
            Button::new((self.id.clone(), "button"))
                .debug_selector(|| "banner-button".into())
                .variant(self.button_variant)
                .size(ControlSize::Small)
                .accessibility_label(label.clone())
                .label(label)
                .parts(parts.forward(BannerPart::Button, ButtonPart::Surface))
                .when_some(self.on_button, |button, handler| {
                    button.on_click(move |event, window, cx| handler(event, window, cx))
                })
        });
        // The strip is as tall as the button that shows and its padding, and never too short for a finger.
        let button = button.map(|button| inline_control(button, None, small.height));
        let strip = self
            .base
            .debug_selector(|| "banner-strip".into())
            .role(Role::Status)
            .aria_live(Live::Polite)
            .aria_label(self.title.clone())
            .flex()
            .items_center()
            .gap(metrics.gap)
            .px(metrics.padding_x)
            .py(metrics.gap)
            .min_h(target)
            .bg(colors.accent)
            .text_color(colors.accent_foreground)
            .refine_style(&resolve(BannerPart::Strip))
            .child(
                div()
                    .debug_selector(|| "banner-title".into())
                    .flex_1()
                    .min_w_0()
                    .text_center()
                    .typeset(title_role, scale)
                    .child(self.title)
                    .refine_style(&resolve(BannerPart::Title)),
            )
            .children(button)
            .refine_style(&self.style);
        div().w_full().children(reveal(
            (self.id, "reveal"),
            self.revealed,
            transition,
            strip.into_any_element(),
            window,
            cx,
        ))
    }
}

pub mod elastic;
#[cfg(test)]
mod tests; // the generic banner: grows from nothing, details a beat later
