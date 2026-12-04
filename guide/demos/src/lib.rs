//! The guide's live demos, one function per `demo=<id>` block in guide/*.md, compiled by `cargo check -p guide-demos`.
//! The docs and this file must match exactly: tests/docs_match.rs fails when a block differs from its function here.
//! To add a demo: write the block in a guide page, paste it here as `demo_<id>`, run `cargo test -p guide-demos`.
//! Every demo has the signature in guide/README.md: `fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement`.
// Each demo is #[rustfmt::skip]: rustfmt would reflow it and break the exact match tests/docs_match.rs checks.
#![allow(unused_imports, clippy::redundant_closure)]

use parallax::prelude::*;

/// The homepage's "Write it once" sample, shown on the page character for character (so rustfmt keeps off it).
#[rustfmt::skip]
pub mod hello;

/// The docs site's live-demo host: the id → demo table and the web bundle's `mount` (docs/docs-site.md).
pub mod host;

/// The homepage's islands (docs/site.md).
pub mod site;

/// The homepage's "Write it once" app (site_once).
#[rustfmt::skip]
pub mod once;

/// The homepage's widget showcase: the generic widgets composed for its device frames.
pub mod showcase;

/// The homepage's own palette, type and corners as one widgets theme (`data-theme="site"`).
pub mod site_theme;

/// The widget gallery's demos: the presets page's widget sections (docs/site.md, `scripts/gallery-preview.sh`) and
/// the homepage's Widgets tab. The 3D viewport only with the `gallery` feature, so the deployed bundle has no wgpu
/// renderer of its own.
pub mod gallery;

#[rustfmt::skip]
pub fn demo_button(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("save")
        .variant(ButtonVariant::Primary)
        .child("Save")
        .on_click(|_, _, _| log::info!("saved"))
}

#[rustfmt::skip]
pub fn demo_button_variants(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().flex_wrap().gap_2().children([
        Button::new("primary").variant(ButtonVariant::Primary).child("Primary"),
        Button::new("secondary").variant(ButtonVariant::Secondary).child("Secondary"),
        Button::new("outline").variant(ButtonVariant::Outline).child("Outline"),
        Button::new("ghost").variant(ButtonVariant::Ghost).child("Ghost"),
        Button::new("danger").variant(ButtonVariant::Danger).child("Danger"),
        Button::new("off").disabled(true).child("Disabled"),
    ])
}

#[rustfmt::skip]
pub fn demo_switch(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let on = window.use_keyed_state("wifi", cx, |_, _| false);
    Switch::new("wifi")
        .checked(*on.read(cx))
        .child("Wi-Fi")
        .on_change(move |value, _, _, cx| on.update(cx, |on, cx| { *on = value; cx.notify(); }))
}

#[rustfmt::skip]
pub fn demo_checkbox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let state = window.use_keyed_state("files", cx, |_, _| CheckboxState::Indeterminate);
    Checkbox::new("files")
        .state(*state.read(cx))
        .child("All files")
        .on_change(move |value, _, _, cx| state.update(cx, |state, cx| { *state = value; cx.notify(); }))
}

#[rustfmt::skip]
pub fn demo_radio(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let chosen = window.use_keyed_state("size", cx, |_, _| 1usize);
    RadioGroup::new("size")
        .accessibility_label("Size")
        .selected_index(Some(*chosen.read(cx)))
        .on_change(move |ix, _, _, cx| chosen.update(cx, |chosen, cx| { *chosen = ix; cx.notify(); }))
        .radios(["Small", "Medium", "Large"].map(|label| Radio::new(label).child(label)))
}

#[rustfmt::skip]
pub fn demo_slider(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let volume = window.use_keyed_state("volume", cx, |_, _| {
        SliderState::new().min(0.).max(10.).step(1.).default_value(4.)
    });
    Slider::new(&volume)
        .accessibility_label("Volume")
        .value_text(|value| format!("{value} of 10").into())
}

#[rustfmt::skip]
pub fn demo_progress(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().flex_col().gap_2()
        .child(ProgressBar::new("upload").accessibility_label("Upload").value(Some(60.)))
        .child(ProgressBar::new("busy").accessibility_label("Syncing"))
}

#[rustfmt::skip]
pub fn demo_spinner(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().items_center().gap_4()
        .child(Spinner::new("circular").accessibility_label("Loading").look(SpinnerLook::Circular))
        .child(Spinner::new("spokes").accessibility_label("Refreshing").look(SpinnerLook::Spokes))
}

#[rustfmt::skip]
pub fn demo_text_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    window.use_keyed_state("name", cx, |_, cx| {
        text_field::TextField::new("name", cx).label("Name").placeholder("Ada")
    })
}

#[rustfmt::skip]
pub fn demo_select(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let fruit = window.use_keyed_state("fruit", cx, |_, cx| {
        let items = ["Apple", "Banana", "Cherry"].map(SelectItem::new);
        SelectState::new(items.to_vec(), Some(1), cx)
    });
    Select::new("fruit", &fruit).label("Fruit").placeholder("Pick a fruit")
}

#[rustfmt::skip]
pub fn demo_combobox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let language = window.use_keyed_state("language", cx, |window, cx| {
        let items = ["Rust", "Ruby", "Python", "Swift"].map(SelectItem::new);
        ComboboxState::new(
            items.to_vec(),
            None,
            |cx| text_field::TextField::new("language-field", cx).label("Language"),
            window,
            cx,
        )
    });
    Combobox::new("language", &language).label("Language").cleanable(true)
}

#[rustfmt::skip]
pub fn demo_menu(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    DropdownMenu::new("edit")
        .trigger(Button::new("edit-button").variant(ButtonVariant::Secondary).child("Edit"))
        .items([
            MenuItem::new("Cut").shortcut("Ctrl+X").on_select(|_, _| log::info!("cut")),
            MenuItem::new("Delete").danger().on_select(|_, _| log::info!("delete")),
            MenuItem::separator(),
            MenuItem::submenu("Share", [MenuItem::new("Mail").on_select(|_, _| log::info!("mail"))]),
        ])
}

#[rustfmt::skip]
pub fn demo_popover(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Popover::new("details")
        .trigger(Button::new("details-button").variant(ButtonVariant::Secondary).child("Details"))
        .content(|_, _, _| div().p_3().child("Saved files stay on this device."))
}

#[rustfmt::skip]
pub fn demo_tooltip(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Tooltip::new("bold-tip", "Bold text").trigger(Button::new("bold").child("B"))
}

#[rustfmt::skip]
pub fn demo_dialog(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("delete").variant(ButtonVariant::Danger).child("Delete…").on_click(|_, window, cx| {
        let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
            dialog
                .alert()
                .title("Delete the file?")
                .description("This cannot be undone.")
                .footer(Button::new("cancel").child("Cancel"))
        });
        if let Err(error) = opened {
            log::error!("cannot open the dialog: {error}");
        }
    })
}

#[rustfmt::skip]
pub fn demo_sheet(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("filters").child("Filters").on_click(|_, window, cx| {
        let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
            dialog
                .sheet(Placement::Bottom)
                .detents([Detent::MEDIUM, Detent::LARGE])
                .title("Filters")
                .child("Drag the handle down to close.")
        });
        if let Err(error) = opened {
            log::error!("cannot open the sheet: {error}");
        }
    })
}

#[rustfmt::skip]
pub fn demo_toast(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("toast").variant(ButtonVariant::Primary).child("Show toast").on_click(|_, window, cx| {
        let toast = Toast::new("Saved").description("The file is on this device.").status(Status::Success);
        if let Err(error) = Toasts::show(window, cx, toast) {
            log::error!("cannot show the toast: {error}");
        }
    })
}

#[rustfmt::skip]
pub fn demo_list(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    List::new("settings").list_style(ListStyle::InsetGrouped).section(
        ListSection::new("about")
            .header("About")
            .row(ListRow::new("model").title("Model").subtitle("Parallax One"))
            .row(ListRow::new("version").title("Version")),
    )
}

#[rustfmt::skip]
pub fn demo_virtual_list(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let inbox = window.use_keyed_state("inbox", cx, |_, cx| VirtualListState::new([500], cx));
    VirtualList::new("inbox", &inbox)
        .accessibility_label("Inbox")
        .h(px(200.))
        .row(|ix: RowIndex, _, _| ListRow::new(("mail", ix.row)).title(format!("Message {}", ix.row + 1)))
}

#[rustfmt::skip]
pub fn demo_card_avatar(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    div().flex().items_center().gap_4()
        .child(Card::new("trip").header("Lisbon").child("Three days by the sea"))
        .child(Avatar::new().name("Ada Lovelace").status(AvatarStatus::Online))
}

#[rustfmt::skip]
pub fn demo_tabs(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let section = window.use_keyed_state("section", cx, |_, _| 0usize);
    let panels = [("Overview", "A light, fast laptop."), ("Specs", "16 GB, 1 TB.")];
    Tabs::new("sections")
        .selected(*section.read(cx))
        .tabs(panels.map(|(label, panel)| TabItem::new(label).panel(div().py_2().child(panel))))
        .on_change(move |ix, _, cx| section.update(cx, |section, cx| { *section = ix; cx.notify(); }))
}

#[rustfmt::skip]
pub fn demo_segmented(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let view = window.use_keyed_state("view", cx, |_, _| 0usize);
    SegmentedControl::new("view")
        .selected(*view.read(cx))
        .segments(["Day", "Week", "Month"].map(SegmentItem::new))
        .on_change(move |ix, _, cx| view.update(cx, |view, cx| { *view = ix; cx.notify(); }))
}

#[rustfmt::skip]
pub fn demo_tab_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let selected = window.use_keyed_state("tab", cx, |_, _| 0usize);
    TabBar::new("tabs")
        .safe_area(false)
        .selected(*selected.read(cx))
        .item(TabBarItem::new("Feed").icon(div().size_full().border_2().rounded_full()))
        .item(TabBarItem::new("Inbox").icon(div().size_full().border_2()).badge("2"))
        .on_select(move |ix, _, cx| selected.update(cx, |selected, cx| { *selected = ix; cx.notify(); }))
}

#[rustfmt::skip]
pub fn demo_app_bar(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    AppBar::new("feed").title("Feed").safe_area(false)
}

#[rustfmt::skip]
pub fn demo_calendar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let calendar = window.use_keyed_state("calendar", cx, |window, cx| CalendarState::new(window, cx));
    Calendar::new("calendar", &calendar)
}

#[rustfmt::skip]
pub fn demo_date_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let picker = window.use_keyed_state("picker", cx, |window, cx| DatePickerState::new(window, cx));
    DatePicker::new("date", &picker).label("Pick a date").cleanable(true)
}

#[rustfmt::skip]
pub fn demo_time_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let time = window.use_keyed_state("time", cx, |window, cx| TimeFieldState::new(window, cx));
    TimeField::new("time", &time).label("Start time")
}

#[rustfmt::skip]
pub fn demo_color_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let picker = window.use_keyed_state("color", cx, |_, cx| {
        ColorPickerState::new("color", cx).default_value(rgb(0x3366cc))
    });
    ColorPicker::new(&picker)
}

#[rustfmt::skip]
pub fn demo_animated(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*, widgets::*};
    let wide = window.use_keyed_state("wide", cx, |_, _| false);
    let width = window.animated("width", px(if *wide.read(cx) { 300. } else { 80. }), Spring::GENTLE, cx);
    div().flex().flex_col().gap_2()
        .child(div().h(px(24.)).w(width).bg(rgb(0xff4a1c)))
        .child(Button::new("toggle").child("Toggle").on_click(move |_, _, cx| {
            wide.update(cx, |wide, cx| { *wide = !*wide; cx.notify(); })
        }))
}

#[rustfmt::skip]
pub fn demo_chain(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*};
    use std::time::Duration;
    div().size(px(48.)).bg(rgb(0xff4a1c))
        .animate("chip")
        .fade_in().duration(Duration::from_millis(300))
        .then().scale(0.6, 1.)
}

#[rustfmt::skip]
pub fn demo_glass(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::BackdropMaterial, prelude::*};
    div().relative().p_6()
        .child(div().absolute().inset_0().flex().children(
            [0xef4444, 0x22c55e, 0x3366cc, 0xeab308].map(|color| div().flex_1().h_full().bg(rgb(color))),
        ))
        .child(div().rounded(px(16.)).p_4().backdrop(BackdropMaterial::glass()).child("Glass"))
}

#[rustfmt::skip]
pub fn demo_hdr(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::{solid_background, white}, prelude::*};
    div().size(px(96.)).bg(solid_background(white()).brightness(2.0))
}

#[rustfmt::skip]
pub fn demo_looks(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    use parallax_presets::LOOKS;
    div().flex().flex_wrap().gap_2().children(LOOKS.map(|(name, look)| {
        Button::new(name).variant(ButtonVariant::Secondary).child(name).on_click(move |_, _, cx| {
            match parallax::platform::behaviour::current_behaviour() {
                Ok(row) => look.theme(Appearance::Dark, &row).set(cx),
                Err(error) => log::error!("no behaviour row: {error}"),
            }
        })
    }))
}
