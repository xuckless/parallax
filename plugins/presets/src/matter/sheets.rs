// Values ported from androidx/androidx compose/material3/material3 (tokens/*.kt, MotionScheme.kt) @ 76990c62 and @ 5086ec67 (material3 1.5.0). Copyright The
// Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.

//! Matter's theme sheets: shapes, sizes and state colours per widget part. Values: Compose `material3` tokens
//! (`ShapeTokens`, `MenuTokens`, `DialogTokens`, `SliderTokens`, `SwitchTokens`, `FabBaselineTokens`,
//! `AssistChipTokens`, `FilterChipTokens`, `FilledCardTokens`, `SheetBottomTokens`, `NavigationBarTokens`;
//! third_party/androidx/PORTED.md), each checked against the Compose reference app on the emulator; "measured" marks
//! a value read from it (docs/presets-matter.md). To add a row: a `.part` or `.part_state` line in the widget's sheet.

use super::colors::hsla as color;
use material_colors::scheme::Scheme;
use parallax::gpui::{Styled, px};
use parallax::widgets::{
    BottomAppBarPart, ButtonGroupPart, ButtonPart, ButtonVariant, CardPart, CarouselPart,
    ColorTokens, DialogPart, FloatingToolbarPart, MenuPart, NavigationDrawerPart, Presentation,
    ProgressPart, SearchBarPart, SegmentedPart, SliderPart, SpinnerPart, SplitButtonPart, State,
    StateStyle, TabBarPart, TabsPart, ThemeStyles, TimeDialPart, ToastPart, TogglePart,
    TooltipPart, text_field::TextFieldPart,
};

pub(super) fn styles(scheme: &Scheme, colors: &ColorTokens) -> ThemeStyles {
    let mut s = ThemeStyles::default();
    let on_surface = color(scheme.on_surface);
    // Disabled containers and outlines: on-surface at 12 %; disabled labels at 38 % (measured E7E1E8 / E3DCE4).
    let disabled_fill = color(scheme.surface).blend(on_surface.opacity(0.12));
    let disabled_label = on_surface.opacity(0.38);
    let none = parallax::gpui::transparent_black();
    // Shapes: ShapeTokens CornerFull, CornerExtraSmall (4), CornerSmall (8), CornerMedium (12), CornerLarge (16),
    // CornerExtraLarge (28).
    s.button = s
        .button
        .all(|s| {
            // The ring is a shadow outside the button (`parts.ring`), so the root keeps no room for it: the hit box
            // is the button, at least 48 (measured: Compose's node is the 40 high button in a 48 touch box).
            s.part(ButtonPart::Root, |s| s.border_0())
                .part(ButtonPart::Surface, |s| s.rounded_full())
                .part_state(ButtonPart::Surface, State::Disabled, |s| {
                    s.bg(disabled_fill).text_color(disabled_label)
                })
        })
        // OutlinedButton: OutlineVariant (measured CAC4D0), not Outline.
        .variant(ButtonVariant::Outline, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.border_1()
                    .border_color(colors.border)
                    .text_color(colors.primary)
            })
        })
        // TextButton: the primary colour, 12 a side (TextButtonContentPadding; measured 62 dp for "Ghost").
        .variant(ButtonVariant::Ghost, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.px(px(12.)).text_color(colors.primary)
            })
            .part_state(ButtonPart::Surface, State::Disabled, |s| s.bg(none))
        })
        // ElevatedButton: SurfaceContainerLow with a primary label (measured F7F2FA).
        .variant(ButtonVariant::Elevated, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.bg(color(scheme.surface_container_low))
                    .border_color(color(scheme.surface_container_low))
                    .text_color(colors.primary)
            })
        })
        // FabPrimaryTokens (1.5: the container is PrimaryContainer, measured EADDFF / 21005D), CornerLarge 16
        // (measured 15.6 on the 56 FAB).
        .variant(ButtonVariant::Fab, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.rounded(px(16.))
                    .bg(color(scheme.primary_container))
                    .border_color(color(scheme.primary_container))
                    .text_color(color(scheme.on_primary_container))
            })
        })
        // Chips: 32 high (ControlSize::Small), CornerSmall 8 (measured 7.8), OutlineVariant 1 (measured CAC4D0);
        // selected: SecondaryContainer, no outline (measured E8DEF8); disabled: outline on-surface 12 %.
        .variant(ButtonVariant::Chip, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.rounded(px(8.))
                    .border_1()
                    .border_color(colors.border)
                    .text_color(color(scheme.on_surface_variant))
            })
            .part_state(ButtonPart::Surface, State::Selected, |s| {
                s.bg(color(scheme.secondary_container))
                    .border_color(color(scheme.secondary_container))
                    .text_color(color(scheme.on_secondary_container))
            })
            .part_state(ButtonPart::Surface, State::Disabled, |s| {
                s.bg(none).border_color(on_surface.opacity(0.12))
            })
        });
    // SwitchTokens: unselected track SurfaceContainerHighest with a 2 Outline border and an Outline handle
    // (measured E6E0E9 / 79747E).
    let (primary, outline) = (colors.primary, color(scheme.outline));
    s.switch = s
        .switch
        .part(TogglePart::Indicator, |s| {
            s.rounded_full()
                .border_2()
                .border_color(outline)
                .bg(color(scheme.surface_container_highest))
        })
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.border_color(primary).bg(primary)
        })
        .part_state(TogglePart::Indicator, State::Disabled, |s| {
            s.border_color(on_surface.opacity(0.12)).bg(disabled_fill)
        })
        .part(TogglePart::Thumb, |s| s.rounded_full().bg(outline))
        .part_state(TogglePart::Thumb, State::Checked, |s| {
            s.bg(color(scheme.on_primary))
        })
        .part_state(TogglePart::Thumb, State::Disabled, |s| {
            s.bg(color(scheme.surface))
        });
    // CheckboxTokens / RadioButtonTokens: a 2 OnSurfaceVariant outline, Primary when on (the check box then fills
    // solid); disabled at on-surface 38 %. Labels are Compose's default `Text`, bodyLarge 16 / 24 (measured: "Off"
    // 24 high, "Unchecked" 83 wide).
    let variant = color(scheme.on_surface_variant);
    let label = |s: StateStyle| s.text_size(px(16.)).line_height(px(24.));
    s.switch = s.switch.part(TogglePart::Label, label);
    s.checkbox = s
        .checkbox
        .part(TogglePart::Indicator, |s| {
            s.rounded(px(2.)).border_2().border_color(variant)
        })
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.border_color(primary)
        })
        .part_state(TogglePart::Indicator, State::Mixed, |s| {
            s.border_color(primary)
        })
        .part_state(TogglePart::Indicator, State::Disabled, |s| {
            s.border_color(disabled_label)
        })
        .part(TogglePart::Label, label);
    s.radio = s
        .radio
        .part(TogglePart::Indicator, |s| {
            s.border_2().border_color(variant)
        })
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.border_color(primary)
        })
        .part_state(TogglePart::Indicator, State::Disabled, |s| {
            s.border_color(disabled_label)
        })
        .part(TogglePart::Label, label);
    // SliderTokens: the handle's 4 x 44 is `parts.track.thumb_width` and `slider_thumb`; it narrows to 2 pressed.
    // Inactive track SecondaryContainer (measured E8DEF8).
    let inactive = color(scheme.secondary_container);
    s.slider = s
        .slider
        .part(SliderPart::Track, |s| s.rounded_full().bg(inactive))
        // Disabled: the inactive track on-surface 12 % (measured E3DCE4), the active one 38 %.
        .part_state(SliderPart::Track, State::Disabled, |s| {
            s.bg(on_surface.opacity(0.12))
        })
        .part_state(SliderPart::Range, State::Disabled, |s| s.bg(disabled_label))
        .part(SliderPart::Range, |s| s.rounded_full())
        .part(SliderPart::Thumb, |s| s.rounded_full())
        .part_state(SliderPart::Thumb, State::Pressed, |s| s.w(px(2.)));
    s.progress = s
        .progress
        .part(ProgressPart::Track, |s| s.rounded_full().bg(inactive))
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
        })
        // Supporting and error text: bodySmall 12, 16 in from the field's edge (measured).
        .part(TextFieldPart::HelperText, |s| {
            s.text_size(px(12.)).pl(px(16.))
        })
        .part(TextFieldPart::ErrorText, |s| {
            s.text_size(px(12.)).pl(px(16.))
        })
        // Disabled: no fill, the outline at on-surface 12 % (measured E3DCE4).
        .part_state(TextFieldPart::Field, State::Disabled, |s| {
            s.bg(none).border_color(on_surface.opacity(0.12))
        });
    // MenuTokens: CornerExtraSmall, SurfaceContainer, no outline; Menu.kt: 8 above and below the items
    // (DropdownMenuVerticalPadding), 112 at least (measured 116.6 for "Send feedback"), items 48 high and 12 a side.
    s.menu = s
        .menu
        .part(MenuPart::Surface, |s| {
            s.rounded(px(4.))
                .py(px(8.))
                .min_w(px(112.))
                .border_color(none)
                .bg(color(scheme.surface_container))
        })
        .part(MenuPart::Item, |s| s.h(px(48.)).px(px(12.)))
        // Labels 14 / 20 (measured: "Send feedback" 92 wide, 20 high). M3 rows keep no check column: it shows only
        // on a checked row.
        .part(MenuPart::ItemLabel, |s| {
            s.text_size(px(14.)).line_height(px(20.))
        })
        .part(MenuPart::Check, |s| s.hidden())
        .part_state(MenuPart::Check, State::Checked, |s| s.flex());
    s.dialog = s
        .dialog
        .variant(Presentation::Center, |s| {
            s.part(DialogPart::Surface, |s| {
                s.rounded(px(28.))
                    .p(px(24.))
                    .border_color(none)
                    .bg(color(scheme.surface_container_high))
            })
        })
        // SheetBottomTokens: CornerExtraLargeTop 28, SurfaceContainerLow.
        .variant(
            Presentation::Sheet(parallax::widgets::Placement::Bottom),
            |s| {
                s.part(DialogPart::Surface, |s| {
                    s.rounded_t(px(28.))
                        .border_color(none)
                        .bg(color(scheme.surface_container_low))
                })
            },
        );
    // FilledCardTokens (Compose's default `Card`): CornerMedium 12, SurfaceContainerHighest, no outline
    // (measured E6E0E9, 11.7).
    s.card = s.card.part(CardPart::Root, |s| {
        s.rounded(px(12.))
            .border_color(none)
            .bg(color(scheme.surface_container_highest))
    });
    let inverse = color(scheme.inverse_surface);
    let on_inverse = color(scheme.inverse_on_surface);
    s.tooltip = s.tooltip.part(TooltipPart::Surface, |s| {
        s.rounded(px(4.)).bg(inverse).text_color(on_inverse)
    });
    s.toast = s.toast.part(ToastPart::Surface, |s| {
        s.rounded(px(4.)).bg(inverse).text_color(on_inverse)
    });
    // TimePicker (measured: the face E6E0E9 / 36343B, SurfaceContainerHighest; the selector, hand and centre Primary,
    // the number under the selector OnPrimary; the header's hour and minute boxes 57 digits on
    // SurfaceContainerHighest, the selected one PrimaryContainer / OnPrimaryContainer; corners 8).
    let primary = color(scheme.primary);
    s.time_dial = s
        .time_dial
        .part(TimeDialPart::Face, |s| {
            s.bg(color(scheme.surface_container_highest))
        })
        .part(TimeDialPart::Selector, |s| s.bg(primary))
        .part(TimeDialPart::Hand, |s| s.bg(primary))
        .part(TimeDialPart::Centre, |s| s.bg(primary))
        .part(TimeDialPart::SelectedNumber, |s| {
            s.text_color(color(scheme.on_primary))
        })
        .part(TimeDialPart::HourToggle, |s| {
            s.rounded(px(8.))
                .text_size(px(57.))
                .bg(color(scheme.surface_container_highest))
        })
        .part(TimeDialPart::MinuteToggle, |s| {
            s.rounded(px(8.))
                .text_size(px(57.))
                .bg(color(scheme.surface_container_highest))
        })
        .part_state(TimeDialPart::HourToggle, State::Selected, |s| {
            s.bg(color(scheme.primary_container))
                .text_color(color(scheme.on_primary_container))
        })
        .part_state(TimeDialPart::MinuteToggle, State::Selected, |s| {
            s.bg(color(scheme.primary_container))
                .text_color(color(scheme.on_primary_container))
        });
    // ButtonGroup items (ToggleButton): 16 a side (ToggleButtonDefaults: ButtonSmallTokens.LeadingSpace, Space200);
    // at rest SurfaceContainer with an OnSurfaceVariant label (measured F3EDF7 / 211F26), selected Primary / OnPrimary
    // (6750A4 / D0BCFF). FloatingToolbar: a SurfaceContainer pill (160 x 64, measured F3EDF7 / 211F26).
    s.button_group = s
        .button_group
        .part(ButtonGroupPart::Item, |s| {
            s.px(px(16.))
                .bg(color(scheme.surface_container))
                .text_color(color(scheme.on_surface_variant))
        })
        .part_state(ButtonGroupPart::Item, State::Selected, |s| {
            s.bg(color(scheme.primary))
                .text_color(color(scheme.on_primary))
        });
    s.floating_toolbar = s.floating_toolbar.part(FloatingToolbarPart::Content, |s| {
        s.bg(color(scheme.surface_container))
    });
    // ContainedLoadingIndicator: a PrimaryContainer circle under an OnPrimaryContainer shape (measured EADDFF under
    // 21005D light, the shape EADDFF dark; LoadingIndicator.kt's contained colours).
    s.spinner = s.spinner.part(SpinnerPart::Container, |s| {
        s.bg(color(scheme.primary_container))
            .text_color(color(scheme.on_primary_container))
    });
    // ModalDrawerSheet: 360 wide on SurfaceContainerLow (measured F7F2FA / 1D1B20); items 56 high, 12 in from each
    // side, the selected pill SecondaryContainer and Full (measured E8DEF8 / 4A4458, 28). DockedSearchBar: 56 high
    // on SurfaceContainerHigh, Full (measured ECE6F0 / 2B2930, 28).
    s.navigation_drawer = s
        .navigation_drawer
        .part(NavigationDrawerPart::Root, |s| {
            s.w(px(360.))
                .px(px(12.))
                .bg(color(scheme.surface_container_low))
        })
        .part(NavigationDrawerPart::Item, |s| s.h(px(56.)))
        .part(NavigationDrawerPart::ItemIndicator, |s| {
            s.rounded_full().bg(color(scheme.secondary_container))
        });
    s.search_bar = s.search_bar.part(SearchBarPart::Root, |s| {
        s.h(px(56.))
            .rounded_full()
            .bg(color(scheme.surface_container_high))
    });
    // BottomAppBar (AppBar.kt @ 5086ec67): 80 high on SurfaceContainer (measured F3EDF7 / 211F26), 4 in at the start,
    // top and end; the floating action button 12 from the end and 8 from the top.
    s.bottom_app_bar = s
        .bottom_app_bar
        .part(BottomAppBarPart::Root, |s| {
            s.h(px(80.))
                .px(px(4.))
                .pt(px(4.))
                .bg(color(scheme.surface_container))
        })
        .part(BottomAppBarPart::Actions, |s| s.gap(px(0.)))
        .part(BottomAppBarPart::Fab, |s| {
            s.self_start().pt(px(8.)).pr(px(12.))
        });
    // NavigationBarTokens: SurfaceContainer (measured F3EDF7), the active indicator SecondaryContainer and Full.
    s.tab_bar = s
        .tab_bar
        .part(TabBarPart::Root, |s| s.bg(color(scheme.surface_container)))
        .part(TabBarPart::Indicator, |s| {
            s.rounded_full().bg(color(scheme.secondary_container))
        });
    s.tabs = s
        .tabs
        .part(TabsPart::Indicator, |s| s.h(px(3.)).rounded_t(px(3.)));
    // OutlinedSegmentedButtonTokens: a Full capsule with a 1 Outline border (measured 79747E), the selected segment
    // SecondaryContainer edge to edge (measured E8DEF8): the thumb is flat, clipped by the capsule.
    s.segmented = s
        .segmented
        .part(SegmentedPart::Track, |s| {
            s.rounded_full().border_1().border_color(colors.input)
        })
        .part(SegmentedPart::Thumb, |s| {
            s.rounded(px(0.))
                .bg(color(scheme.secondary_container))
                .shadow(Vec::new())
        });
    s
}

/// Over the rows every look derives (derived.rs): the split button's halves 2 apart with 4 inner corners
/// (SplitButtonDefaults, measured 58.7 + 2 + 49.9, inner radius 3.9) and carousel pages at corner 28
/// (CarouselDefaults ExtraLarge, measured 28.6).
pub(super) fn expressive(mut s: ThemeStyles) -> ThemeStyles {
    let inner = px(4.);
    s.split_button = s
        .split_button
        .part(SplitButtonPart::Main, |s| {
            s.rounded_tr(inner).rounded_br(inner)
        })
        .part(SplitButtonPart::Arrow, |s| {
            s.rounded_tl(inner).rounded_bl(inner)
        })
        .part(SplitButtonPart::Separator, |s| {
            s.w(px(2.)).bg(parallax::gpui::transparent_black())
        });
    s.carousel = s
        .carousel
        .part(CarouselPart::Viewport, |s| s.rounded(px(0.)))
        .part(CarouselPart::Page, |s| s.rounded(px(28.)));
    s
}
