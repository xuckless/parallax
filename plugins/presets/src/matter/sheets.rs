// Values ported from androidx/androidx compose/material3/material3 (tokens/*.kt, MotionScheme.kt) @ 76990c62. Copyright The
// Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.

//! Matter's theme sheets: shapes, sizes and state colours per widget part. Values: Compose `material3` tokens
//! (`ShapeTokens`, `MenuTokens`, `DialogTokens`, `SliderTokens`, `SwitchTokens`; third_party/androidx/PORTED.md).
//! To add a row: a `.part` or `.part_state` line in the widget's sheet. A value with no token source is a constant
//! with a `// measure:` comment.

use material_colors::scheme::Scheme;
use parallax::gpui::{Hsla, Styled, px, rgb};
use parallax::widgets::{
    ButtonPart, ButtonVariant, CardPart, ColorTokens, DialogPart, MenuPart, Presentation,
    ProgressPart, SegmentedPart, SliderPart, State, TabBarPart, TabsPart, ThemeStyles, ToastPart,
    TogglePart, TooltipPart, text_field::TextFieldPart,
};

fn color(c: material_colors::color::Rgb) -> Hsla {
    rgb((c.red as u32) << 16 | (c.green as u32) << 8 | c.blue as u32).into()
}

pub(super) fn styles(scheme: &Scheme, colors: &ColorTokens) -> ThemeStyles {
    let mut s = ThemeStyles::default();
    // Shapes: ShapeTokens CornerFull, CornerExtraSmall (4), CornerMedium (12), CornerExtraLarge (28).
    s.button = s
        .button
        .all(|s| s.part(ButtonPart::Surface, |s| s.rounded_full()))
        .variant(ButtonVariant::Outline, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.border_1().border_color(colors.input)
            })
        });
    s.switch = s
        .switch
        .part(TogglePart::Indicator, |s| s.rounded_full())
        .part(TogglePart::Thumb, |s| s.rounded_full());
    s.checkbox = s
        .checkbox
        .part(TogglePart::Indicator, |s| s.rounded(px(2.)));
    // SliderTokens: the handle's 4 x 44 is `parts.track.thumb_width` and `slider_thumb`; it narrows to 2 pressed.
    s.slider = s
        .slider
        .part(SliderPart::Track, |s| s.rounded_full())
        .part(SliderPart::Range, |s| s.rounded_full())
        .part(SliderPart::Thumb, |s| s.rounded_full())
        .part_state(SliderPart::Thumb, State::Pressed, |s| s.w(px(2.)));
    s.progress = s
        .progress
        .part(ProgressPart::Track, |s| s.rounded_full())
        .part(ProgressPart::Indicator, |s| s.rounded_full());
    // Outlined text field: radius 4, outline 1 -> 3 focused (OutlinedTextFieldTokens), TextFieldDefaults MinHeight 56.
    s.text_field = s
        .text_field
        .part(TextFieldPart::Field, |s| {
            s.h(px(56.))
                .rounded(px(4.))
                .border_1()
                .border_color(colors.input)
        })
        .part_state(TextFieldPart::Field, State::Focused, |s| {
            s.border_t(px(3.))
                .border_r(px(3.))
                .border_b(px(3.))
                .border_l(px(3.))
                .border_color(colors.primary)
        })
        .part_state(TextFieldPart::Field, State::Invalid, |s| {
            s.border_color(colors.danger)
        });
    s.menu = s
        .menu
        .part(MenuPart::Surface, |s| s.rounded(px(4.)))
        .part(MenuPart::Item, |s| s.h(px(48.))); // Menu.kt DropdownMenuItemDefaultMinHeight
    s.dialog = s.dialog.variant(Presentation::Center, |s| {
        s.part(DialogPart::Surface, |s| {
            s.rounded(px(28.))
                .p(px(24.))
                .bg(color(scheme.surface_container_high))
        })
    });
    s.card = s.card.part(CardPart::Root, |s| s.rounded(px(12.)));
    let inverse = color(scheme.inverse_surface);
    let on_inverse = color(scheme.inverse_on_surface);
    s.tooltip = s.tooltip.part(TooltipPart::Surface, |s| {
        s.rounded(px(4.)).bg(inverse).text_color(on_inverse)
    });
    s.toast = s.toast.part(ToastPart::Surface, |s| {
        s.rounded(px(4.)).bg(inverse).text_color(on_inverse)
    });
    s.tab_bar = s.tab_bar.part(TabBarPart::Indicator, |s| {
        s.rounded_full().bg(color(scheme.secondary_container))
    });
    s.tabs = s
        .tabs
        .part(TabsPart::Indicator, |s| s.h(px(3.)).rounded_t(px(3.)));
    s.segmented = s.segmented.part(SegmentedPart::Track, |s| {
        s.rounded_full().border_1().border_color(colors.input)
    });
    s
}
