//! Every widget on the harness, one module each. To add one: write `<widget>.rs` (see `crate::subject`) and add ONE
//! line, `<widget>,`, to the table below. The picker and the review page list them in this order.

use parallax::gpui::{App, Window};

use crate::subject::DynSubject;

/// A subject's constructor.
pub type New = fn(&mut Window, &mut App) -> Box<dyn DynSubject>;

mod picker_kit;

macro_rules! subjects {
    ($($widget:ident),* $(,)?) => {
        $(pub mod $widget;)*
        /// Every registered subject's constructor, in picker order.
        pub const ALL: &[New] = &[$($widget::new),*];
    };
}

// The registry: one line per widget.
mod feedback;
pub mod overlay_kind;

subjects! {
    slider,
    switch,
    button,
    icons,
    card,
    avatar,
    list,
    expander,
    scroll,
    virtual_list,
    carousel,
    refresh,
    swipe,
    calendar,
    date_field,
    date_picker,
    time_field,
    time_dial,
    colour_picker,
    text_field,
    search_bar,
    select,
    select_list,
    combobox,
    spinner,
    progress,
    progress_ring,
    level_bar,
    level_bar_blocks,
    skeleton,
    badge,
    banner,
    toast,
    tooltip,
    checkbox,
    radio,
    segmented,
    button_group,
    split_button,
    spin_button,
    popover,
    menu,
    dialog,
    tabs,
    tab_bar,
    app_bar,
    bottom_app_bar,
    navigation_drawer,
    floating_toolbar,
}

/// The adapter every container widget's subject shares.
pub mod container;

/// The width of `text` at `size` in `font`, logical px (the window's text system).
pub fn text_width(window: &Window, font: &parallax::gpui::Font, text: &str, size: f32) -> f32 {
    let run = parallax::gpui::TextRun {
        len: text.len(),
        font: font.clone(),
        color: parallax::gpui::hsla(0., 0., 0., 1.),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(
                text.to_string().into(),
                parallax::gpui::px(size),
                &[run],
                None,
            )
            .width,
    )
}
