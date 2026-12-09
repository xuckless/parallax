//! The surface depth page (`--page surface`, docs/widgets-surface.md): the same controls on the ground, in a card, in a
//! card inside a card and on glass, plus a non-modal bottom sheet the page opens; `--appearance dark` for dark. Each
//! container hands its inner tier to its `.content(|tier, window, cx| …)` closure: the value goes down by argument.

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window, div, hsla, prelude::*, px,
};
use parallax::widgets::button::elastic::Variant;
use parallax::widgets::generic::{Button, Slider, Switch};
use parallax::widgets::select::SelectState;
use parallax::widgets::select::elastic::{ElasticSelect, ElasticSelectState};
use parallax::widgets::select_list::SelectItem;
use parallax::widgets::text_field::TextField;
use parallax::widgets::text_field::elastic::{ElasticField, ElasticFieldState};
use parallax::widgets::{
    ActiveTheme as _, Card, Dialog, Heading, Material, Modals, Placement, Space, SurfaceTier, Text,
};

use crate::{Demo, node};

/// Every control's width, px: the panels sit side by side.
const WIDTH: f32 = 220.;

pub fn draw(_: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let (group, section, page) = (
        Space::Group.px(window, cx),
        Space::Section.px(window, cx),
        Space::Page.px(window, cx),
    );
    let ground = controls("ground", SurfaceTier::Ground, window, cx);
    // An app-drawn glass panel has no `.content`: it hands its inner tier on by hand.
    let on_glass = controls("glass", SurfaceTier::Ground.up(), window, cx);
    let theme = cx.theme();
    // The glass panel sits on the ground; its material is re-grounded to the next tier like any container's.
    let glass = match theme.material_on(theme.material.surface, SurfaceTier::Ground) {
        Material::Backdrop(material) => div().backdrop(material),
        solid => div().bg(solid.background()),
    };
    // Colour behind the glass, so it has something to frost. Add a stripe to extend.
    let stripes = [0.0, 0.33, 0.6].map(|hue| div().flex_1().bg(hsla(hue, 0.7, 0.55, 1.)));
    let panel = |title: &'static str, body: AnyElement| {
        div()
            .flex()
            .flex_col()
            .gap(Space::Related.px(window, cx))
            .child(Text::caption(title))
            .child(body)
    };
    node("surface")
        .size_full()
        .overflow_y_scroll()
        .p(page)
        .flex()
        .flex_col()
        .gap(section)
        .child(Heading::h2("Surface depth"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(section)
                .child(panel("Ground", ground))
                .child(panel(
                    "Card (Raised1)",
                    Card::new("surface-card")
                        .content(|tier, window, cx| controls("card", tier, window, cx))
                        .into_any_element(),
                ))
                .child(panel(
                    "Card in a card (Raised2)",
                    Card::new("surface-outer")
                        .content(|tier, _, _| {
                            Card::new("surface-inner")
                                .tier(tier)
                                .content(|tier, window, cx| controls("inner", tier, window, cx))
                        })
                        .into_any_element(),
                ))
                .child(panel(
                    "Glass (Raised1)",
                    div()
                        .relative()
                        .p(group)
                        .rounded(px(16.))
                        .overflow_hidden()
                        .child(div().absolute().inset_0().flex().children(stripes))
                        .child(glass.relative().p(group).rounded(px(12.)).child(on_glass))
                        .into_any_element(),
                )),
        )
        .into_any_element()
}

/// Opens the non-modal bottom sheet: the page behind stays live.
pub fn open(window: &mut Window, cx: &mut App) {
    let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .sheet(Placement::Bottom)
            .largest_undimmed_detent(0)
            .title("Sheet (Raised1)")
            .accessibility_id("surface-sheet")
            .content(|tier, window, cx| controls("sheet", tier, window, cx))
    });
    if let Err(error) = opened {
        log::error!("widgets: cannot open the surface sheet: {error}");
    }
}

/// The controls under test, on `tier`; `key` keeps each panel's state apart.
fn controls(key: &'static str, tier: SurfaceTier, window: &mut Window, cx: &mut App) -> AnyElement {
    let id = |what: &str| ElementId::Name(SharedString::from(format!("surface-{key}-{what}")));
    let field = window.use_keyed_state(id("field"), cx, |_, cx| {
        let field =
            cx.new(|cx| TextField::new(format!("surface-{key}-text"), cx).placeholder("Ada"));
        ElasticFieldState::new(field, cx)
    });
    let select = window.use_keyed_state(id("select"), cx, |_, cx| {
        let items = ["Apple", "Banana", "Cherry"].map(SelectItem::new).to_vec();
        let select = cx.new(|cx| SelectState::new(items, Some(0), cx));
        ElasticSelectState::new(select, cx)
    });
    div()
        .flex()
        .flex_col()
        .gap(Space::Related.px(window, cx))
        .w(px(WIDTH))
        .child(Text::muted("Muted text keeps 4.5:1 here.").tier(tier))
        .child(
            ElasticField::new(&field)
                .label("Name")
                .width(WIDTH)
                .tier(tier),
        )
        .child(
            ElasticSelect::new(&select)
                .label("Fruit")
                .width(WIDTH)
                .tier(tier),
        )
        .child(
            div()
                .flex()
                .gap(Space::Related.px(window, cx))
                .child(
                    Button::new(id("secondary"), "Secondary")
                        .variant(Variant::Secondary)
                        .tier(tier),
                )
                .child(
                    Button::new(id("ghost"), "Ghost")
                        .variant(Variant::Ghost)
                        .tier(tier),
                ),
        )
        .child(
            Switch::new(id("switch"), false)
                .label("Off")
                .width(WIDTH)
                .tier(tier),
        )
        .child(
            Slider::new(id("slider"), 40.)
                .label("Level")
                .width(WIDTH)
                .tier(tier),
        )
        .into_any_element()
}
