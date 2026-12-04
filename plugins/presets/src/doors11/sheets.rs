// Values ported from microsoft/microsoft-ui-xaml controls/dev/CommonStyles/*_themeresources.xaml @ d953343
// (Copyright (c) Microsoft Corporation, MIT, see third_party/winui/LICENSE): each `<Control>Background`,
// `...PointerOver`, `...Pressed`, `...Disabled` brush becomes the fill of one state row.
//
// Dropped: the visual-state storyboards, the focus visuals (the ring tokens draw them), the elevation gradients
// (`elevation_border`).

//! The theme sheet of the look: one row per (part, state) a widget paints, as a table.

use parallax::gpui::prelude::FluentBuilder as _;
use parallax::gpui::{Hsla, Pixels, Styled as _, px, transparent_black};
use parallax::widgets::{
    Appearance, ButtonPart, ButtonVariant, CalendarPart, CardPart, DialogPart, FieldPart, ListPart,
    MenuPart, PopoverPart, ProgressPart, ScrollbarPart, SelectPart, SliderPart, State, StateStyle,
    StyleSheet, TabsPart, ThemeStyles, TogglePart, TooltipPart, VariantSheet,
    text_field::TextFieldPart,
};

use super::{Accent, argb, palette::Palette};

/// One state's paint: any of fill, text colour, border colour (1 px) and corner radius.
#[derive(Clone, Copy, Default)]
struct Row {
    fill: Option<Hsla>,
    text: Option<Hsla>,
    border: Option<Hsla>,
    radius: Option<Pixels>,
}

impl Row {
    fn fill(color: Hsla) -> Self {
        Self {
            fill: Some(color),
            ..Self::default()
        }
    }

    fn text(color: Hsla) -> Self {
        Self {
            text: Some(color),
            ..Self::default()
        }
    }

    fn with_text(self, color: Hsla) -> Self {
        Self {
            text: Some(color),
            ..self
        }
    }

    fn with_border(self, color: Hsla) -> Self {
        Self {
            border: Some(color),
            ..self
        }
    }

    fn with_radius(self, radius: f32) -> Self {
        Self {
            radius: Some(px(radius)),
            ..self
        }
    }

    fn apply(&self, s: StateStyle) -> StateStyle {
        s.when_some(self.fill, |s, c| s.bg(c))
            .when_some(self.text, |s, c| s.text_color(c))
            .when_some(self.border, |s, c| s.border_1().border_color(c))
            .when_some(self.radius, |s, r| s.rounded(r))
    }
}

/// A part's rows: (part, state or the base row, paint). The sheet keeps the order; a state's row paints over the base
/// row. To style another part or state: a row.
type Rows<P> = Vec<(P, Option<State>, Row)>;

fn sheet<P: Copy + Eq>(rows: Rows<P>) -> StyleSheet<P> {
    rows.into_iter().fold(
        StyleSheet::default(),
        |sheet, (part, state, row)| match state {
            Some(state) => sheet.part_state(part, state, |s| row.apply(s)),
            None => sheet.part(part, |s| row.apply(s)),
        },
    )
}

/// The states of a control that has a pointer-over, pressed and disabled brush: `(state, fill, text)` of
/// `<Control>Background<State>` and `<Control>Foreground<State>`.
fn control_states<P: Copy + Eq>(part: P, states: [(State, Hsla, Hsla); 3]) -> Rows<P> {
    states
        .into_iter()
        .map(|(state, fill, text)| (part, Some(state), Row::fill(fill).with_text(text)))
        .collect()
}

/// The theme sheet: every widget the look styles.
pub(super) fn sheets(
    appearance: Appearance,
    p: &Palette,
    accent: &Accent,
    on_danger: Hsla,
) -> ThemeStyles {
    let c = |value: u32| argb(value);
    let alpha = |color: Hsla, a: f32| Hsla { a, ..color };
    let none = transparent_black();
    let fill = accent.fill(appearance);
    let (text, text2, text3, text_off) = (
        c(p.text_fill_primary),
        c(p.text_fill_secondary),
        c(p.text_fill_tertiary),
        c(p.text_fill_disabled),
    );
    let (on_accent, on_accent2, on_accent_off) = (
        c(p.text_on_accent_fill_primary),
        c(p.text_on_accent_fill_secondary),
        c(p.text_on_accent_fill_disabled),
    );
    let accent_off = c(p.accent_fill_disabled);
    let (subtle, subtle_pressed) = (c(p.subtle_fill_secondary), c(p.subtle_fill_tertiary));
    let stroke = c(p.control_stroke_default);
    let strong_stroke = c(p.control_strong_stroke_default);
    let flyout_stroke = c(p.surface_stroke_flyout);
    let critical = c(p.system_fill_critical);
    let mut styles = ThemeStyles::default();

    // Button, Button_themeresources.xaml: `ButtonBackground*` (`ControlFillColor*`), `AccentButtonBackground*`
    // (`AccentFillColor*`, opacity 1 / 0.9 / 0.8). `ControlCornerRadius` 4 on every variant.
    let button = |base: Row, states: [(State, Hsla, Hsla); 3]| {
        move |s: StyleSheet<ButtonPart>| {
            let mut rows: Rows<ButtonPart> =
                vec![(ButtonPart::Surface, None, base.with_radius(4.))];
            rows.extend(control_states(ButtonPart::Surface, states));
            s.then(&sheet(rows))
        }
    };
    let states = |hover: Hsla, press: Hsla, off: Hsla, t: [Hsla; 3]| {
        [
            (State::Hovered, hover, t[0]),
            (State::Pressed, press, t[1]),
            (State::Disabled, off, t[2]),
        ]
    };
    styles.button = VariantSheet::default()
        .variant(
            ButtonVariant::Primary,
            button(
                Row::fill(fill)
                    .with_text(on_accent)
                    .with_border(c(p.control_stroke_on_accent_secondary)),
                states(
                    alpha(fill, 0.9),
                    alpha(fill, 0.8),
                    accent_off,
                    [on_accent, on_accent2, on_accent_off],
                ),
            ),
        )
        .variant(
            ButtonVariant::Secondary,
            button(
                Row::fill(c(p.control_fill_default))
                    .with_text(text)
                    .with_border(stroke),
                states(
                    c(p.control_fill_secondary),
                    c(p.control_fill_tertiary),
                    c(p.control_fill_disabled),
                    [text, text2, text_off],
                ),
            ),
        )
        .variant(
            ButtonVariant::Outline,
            button(
                Row::fill(none).with_text(text).with_border(strong_stroke),
                states(subtle, subtle_pressed, none, [text, text2, text_off]),
            ),
        )
        .variant(
            ButtonVariant::Ghost,
            button(
                Row::fill(none).with_text(text),
                states(subtle, subtle_pressed, none, [text, text2, text_off]),
            ),
        )
        .variant(
            ButtonVariant::Danger,
            button(
                Row::fill(critical).with_text(on_danger),
                states(
                    alpha(critical, 0.9),
                    alpha(critical, 0.8),
                    accent_off,
                    [on_accent, on_accent2, on_accent_off],
                ),
            ),
        );

    // CheckBox_themeresources.xaml: unchecked `CheckBoxCheckBackgroundFillUnchecked` (`ControlAltFillColorSecondary`,
    // `Tertiary`, `Quarternary`) with `ControlStrongStrokeColorDefault`; checked the accent fill and no stroke.
    // A checked state paints over a hovered one, so a checked box does not change on hover. measure: the glyph colour.
    let toggle = |radius: Option<f32>| {
        let indicator = |row: Row| match radius {
            Some(r) => row.with_radius(r),
            None => row,
        };
        sheet(vec![
            (
                TogglePart::Indicator,
                None,
                indicator(Row::fill(c(p.control_alt_fill_secondary)).with_border(strong_stroke)),
            ),
            (
                TogglePart::Indicator,
                Some(State::Hovered),
                Row::fill(c(p.control_alt_fill_tertiary)),
            ),
            (
                TogglePart::Indicator,
                Some(State::Pressed),
                Row::fill(c(p.control_alt_fill_quaternary)),
            ),
            (
                TogglePart::Indicator,
                Some(State::Checked),
                Row::fill(fill).with_border(fill),
            ),
            (
                TogglePart::Indicator,
                Some(State::Disabled),
                Row::fill(none).with_border(c(p.control_strong_stroke_disabled)),
            ),
            (TogglePart::Mark, Some(State::Checked), Row::text(on_accent)),
            (
                TogglePart::Mark,
                Some(State::Disabled),
                Row::text(on_accent_off),
            ),
            (
                TogglePart::Label,
                Some(State::Disabled),
                Row::text(text_off),
            ),
        ])
    };
    styles.checkbox = toggle(Some(4.));
    styles.radio = toggle(None);

    // ToggleSwitch_themeresources.xaml: the off track is `ControlAltFillColor*` with the strong stroke; the on track
    // is the accent; the knob is `TextFillColorSecondary` off and `TextOnAccentFillColorPrimary` on.
    styles.switch = toggle(Some(10.)).then(&sheet(vec![
        (TogglePart::Thumb, None, Row::fill(text2)),
        (
            TogglePart::Thumb,
            Some(State::Checked),
            Row::fill(on_accent),
        ),
        (
            TogglePart::Thumb,
            Some(State::Disabled),
            Row::fill(text_off),
        ),
    ]));

    // Slider_themeresources.xaml: `SliderTrackFill` (`ControlStrongFillColorDefault`), `SliderTrackValueFill` (accent),
    // `SliderOuterThumbBackground` (`ControlSolidFillColorDefault`), `SliderThumbBackground*` (the inner dot's accent; its template scales the dot 1.167 on hover and 0.86 pressed, which a
    // sheet row can't).
    styles.slider = sheet(vec![
        (
            SliderPart::Track,
            None,
            Row::fill(c(p.control_strong_fill_default)).with_radius(2.),
        ),
        (SliderPart::Range, None, Row::fill(fill).with_radius(2.)),
        (
            SliderPart::Thumb,
            None,
            Row::fill(c(p.control_solid_fill_default))
                .with_border(stroke)
                .with_radius(10.),
        ),
        (SliderPart::InnerThumb, None, Row::fill(fill)),
        (
            SliderPart::InnerThumb,
            Some(State::Hovered),
            Row::fill(alpha(fill, 0.9)),
        ),
        (
            SliderPart::InnerThumb,
            Some(State::Pressed),
            Row::fill(alpha(fill, 0.8)),
        ),
        (
            SliderPart::Track,
            Some(State::Disabled),
            Row::fill(c(p.control_strong_fill_disabled)),
        ),
        (
            SliderPart::Range,
            Some(State::Disabled),
            Row::fill(accent_off),
        ),
        (
            SliderPart::InnerThumb,
            Some(State::Disabled),
            Row::fill(accent_off),
        ),
    ]);

    // TextBox_themeresources.xaml: `TextControlBackground` (`ControlFillColorDefault`), `...PointerOver` (Secondary),
    // `...Focused` (`ControlFillColorInputActive`), `TextControlBorderBrush` (the elevation brush: `text_field_sides`),
    // `PlaceholderForeground` (`TextFillColorSecondary`). `ControlCornerRadius` 4.
    styles.text_field = sheet(vec![
        (
            TextFieldPart::Field,
            None,
            Row::fill(c(p.control_fill_default))
                .with_border(stroke)
                .with_radius(4.),
        ),
        (
            TextFieldPart::Field,
            Some(State::Hovered),
            Row::fill(c(p.control_fill_secondary)),
        ),
        (
            TextFieldPart::Field,
            Some(State::Focused),
            Row::fill(c(p.control_fill_input_active)),
        ),
        (
            TextFieldPart::Field,
            Some(State::Disabled),
            Row::fill(c(p.control_fill_disabled)).with_border(stroke),
        ),
        (TextFieldPart::Input, None, Row::text(text)),
        (
            TextFieldPart::Input,
            Some(State::Disabled),
            Row::text(text_off),
        ),
        (TextFieldPart::Placeholder, None, Row::text(text2)),
        (TextFieldPart::HelperText, None, Row::text(text2)),
        (TextFieldPart::ErrorText, None, Row::text(critical)),
        (
            TextFieldPart::Selection,
            None,
            Row::fill(alpha(accent.base, 0.4)),
        ),
    ]);
    let field_rows = |part: FieldPart| {
        sheet(vec![
            (
                part,
                None,
                Row::fill(c(p.control_fill_default))
                    .with_border(stroke)
                    .with_radius(4.),
            ),
            (
                part,
                Some(State::Hovered),
                Row::fill(c(p.control_fill_secondary)),
            ),
            (
                part,
                Some(State::Focused),
                Row::fill(c(p.control_fill_input_active)),
            ),
            (
                part,
                Some(State::Disabled),
                Row::fill(c(p.control_fill_disabled)),
            ),
        ])
    };
    styles.date_field = field_rows(FieldPart::Field);
    styles.time_field = field_rows(FieldPart::Field);

    // ComboBox_themeresources.xaml: the trigger is a control (`ComboBoxBackground*` = `ControlFillColor*`); the popup is
    // `OverlayCornerRadius` 8 with `SurfaceStrokeColorFlyout` and the acrylic material; items are `ComboBoxItemCornerRadius`
    // 3 over `SubtleFillColorSecondary` (hover) and `Tertiary` (pressed); the selected row's pill is `parts.pill`.
    let select = |trigger: SelectPart, surface: SelectPart, option: SelectPart| {
        sheet(vec![
            (
                trigger,
                None,
                Row::fill(c(p.control_fill_default))
                    .with_text(text)
                    .with_border(stroke)
                    .with_radius(4.),
            ),
            (
                trigger,
                Some(State::Hovered),
                Row::fill(c(p.control_fill_secondary)),
            ),
            (
                trigger,
                Some(State::Pressed),
                Row::fill(c(p.control_fill_tertiary)).with_text(text2),
            ),
            (
                trigger,
                Some(State::Disabled),
                Row::fill(c(p.control_fill_disabled)).with_text(text_off),
            ),
            (
                surface,
                None,
                Row::default().with_border(flyout_stroke).with_radius(8.),
            ),
            (option, None, Row::text(text).with_radius(3.)),
            (option, Some(State::Hovered), Row::fill(subtle)),
            (option, Some(State::Selected), Row::fill(subtle)),
            (option, Some(State::Pressed), Row::fill(subtle_pressed)),
            (option, Some(State::Disabled), Row::text(text_off)),
        ])
    };
    styles.select = select(SelectPart::Trigger, SelectPart::Surface, SelectPart::Option);
    styles.combobox = select(SelectPart::Trigger, SelectPart::Surface, SelectPart::Option);

    // MenuFlyout_themeresources.xaml: `OverlayCornerRadius` 8, `MenuFlyoutPresenterBorderBrush`
    // (`SurfaceStrokeColorFlyout`), items over `SubtleFillColor*`, `MenuFlyoutSeparatorBackground` (`DividerStrokeColorDefault`).
    styles.menu = sheet(vec![
        (
            MenuPart::Surface,
            None,
            Row::default().with_border(flyout_stroke).with_radius(8.),
        ),
        (MenuPart::Item, None, Row::text(text).with_radius(4.)),
        (MenuPart::Item, Some(State::Hovered), Row::fill(subtle)),
        (
            MenuPart::Item,
            Some(State::Pressed),
            Row::fill(subtle_pressed).with_text(text2),
        ),
        (MenuPart::Item, Some(State::Disabled), Row::text(text_off)),
        (MenuPart::ItemShortcut, None, Row::text(text2)),
        (
            MenuPart::Separator,
            None,
            Row::fill(c(p.divider_stroke_default)),
        ),
        (MenuPart::GroupLabel, None, Row::text(text2)),
    ]);

    // ListViewItem_themeresources.xaml: `ListViewItemCornerRadius` 4, `ListViewItemBackgroundPointerOver` and
    // `...Selected` (`SubtleFillColorSecondary`), `...Pressed` (`Tertiary`), disabled opacity 0.3 (`ListViewItemDisabledThemeOpacity`).
    styles.list = VariantSheet::default().all(|_| {
        sheet(vec![
            (ListPart::Row, None, Row::text(text).with_radius(4.)),
            (ListPart::Row, Some(State::Hovered), Row::fill(subtle)),
            (ListPart::Row, Some(State::Selected), Row::fill(subtle)),
            (
                ListPart::Row,
                Some(State::Pressed),
                Row::fill(subtle_pressed),
            ),
            (ListPart::Subtitle, None, Row::text(text2)),
            (ListPart::Header, None, Row::text(text2)),
            (
                ListPart::Separator,
                None,
                Row::fill(c(p.divider_stroke_default)),
            ),
        ])
    });

    // ToolTip_themeresources.xaml: `ToolTipBackground` (acrylic), `ToolTipBorderBrush` (`SurfaceStrokeColorFlyout`),
    // `ControlCornerRadius` 4, 12 px text.
    styles.tooltip = sheet(vec![(
        TooltipPart::Surface,
        None,
        Row::text(text).with_border(flyout_stroke).with_radius(4.),
    )]);
    styles.popover = sheet(vec![(
        PopoverPart::Surface,
        None,
        Row::text(text).with_border(flyout_stroke).with_radius(8.),
    )]);

    // ContentDialog_themeresources.xaml: `OverlayCornerRadius` 8, background `SolidBackgroundFillColorBase`, the command
    // row `SolidBackgroundFillColorSecondary` over a `ContentDialogSeparatorThickness` line.
    styles.dialog = VariantSheet::default().all(|_| {
        sheet(vec![
            (
                DialogPart::Surface,
                None,
                Row::fill(c(p.solid_background_fill_base))
                    .with_text(text)
                    .with_border(flyout_stroke)
                    .with_radius(8.),
            ),
            (
                DialogPart::Footer,
                None,
                Row::fill(c(p.solid_background_fill_secondary)),
            ),
            (DialogPart::Description, None, Row::text(text)),
        ])
    });

    // ScrollBar_themeresources.xaml: `ScrollBarThumbFill` (`ControlStrongFillColorDefault`), `ScrollBarCornerRadius` 3,
    // disabled `ControlStrongFillColorDisabled`.
    styles.scrollbar = sheet(vec![
        (
            ScrollbarPart::Thumb,
            None,
            Row::fill(c(p.control_strong_fill_default)).with_radius(3.),
        ),
        (
            ScrollbarPart::Thumb,
            Some(State::Disabled),
            Row::fill(c(p.control_strong_fill_disabled)),
        ),
        (ScrollbarPart::ArrowStart, None, Row::text(text2)),
        (ScrollbarPart::ArrowEnd, None, Row::text(text2)),
    ]);

    // ProgressBar: the track is `ControlStrongStrokeColorDefault`, the indicator the accent fill.
    styles.progress = sheet(vec![
        (ProgressPart::Track, None, Row::fill(strong_stroke)),
        (ProgressPart::Indicator, None, Row::fill(fill)),
        (
            ProgressPart::Indicator,
            Some(State::Disabled),
            Row::fill(accent_off),
        ),
    ]);

    // Card: `CardBackgroundFillColorDefault` with `CardStrokeColorDefault`, `OverlayCornerRadius` 8.
    styles.card = sheet(vec![(
        CardPart::Root,
        None,
        Row::fill(c(p.card_background_fill_default))
            .with_border(stroke)
            .with_radius(8.),
    )]);

    // Tabs (TabView): the selected tab is the content layer, hovered tabs `SubtleFillColorSecondary`; the 3 px indicator is the accent.
    styles.tabs = sheet(vec![
        (TabsPart::Tab, None, Row::text(text2).with_radius(4.)),
        (TabsPart::Tab, Some(State::Hovered), Row::fill(subtle)),
        (
            TabsPart::Tab,
            Some(State::Selected),
            Row::fill(c(p.solid_background_fill_tertiary)).with_text(text),
        ),
        (TabsPart::Indicator, None, Row::fill(fill)),
    ]);

    // CalendarView: days are circles; today is the accent fill, hover `SubtleFillColorSecondary`.
    styles.calendar = sheet(vec![
        (CalendarPart::Day, None, Row::text(text).with_radius(20.)),
        (CalendarPart::Day, Some(State::Hovered), Row::fill(subtle)),
        (
            CalendarPart::Day,
            Some(State::Selected),
            Row::fill(fill).with_text(on_accent),
        ),
        (
            CalendarPart::Today,
            None,
            Row::fill(fill).with_text(on_accent),
        ),
        (CalendarPart::OutsideDay, None, Row::text(text3)),
        (CalendarPart::Weekday, None, Row::text(text2)),
    ]);

    styles
}
