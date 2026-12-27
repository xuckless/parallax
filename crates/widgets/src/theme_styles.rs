// Shape after Flutter's `ThemeData` component themes (one theme per widget, per button kind:
// `ElevatedButtonThemeData`, `OutlinedButtonThemeData`, …) and MUI's `theme.components.<Widget>.styleOverrides`
// (root and per-variant rows). No code is ported: the rows are parallax-widgets' own `StyleSheet`.

//! The theme sheet: one [`StyleSheet`] per widget in `theme.styles`, by variant where a widget has variants, layered
//! after the widget's theme look and before the app's instance styles (docs/widgets-styling.md).

use crate::{
    AppBarPart, AvatarPart, BadgePart, ButtonPart, ButtonVariant, CalendarPart, CardPart,
    ColorPickerPart, DatePickerPart, DialogPart, FieldPart, ListPart, ListStyle, MenuPart,
    PopoverPart, Presentation, ProgressPart, ScrollViewPart, ScrollbarPart, SegmentedPart,
    SelectPart, SkeletonPart, SliderPart, SpinnerPart, StyleSheet, TabBarPart, TabsPart, ToastPart,
    TogglePart, TooltipPart, text_field::TextFieldPart,
};

/// A widget's theme sheet for every variant, then one per variant, like Flutter's per-button themes. The variant's
/// rows win where both style a field.
#[derive(Clone, Debug)]
pub struct VariantSheet<V, P> {
    all: StyleSheet<P>,
    // (variant, its rows); a few variants, so a list beats a map.
    variants: Vec<(V, StyleSheet<P>)>,
}

impl<V, P> Default for VariantSheet<V, P> {
    fn default() -> Self {
        Self {
            all: StyleSheet::default(),
            variants: Vec::new(),
        }
    }
}

impl<V: Copy + Eq, P: Copy + Eq> VariantSheet<V, P> {
    /// Adds rows for every variant.
    pub fn all(mut self, build: impl FnOnce(StyleSheet<P>) -> StyleSheet<P>) -> Self {
        self.all = build(self.all);
        self
    }

    /// Adds rows for `variant` alone.
    pub fn variant(
        mut self,
        variant: V,
        build: impl FnOnce(StyleSheet<P>) -> StyleSheet<P>,
    ) -> Self {
        self.variants.push((variant, build(StyleSheet::default())));
        self
    }

    /// The sheet a widget of `variant` reads: the rows for every variant, then the variant's own.
    pub fn of(&self, variant: V) -> StyleSheet<P> {
        self.variants
            .iter()
            .filter(|(v, _)| *v == variant)
            .fold(self.all.clone(), |sheet, (_, own)| sheet.then(own))
    }
}

/// The theme sheet: one field per widget, empty in the neutral preset. A preset or an app fills rows, which every
/// widget of that kind reads over its theme look; a widget's own `.part(…)` rows still win.
///
/// ```ignore
/// theme.styles.button = theme.styles.button.variant(ButtonVariant::Primary, |s| {
///     s.part(ButtonPart::Surface, |s| s.rounded_full())
/// });
/// ```
///
/// To add a widget: a field named after it (its part enum, a [`VariantSheet`] where it has variants), and its render
/// layers `theme.styles.<widget>` under its own parts (docs/widgets-styling.md).
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct ThemeStyles {
    /// [`AppBar`](crate::AppBar).
    pub app_bar: StyleSheet<AppBarPart>,
    /// [`Avatar`](crate::Avatar).
    pub avatar: StyleSheet<AvatarPart>,
    /// [`Badge`](crate::Badge).
    pub badge: StyleSheet<BadgePart>,
    /// [`Banner`](crate::Banner).
    pub banner: StyleSheet<crate::BannerPart>,
    /// [`BottomAppBar`](crate::BottomAppBar).
    pub bottom_app_bar: StyleSheet<crate::BottomAppBarPart>,
    /// [`Button`](crate::Button), by [`ButtonVariant`].
    pub button: VariantSheet<ButtonVariant, ButtonPart>,
    /// [`ButtonGroup`](crate::ButtonGroup).
    pub button_group: StyleSheet<crate::ButtonGroupPart>,
    /// [`Calendar`](crate::Calendar).
    pub calendar: StyleSheet<CalendarPart>,
    /// [`Card`](crate::Card).
    pub card: StyleSheet<CardPart>,
    /// [`Carousel`](crate::Carousel) and [`CarouselDots`](crate::CarouselDots).
    pub carousel: StyleSheet<crate::CarouselPart>,
    /// [`Checkbox`](crate::Checkbox).
    pub checkbox: StyleSheet<TogglePart>,
    /// [`ColorPicker`](crate::ColorPicker).
    pub color_picker: StyleSheet<ColorPickerPart>,
    /// [`Combobox`](crate::Combobox).
    pub combobox: StyleSheet<SelectPart>,
    /// [`DateField`](crate::DateField).
    pub date_field: StyleSheet<FieldPart>,
    /// [`DatePicker`](crate::DatePicker).
    pub date_picker: StyleSheet<DatePickerPart>,
    /// [`Dialog`](crate::Dialog), by [`Presentation`] (a centred dialog, each sheet edge).
    pub dialog: VariantSheet<Presentation, DialogPart>,
    /// [`Expander`](crate::Expander).
    pub expander: StyleSheet<crate::ExpanderPart>,
    /// [`FloatingToolbar`](crate::FloatingToolbar).
    pub floating_toolbar: StyleSheet<crate::FloatingToolbarPart>,
    /// [`LevelBar`](crate::LevelBar).
    pub level_bar: StyleSheet<crate::LevelBarPart>,
    /// [`List`](crate::List), its sections and rows, by [`ListStyle`].
    pub list: VariantSheet<ListStyle, ListPart>,
    /// [`LoadableView`](crate::LoadableView).
    pub loadable: StyleSheet<crate::LoadablePart>,
    /// Menus: [`DropdownMenu`](crate::DropdownMenu) and [`ContextMenu`](crate::ContextMenu).
    pub menu: StyleSheet<MenuPart>,
    /// [`NavigationDrawer`](crate::NavigationDrawer).
    pub navigation_drawer: StyleSheet<crate::NavigationDrawerPart>,
    /// [`Popover`](crate::Popover).
    pub popover: StyleSheet<PopoverPart>,
    /// [`ProgressBar`](crate::ProgressBar).
    pub progress: StyleSheet<ProgressPart>,
    /// [`Radio`](crate::Radio).
    pub radio: StyleSheet<TogglePart>,
    /// [`ScrollView`](crate::ScrollView).
    pub scroll_view: StyleSheet<ScrollViewPart>,
    /// [`Scrollbar`](crate::Scrollbar).
    pub scrollbar: StyleSheet<ScrollbarPart>,
    /// [`SearchBar`](crate::SearchBar).
    pub search_bar: StyleSheet<crate::SearchBarPart>,
    /// [`SegmentedControl`](crate::SegmentedControl).
    pub segmented: StyleSheet<SegmentedPart>,
    /// [`Select`](crate::Select).
    pub select: StyleSheet<SelectPart>,
    /// [`Skeleton`](crate::Skeleton).
    pub skeleton: StyleSheet<SkeletonPart>,
    /// [`Slider`](crate::Slider).
    pub slider: StyleSheet<SliderPart>,
    /// [`SpinButton`](crate::SpinButton).
    pub spin_button: StyleSheet<crate::SpinButtonPart>,
    /// [`Spinner`](crate::Spinner).
    pub spinner: StyleSheet<SpinnerPart>,
    /// [`SplitButton`](crate::SplitButton).
    pub split_button: StyleSheet<crate::SplitButtonPart>,
    /// [`Switch`](crate::Switch).
    pub switch: StyleSheet<TogglePart>,
    /// [`TabBar`](crate::TabBar).
    pub tab_bar: StyleSheet<TabBarPart>,
    /// [`Tabs`](crate::Tabs).
    pub tabs: StyleSheet<TabsPart>,
    /// [`TextField`](crate::text_field::TextField).
    pub text_field: StyleSheet<TextFieldPart>,
    /// [`TimeDial`](crate::TimeDial).
    pub time_dial: StyleSheet<crate::TimeDialPart>,
    /// [`TimeField`](crate::TimeField).
    pub time_field: StyleSheet<FieldPart>,
    /// [`Toast`](crate::Toast).
    pub toast: StyleSheet<ToastPart>,
    /// [`Tooltip`](crate::Tooltip).
    pub tooltip: StyleSheet<TooltipPart>,
    /// [`VirtualList`](crate::VirtualList).
    pub virtual_list: StyleSheet<ScrollViewPart>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Styled as _;

    use crate::State;

    /// (name, sheet a variant reads, expected opacity): the variant's rows over every variant's, other variants'
    /// never.
    #[test]
    fn a_variant_reads_every_variants_rows_then_its_own() {
        let sheet = VariantSheet::default()
            .variant(ButtonVariant::Primary, |s| {
                s.part(ButtonPart::Surface, |s| s.opacity(0.5))
            })
            .all(|s| {
                s.part(ButtonPart::Surface, |s| s.opacity(0.9)).part_state(
                    ButtonPart::Surface,
                    State::Hovered,
                    |s| s.opacity(0.8),
                )
            });
        let rows: [(&str, ButtonVariant, &[State], f32); 4] = [
            ("the variant's row wins", ButtonVariant::Primary, &[], 0.5),
            (
                "another variant reads only the shared rows",
                ButtonVariant::Ghost,
                &[],
                0.9,
            ),
            (
                "a shared state row still layers over the variant's base",
                ButtonVariant::Primary,
                &[State::Hovered],
                0.8,
            ),
            (
                "shared state row",
                ButtonVariant::Ghost,
                &[State::Hovered],
                0.8,
            ),
        ];
        for (name, variant, states, opacity) in rows {
            let style = sheet.of(variant).resolve(ButtonPart::Surface, states);
            assert_eq!(style.opacity, Some(opacity), "{name}");
        }
    }
}
