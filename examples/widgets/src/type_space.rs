//! The type and space page (`--page type-space`, docs/widgets-typography.md, docs/widgets-space.md): every text role,
//! prose at its measure, text wrapping inside a flex row, the six spacing steps at each density, and two cards whose
//! padding (Group) stays under the gap between them (the next step).

use parallax::gpui::{
    AnyElement, Context, ParentElement as _, Styled as _, Window, div, prelude::*, px,
};
use parallax::platform::behaviour::VisualDensity;
use parallax::widgets::slider::elastic::ElasticBase;
use parallax::widgets::{ActiveTheme as _, Heading, Prose, Space, SpaceTokens, Text};

use crate::{Demo, node};

/// The densities shown side by side. Add a row to show another.
const DENSITIES: [(&str, VisualDensity); 3] = [
    ("Standard (touch)", VisualDensity::Standard),
    ("Comfortable", VisualDensity::Comfortable),
    ("Compact (fine pointer)", VisualDensity::Compact),
];

pub fn draw(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let colors = cx.theme().colors;
    let theme_space = cx.theme().space;
    let (group, section, page) = (
        Space::Group.px(window, cx),
        Space::Section.px(window, cx),
        Space::Page.px(window, cx),
    );
    let card = |title: &'static str, body: &'static str| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(Space::Tight.px(window, cx))
            .p(group)
            .rounded(px(12.))
            .bg(colors.surface)
            .child(Heading::h3(title))
            .child(Text::muted(body))
    };
    let steps = |name: &'static str, density: VisualDensity| {
        let tokens = SpaceTokens::derive(&ElasticBase::DEFAULT, density);
        div()
            .flex()
            .flex_col()
            .gap(Space::Tight.px(window, cx))
            .child(Text::caption(name))
            .children(Space::ALL.map(|step| {
                let width = tokens.get(step);
                div()
                    .flex()
                    .items_center()
                    .gap(Space::Related.px(window, cx))
                    .child(div().w(width).h(px(12.)).bg(colors.primary))
                    .child(Text::mono(format!("{step:?} {}", width.as_f32())).tabular())
            }))
    };
    node("type-space")
        .size_full()
        .overflow_y_scroll()
        .p(page)
        .flex()
        .flex_col()
        .gap(section)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(Space::Related.px(window, cx))
                .child(Heading::display("Display"))
                .child(Heading::h1("Heading one"))
                .child(Heading::h2("Heading two"))
                .child(Heading::h3("Heading three"))
                .child(Text::body("Body: running text in the theme's body role."))
                .child(Text::muted("Muted: secondary running text."))
                .child(Text::caption("Caption: 12:04 · 3 replies"))
                .child(Text::mono("Text::mono(\"let x = 42;\")"))
                .child(Text::body("Tabular: 1111 / 8888").tabular())
                .child(Text::body("Proportional: 1111 / 8888")),
        )
        .child(Prose::new([
            "Prose caps its lines at about 65 characters, the measure Tailwind Typography uses, so a paragraph stays \
             easy to read on a wide window. Resize the window: below the measure the lines wrap at its width.",
            "Paragraphs sit 1.25 em apart. Every size follows the OS text scale, and the family is the theme's.",
        ]))
        .child(
            div()
                .flex()
                .items_start()
                .gap(Space::Related.px(window, cx))
                .child(div().flex_none().size(px(44.)).rounded(px(22.)).bg(colors.secondary))
                .child(Text::body(
                    "Inside a flex row, text shrinks and wraps instead of pushing the row past the window: every \
                     text role sets min_w_0.",
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(Space::Tight.px(window, cx))
                .child(Heading::h2("Spacing"))
                .child(Text::muted(format!(
                    "This device's primary input (probed at start): {:?}, so its density: {:?}. Two cards padded \
                     Group ({} px), {} px apart (Group.next()).",
                    demo.behaviour.primary_input,
                    theme_space.density,
                    group.as_f32(),
                    Space::Group.next().px(window, cx).as_f32()
                ))),
        )
        .child(
            div()
                .flex()
                .gap(Space::Group.next().px(window, cx))
                .child(card("Inside", "Padding is the Group step."))
                .child(card("Between", "The gap is the step above it.")),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(section)
                .children(DENSITIES.map(|(name, density)| steps(name, density))),
        )
        .into_any_element()
}
