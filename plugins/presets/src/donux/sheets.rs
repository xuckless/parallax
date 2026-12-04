// Measured from GNOME 51's widgets (scripts/gtk-ref.sh). Where a source is cited: values only, from libadwaita's
// src/stylesheet/*.scss @ 1.10.0 (LGPL, read for facts; no code copied). Ledger: third_party/libadwaita/PORTED.md.

//! Donux's theme sheets: shapes and surface colours per widget part, measured from GNOME 51's widgets
//! (docs/presets-donux.md). To add a row: a `.part` or `.part_state` line in the widget's sheet.

use parallax::gpui::{BoxShadow, FontWeight, Styled, point, px, rgba, transparent_black};
use parallax::widgets::{
    BannerPart, ButtonPart, ButtonVariant, CardPart, ColorTokens, DialogPart, ExpanderPart,
    LevelBarPart, ListPart, ListStyle, MenuPart, Placement, PopoverPart, Presentation,
    ProgressPart, ScrollbarPart, SegmentedPart, SelectPart, SliderPart, SpinButtonPart, State,
    TabsPart, ThemeStyles, ToastPart, TogglePart, TooltipPart, text_field::TextFieldPart,
};

use super::{ALERT_RADIUS, BUTTON_RADIUS, POPOVER_RADIUS, Palette, WINDOW_RADIUS};

pub(super) fn styles(p: &Palette, colors: &ColorTokens) -> ThemeStyles {
    let mut s = ThemeStyles::default();
    let white = parallax::gpui::white();
    // Buttons: radius 9 (measured). `.flat` is Ghost: no fill, the foreground at 7% hovered and 16% pressed
    // (ececed / dadadc light, 323235 / 464649 dark). `.destructive-action` is Danger: a tint with the destructive
    // text colour. Adwaita has no outline button: Outline is its default button (refapps/gtk says so too). `.pill` is
    // an app's `rounded_full()` on the surface part.
    let [danger, danger_hover, danger_active] = p.destructive_button.map(|c| c.hsla());
    let flat = |a: f32| parallax::gpui::Hsla {
        a: a * colors.foreground.a,
        ..colors.foreground
    };
    s.button = s
        .button
        .all(|s| {
            s.part(ButtonPart::Surface, |s| {
                s.rounded(px(BUTTON_RADIUS)).border_0()
            })
            .part(ButtonPart::Label, |s| s.font_weight(FontWeight::BOLD))
        })
        .variant(ButtonVariant::Outline, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.bg(colors.secondary)
                    .text_color(colors.secondary_foreground)
            })
            .part_state(ButtonPart::Surface, State::Hovered, |s| {
                s.bg(colors.secondary_hover)
            })
            .part_state(ButtonPart::Surface, State::Pressed, |s| {
                s.bg(colors.secondary_active)
            })
        })
        .variant(ButtonVariant::Ghost, |s| {
            s.part_state(ButtonPart::Surface, State::Hovered, |s| s.bg(flat(0.07)))
                .part_state(ButtonPart::Surface, State::Pressed, |s| s.bg(flat(0.16)))
        })
        .variant(ButtonVariant::Danger, |s| {
            s.part(ButtonPart::Surface, |s| {
                s.bg(danger).text_color(p.destructive_text.hsla())
            })
            .part_state(ButtonPart::Surface, State::Hovered, |s| s.bg(danger_hover))
            .part_state(ButtonPart::Surface, State::Pressed, |s| s.bg(danger_active))
        });
    // Disabled is the enabled look at half opacity (measured: 97bfef is the accent at 50% over fafafb), so each
    // variant keeps its rest colours under `Disabled`. To add a variant: a row.
    let transparent = parallax::gpui::transparent_black();
    let rest = [
        (
            ButtonVariant::Primary,
            colors.primary,
            colors.primary_foreground,
        ),
        (
            ButtonVariant::Secondary,
            colors.secondary,
            colors.secondary_foreground,
        ),
        (
            ButtonVariant::Outline,
            colors.secondary,
            colors.secondary_foreground,
        ),
        (ButtonVariant::Ghost, transparent, colors.foreground),
        (ButtonVariant::Danger, danger, p.destructive_text.hsla()),
    ];
    s.button = rest.into_iter().fold(s.button, |sheet, (variant, bg, fg)| {
        sheet.variant(variant, |s| {
            s.part_state(ButtonPart::Surface, State::Disabled, |s| {
                s.bg(bg).text_color(fg).opacity(0.5)
            })
        })
    });
    // Switch: the track the foreground at 15% off (dcdcdd / 434346), the accent on; the knob the control material
    // (white, d2d2d2 off in dark); disabled at half opacity (measured).
    s.switch = s
        .switch
        .part(TogglePart::Indicator, |s| {
            s.rounded_full().bg(colors.border)
        })
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.bg(colors.primary)
        })
        .part_state(TogglePart::Indicator, State::Disabled, |s| s.opacity(0.5))
        .part(TogglePart::Thumb, |s| {
            s.rounded_full().shadow(knob_shadow())
        });
    // Check boxes: radius 6, unchecked a 2 ring of the foreground at 15% (measured dcdcdd / 434346); checked or mixed
    // the accent with a white mark and no ring. Radios: the same ring, round; selected an accent disc with an 8 white
    // dot (measured). Disabled: half opacity.
    s.checkbox = s
        .checkbox
        .part(TogglePart::Indicator, |s| {
            s.rounded(px(6.)).border_2().border_color(colors.border)
        })
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.bg(colors.primary).border_color(colors.primary)
        })
        .part_state(TogglePart::Indicator, State::Mixed, |s| {
            s.bg(colors.primary).border_color(colors.primary)
        })
        .part_state(TogglePart::Indicator, State::Disabled, |s| s.opacity(0.5))
        .part(TogglePart::Mark, |s| s.text_color(white));
    s.radio = s
        .radio
        .part(TogglePart::Indicator, |s| {
            s.rounded_full().border_2().border_color(colors.border)
        })
        .part_state(TogglePart::Indicator, State::Checked, |s| {
            s.bg(colors.primary).border_color(colors.primary)
        })
        .part_state(TogglePart::Indicator, State::Disabled, |s| s.opacity(0.5))
        .part(TogglePart::Mark, |s| s.size(px(8.)).bg(white));
    // Scale: a 4 trough the foreground at 15%, the accent up to the value, a plain knob; progress: an 8 trough the
    // same grey (measured).
    s.slider = s
        .slider
        .part(SliderPart::Track, |s| s.rounded_full().bg(colors.border))
        .part(SliderPart::Range, |s| s.rounded_full().bg(colors.primary))
        .part(SliderPart::Thumb, |s| {
            s.rounded_full().border_0().shadow(knob_shadow())
        });
    s.progress = s
        .progress
        .part(ProgressPart::Track, |s| s.rounded_full().bg(colors.border))
        .part(ProgressPart::Indicator, |s| {
            s.rounded_full().bg(colors.primary)
        });
    // An entry is filled like a button, 34 high, radius 9 (measured); focus draws the 2 accent ring; `.error` fills
    // it with a red tint (measured f5e1e1 / 3e2e30).
    s.text_field = s
        .text_field
        .part(TextFieldPart::Field, |s| {
            s.h(px(34.)).rounded(px(BUTTON_RADIUS)).bg(colors.secondary)
        })
        .part_state(TextFieldPart::Field, State::Focused, |s| {
            s.border_2().border_color(colors.ring)
        })
        .part_state(TextFieldPart::Field, State::Invalid, |s| {
            s.bg(p.error_field.hsla())
        });
    // Menus: radius 15, 6 inside, rows 32 high and radius 9 (measured; `$menu_radius`).
    s.menu = s
        .menu
        .part(MenuPart::Surface, |s| {
            s.rounded(px(POPOVER_RADIUS)).p(px(6.))
        })
        .part(MenuPart::Item, |s| {
            s.min_h(px(32.)).rounded(px(BUTTON_RADIUS))
        });
    s.popover = s
        .popover
        .part(PopoverPart::Surface, |s| s.rounded(px(POPOVER_RADIUS)));
    // A drop-down's list is a menu.
    for sheet in [&mut s.select, &mut s.combobox] {
        *sheet = sheet
            .clone()
            .part(SelectPart::Surface, |s| {
                s.rounded(px(POPOVER_RADIUS)).p(px(6.))
            })
            .part(SelectPart::Option, |s| {
                s.min_h(px(32.)).rounded(px(BUTTON_RADIUS))
            });
    }
    // An alert's corners are 18; a bottom sheet's top corners 15 (`$dialog_radius`, measured).
    s.dialog = s
        .dialog
        .variant(Presentation::Center, |s| {
            s.part(DialogPart::Surface, |s| s.rounded(px(ALERT_RADIUS)))
        })
        .variant(Presentation::Sheet(Placement::Bottom), |s| {
            s.part(DialogPart::Surface, |s| {
                s.rounded_t(px(WINDOW_RADIUS)).bg(p.sheet_bg.hsla())
            })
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
    // Tooltips: radius 9, 6 by 10 inside (_tooltip.scss).
    s.tooltip = s.tooltip.part(TooltipPart::Surface, |s| {
        s.rounded(px(BUTTON_RADIUS))
            .px(px(10.))
            .py(px(6.))
            .text_color(white)
    });
    // A capsule 46 high, its title bold and white (measured).
    s.toast = s
        .toast
        .part(ToastPart::Surface, |s| {
            s.rounded_full().min_h(px(46.)).text_color(white)
        })
        .part(ToastPart::Title, |s| s.font_weight(FontWeight::BOLD));
    // A tab is 34 high, its selection the foreground at 10% with the view switcher's radius 9 (measured).
    s.tabs = s.tabs.part(TabsPart::Tab, |s| s.rounded(px(BUTTON_RADIUS)));
    // AdwToggleGroup: the button fill, radius 9; the active toggle ffffff / white 20% (measured 616163 over the
    // dark track), radius 6, 3 inside.
    s.segmented = s
        .segmented
        .part(SegmentedPart::Track, |s| {
            s.rounded(px(BUTTON_RADIUS))
                .bg(colors.secondary)
                .font_weight(FontWeight::BOLD)
        })
        .part(SegmentedPart::Thumb, |s| {
            s.rounded(px(BUTTON_RADIUS - 3.))
                .bg(p.active_toggle_bg.hsla())
        });
    s.scrollbar = s.scrollbar.part(ScrollbarPart::Thumb, |s| s.rounded_full());
    // The header bar's bottom line when content scrolls under it: `--headerbar-shade-color`.
    s.app_bar = s.app_bar.part(parallax::widgets::AppBarPart::Bar, |s| {
        s.border_b_1().border_color(p.headerbar_shade.hsla())
    });
    // The parity widgets (level bar, banner, expander row, spin button, split button, carousel) from the tokens at
    // the button radius 9, then what was measured: an expander row is a boxed-list row (54 high, radius 12, the card
    // colour); a level bar keeps the widget's shape (an 8 trough rounded at its ends, square discrete blocks 2 apart),
    // its empty blocks the foreground at 15%.
    let mut s = crate::derived::rows(s, colors, px(BUTTON_RADIUS));
    s.expander = s
        .expander
        .part(ExpanderPart::Header, |s| s.min_h(px(54.)).rounded(px(12.)))
        .part(ExpanderPart::Content, |s| s.bg(p.card_bg.hsla()));
    // AdwBanner: a grey strip (not the accent), its title bold and centred, the button 6 in from the edge.
    s.banner = s
        .banner
        .part(BannerPart::Strip, |s| {
            s.bg(p.banner_bg.hsla())
                .text_color(colors.foreground)
                .p(px(6.))
        })
        .part(BannerPart::Title, |s| s.font_weight(FontWeight::BOLD));
    // GtkSpinButton: one field with the button fill and radius 9, its steppers flat and square inside it (measured).
    s.spin_button = s
        .spin_button
        .part(SpinButtonPart::Root, |s| {
            s.rounded(px(BUTTON_RADIUS))
                .bg(colors.secondary)
                .overflow_hidden()
        })
        .part(SpinButtonPart::Stepper, |s| {
            s.rounded(px(0.)).bg(transparent_black())
        });
    s.level_bar = s
        .level_bar
        .part(LevelBarPart::Empty, |s| s.bg(colors.border));
    s
}

/// A switch's and a scale's knob: `0 2px 4px rgba(0 0 6 / 20%)` (_switch.scss, _scale.scss).
fn knob_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(0x00000633).into(),
        offset: point(px(0.), px(2.)),
        blur_radius: px(4.),
        spread_radius: px(0.),
        inset: false,
    }]
}
