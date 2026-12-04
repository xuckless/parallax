// Values read from libadwaita's public documentation; see third_party/libadwaita/PORTED.md. No stylesheet source.

//! Donux's theme sheets: shapes and surface colours per widget part. Radii and heights are the parity table's
//! (`// measure:` where the end phase still checks them). To add a row: a `.part` or `.part_state` line in the
//! widget's sheet.

use parallax::gpui::{Styled, px};
use parallax::widgets::{
    ButtonPart, ButtonVariant, CardPart, ColorTokens, DialogPart, ExpanderPart, LevelBarPart, ListPart,
    ListStyle, MenuPart,
    PopoverPart, Presentation, ProgressPart, ScrollbarPart, SegmentedPart, SelectPart, SliderPart,
    State, TabsPart, ThemeStyles, ToastPart, TogglePart, TooltipPart, text_field::TextFieldPart,
};

use super::{Palette, WINDOW_RADIUS};

pub(super) fn styles(p: &Palette, colors: &ColorTokens) -> ThemeStyles {
    let mut s = ThemeStyles::default();
    let white = parallax::gpui::white();
    // Buttons: radius 6; the flat style is Ghost; `.pill` is an app's `rounded_full()` on the surface part.
    s.button = s
        .button
        .all(|s| s.part(ButtonPart::Surface, |s| s.rounded(px(6.))))
        .variant(ButtonVariant::Outline, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.border_1().border_color(colors.border)
            })
        });
    s.switch = s
        .switch
        .part(TogglePart::Indicator, |s| s.rounded_full())
        .part(TogglePart::Thumb, |s| s.rounded_full());
    // measure: the check box radius.
    s.checkbox = s
        .checkbox
        .part(TogglePart::Indicator, |s| s.rounded(px(4.)));
    s.radio = s.radio.part(TogglePart::Indicator, |s| s.rounded_full());
    s.slider = s
        .slider
        .part(SliderPart::Track, |s| s.rounded_full())
        .part(SliderPart::Range, |s| s.rounded_full())
        .part(SliderPart::Thumb, |s| s.rounded_full());
    s.progress = s
        .progress
        .part(ProgressPart::Track, |s| s.rounded_full())
        .part(ProgressPart::Indicator, |s| s.rounded_full());
    // An entry is filled like a button, 34 high, radius 6; focus draws the 2 px accent outline.
    s.text_field = s
        .text_field
        .part(TextFieldPart::Field, |s| {
            s.h(px(34.)).rounded(px(6.)).bg(colors.secondary)
        })
        .part_state(TextFieldPart::Field, State::Focused, |s| {
            s.border_1().border_color(colors.ring)
        })
        .part_state(TextFieldPart::Field, State::Invalid, |s| {
            s.border_1().border_color(colors.danger)
        });
    // Menu popover: radius 12, padding 6, row radius 6.
    s.menu = s
        .menu
        .part(MenuPart::Surface, |s| s.rounded(px(12.)).p(px(6.)))
        .part(MenuPart::Item, |s| s.rounded(px(6.)));
    s.popover = s.popover.part(PopoverPart::Surface, |s| s.rounded(px(12.))); // measure
    for sheet in [&mut s.select, &mut s.combobox] {
        *sheet = sheet
            .clone()
            .part(SelectPart::Surface, |s| s.rounded(px(12.)).p(px(6.)))
            .part(SelectPart::Option, |s| s.rounded(px(6.)));
    }
    // measure: the alert dialog's radius; `--window-radius` is the floating window's.
    s.dialog = s.dialog.variant(Presentation::Center, |s| {
        s.part(DialogPart::Surface, |s| s.rounded(px(WINDOW_RADIUS)))
    });
    s.card = s
        .card
        .part(CardPart::Root, |s| s.rounded(px(12.)).bg(p.card_bg.hsla()));
    // Boxed list: one card of rows, radius 12.
    s.list = s.list.variant(ListStyle::InsetGrouped, |s| {
        s.part(ListPart::Section, |s| {
            s.rounded(px(12.)).bg(p.card_bg.hsla())
        })
    });
    s.tooltip = s.tooltip.part(TooltipPart::Surface, |s| {
        s.rounded(px(6.)).text_color(white) // measure: radius
    });
    // Capsule, dark, white text.
    s.toast = s
        .toast
        .part(ToastPart::Surface, |s| s.rounded_full().text_color(white));
    s.tabs = s.tabs.part(TabsPart::Tab, |s| s.rounded(px(6.))); // measure
    // Linked toggles; the active one takes `--active-toggle-bg-color`.
    s.segmented = s
        .segmented
        .part(SegmentedPart::Track, |s| {
            s.rounded(px(6.)).bg(colors.secondary)
        })
        .part(SegmentedPart::Thumb, |s| {
            s.rounded(px(6.)).bg(p.active_toggle_bg.hsla())
        });
    s.scrollbar = s.scrollbar.part(ScrollbarPart::Thumb, |s| s.rounded_full());
    // The header bar's bottom line when content scrolls under it: `--headerbar-shade-color`.
    s.app_bar = s.app_bar.part(parallax::widgets::AppBarPart::Bar, |s| {
        s.border_b_1().border_color(p.headerbar_shade.hsla())
    });
    // The parity widgets (level bar, banner, expander row, spin button, split button, carousel) from the tokens, then
    // what the docs say: an expander row is a boxed-list row (radius 12, the card colour).
    let mut s = crate::derived::rows(s, colors, px(6.));
    s.expander = s
        .expander
        .part(ExpanderPart::Header, |s| s.rounded(px(12.))) // measure
        .part(ExpanderPart::Content, |s| s.bg(p.card_bg.hsla()));
    // measure: the discrete level bar's block radius.
    s.level_bar = s
        .level_bar
        .part(LevelBarPart::Empty, |s| s.rounded(px(3.)));
    s
}
