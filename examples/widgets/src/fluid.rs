//! The fluid controls page (`--page fluid`, docs/widgets-fluid.md): the same generic controls in 240, 360 and 600 px
//! columns (each hugs its content or fills the column, with no widths in this file), a column of long labels that cut
//! with an ellipsis instead of pushing their controls out, and a baseline row (label, field, button, select) with the
//! shared first baseline drawn as a guide line.

use parallax::gpui::{
    AnyElement, App, Context, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use parallax::widgets::capsize::first_baseline;
use parallax::widgets::generic::{Button, Checkbox, Segmented, Select, Slider, Switch, TextField};
use parallax::widgets::slider::elastic::elastic_font;
use parallax::widgets::{ActiveTheme as _, HStack, Heading, Space, Text, VStack};

use crate::{Demo, node};

/// The column widths the controls are shown at. Add one to see another.
const COLUMNS: [f32; 3] = [240., 360., 600.];

/// The fruit the selects offer.
const FRUIT: [&str; 3] = ["Apple", "Banana", "Cherry"];

/// The row height the generic controls share (the target, T = 44): the guide line sits on its first baseline.
const ROW: f32 = 44.;

pub fn draw(_: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let (section, page) = (Space::Section.px(window, cx), Space::Page.px(window, cx));
    let columns = COLUMNS.map(|w| {
        VStack::new(Space::Related)
            .w(px(w))
            .child(Text::caption(format!("{w} px column")))
            .child(controls(&format!("c{w}")))
    });
    node("fluid")
        .size_full()
        .overflow_y_scroll()
        .p(page)
        .flex()
        .flex_col()
        .gap(section)
        .child(Heading::h2("Fluid controls"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(section)
                .children(columns),
        )
        .child(Heading::h3("Long labels, 240 px"))
        .child(long_labels())
        .child(Heading::h3("Shared first baseline"))
        .child(baseline_row(window, cx))
        .into_any_element()
}

/// The controls of one column, keyed by `key` so each column keeps its own state.
fn controls(key: &str) -> AnyElement {
    let id = |what: &str| format!("fluid-{key}-{what}");
    VStack::new(Space::Related)
        .child(
            HStack::new(Space::Related)
                .child(Switch::new(id("bare"), true))
                .child(Text::body("A bare switch hugs").cap_trimmed()),
        )
        .child(Switch::new(id("row"), false).label("A labelled switch fills"))
        .child(Checkbox::new(id("check"), true).label("Remember me"))
        .child(Slider::new(id("slider"), 40.).label("Volume"))
        .child(TextField::new(id("field"), "").placeholder("Name"))
        .child(TextField::search(id("search"), ""))
        .child(Select::new(id("select"), Some(0), FRUIT))
        .child(Segmented::new(id("seg"), 0, ["Day", "Week", "Month"]))
        .child(
            HStack::new(Space::Related)
                .child(Button::new(id("cancel"), "Cancel"))
                .child(Button::new(id("save"), "Save")),
        )
        .into_any_element()
}

/// Long labels in a narrow column: each cuts with an ellipsis, the control stays inside.
fn long_labels() -> AnyElement {
    const LONG: &str = "Send me a weekly summary of everything that changed in my projects";
    VStack::new(Space::Related)
        .w(px(COLUMNS[0]))
        .child(Switch::new("fluid-long-switch", true).label(LONG))
        .child(Checkbox::new("fluid-long-check", false).label(LONG))
        .child(Slider::new("fluid-long-slider", 70.).label(LONG))
        .child(Select::new("fluid-long-select", Some(0), [LONG, "Short"]))
        .child(
            HStack::new(Space::Related)
                .child(Text::body(LONG).flex_1())
                .child(Button::new("fluid-long-ok", "OK")),
        )
        .into_any_element()
}

/// A label, a field, a button and a select in one row, the shared first baseline drawn across them.
fn baseline_row(window: &mut Window, cx: &mut App) -> AnyElement {
    let font = elastic_font(window, cx);
    let ts = window.text_system();
    let cap = f32::from(ts.cap_height(ts.resolve_font(&font), px(14.)));
    let baseline = first_baseline(0., ROW, cap, window.scale_factor());
    let guide = div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(baseline))
        .h(px(1.))
        .bg(cx.theme().colors.danger);
    div()
        .relative()
        .w(px(COLUMNS[2]))
        .child(
            HStack::new(Space::Related)
                .h(px(ROW))
                .child(Text::body("Email").cap_trimmed())
                .child(TextField::new("fluid-base-field", "").placeholder("ada@example.com"))
                .child(Button::new("fluid-base-send", "Send"))
                .child(Select::new("fluid-base-select", Some(1), FRUIT).max_w(160.)),
        )
        .child(guide)
        .into_any_element()
}
