//! The system text size in the generic widgets (docs/widgets-sizing.md): their letters, and the boxes that must hold
//! them, grow with `App::text_scale_factor`, as the themed widgets' do. Metrics keep the sizes at 1; a widget scales
//! them once, where it reads them for its frame. At a factor of 1 that is one comparison.

use gpui::App;

use crate::slider::elastic::even;

/// The least room above and below a line of text in its box, together, px: 2u on each side.
const ROOM: f32 = 8.;

/// A text line's height at `font`: even(font·√2), as every generic row's.
fn line(font: f32) -> f32 {
    even(font * std::f32::consts::SQRT_2)
}

/// Metrics whose text follows the system's text size.
pub(crate) trait AtTextScale: Sized {
    /// These with every letter `k` times as large.
    fn scaled(self, k: f32) -> Self;

    /// These at a text size of `k`; at 1 exactly as they are.
    fn at(self, k: f32) -> Self {
        match k {
            1. => self,
            k => self.scaled(k),
        }
    }

    /// These at the system's text size.
    fn at_text_scale(self, cx: &App) -> Self {
        self.at(cx.text_scale_factor())
    }
}

/// One row per widget. `text`: font sizes, times k. `rows`: line heights, times k on even px. `wide`: widths that hold
/// a word or a figure, the same. `fits`: a box at least as tall as this row, with [`ROOM`]. `holds`: the same, for a
/// box whose metrics name only the font. `grows`: a height made of this row, so it takes the row's growth.
/// `follows`: the same, where only the row's font is named. `inner`: metrics inside these. To add a widget: its row.
macro_rules! text_scaled {
    ($($ty:ty {
        $(text($($text:ident).+);)*
        $(rows($row:ident);)*
        $(wide($wide:ident);)*
        $(inner($inner:ident);)*
        $(fits($fits:ident: $($by:ident).+);)*
        $(holds($($holds:ident).+: $($font:ident).+);)*
        $(grows($grows:ident: $from:ident);)*
        $(follows($follows:ident: $line:ident);)*
    })+) => {$(
        impl AtTextScale for $ty {
            fn scaled(self, k: f32) -> Self {
                let mut m = self;
                $(m.$($text).+ *= k;)*
                $(m.$row = even(m.$row * k);)*
                $(m.$wide = even(m.$wide * k);)*
                $(m.$inner = m.$inner.scaled(k);)*
                $(m.$fits = m.$fits.max(m.$($by).+ + ROOM);)*
                $(m.$($holds).+ = m.$($holds).+.max(line(m.$($font).+) + ROOM);)*
                $(m.$grows += m.$from - self.$from;)*
                $(m.$follows += line(m.$line) - line(self.$line);)*
                m
            }
        }
    )+};
}

text_scaled! {
    crate::button::elastic::ButtonMetrics { text(font); rows(label_row); fits(height: label_row); }
    crate::button_group::elastic::GroupMetrics {
        text(font); rows(label_row); inner(button); fits(height: label_row);
    }
    crate::split_button::elastic::SplitMetrics { inner(group); }
    crate::spin_button::elastic::SpinMetrics { wide(field_w); inner(group); }
    crate::checkbox::elastic::CheckboxMetrics { text(font); rows(label_row); fits(height: label_row); }
    crate::radio::elastic::RadioMetrics { text(font); rows(label_row); fits(height: label_row); }
    crate::switch::elastic::SwitchMetrics { text(font); rows(label_row); fits(height: label_row); }
    crate::segmented::elastic::SegmentedMetrics {
        text(font); rows(label_row); wide(segment); fits(height: label_row);
    }
    crate::slider::elastic::ElasticMetrics { text(font); text(bubble_font); rows(label_row); }
    crate::text_field::elastic::FieldMetrics {
        text(font); text(small); rows(value_row); rows(label_row); rows(helper_row);
        grows(height: value_row); grows(height: label_row);
    }
    crate::select::elastic::ListMetrics { inner(field); fits(row_h: field.value_row); }
    crate::banner::elastic::BannerMetrics { text(font); rows(row); grows(height: row); }
    crate::badge::elastic::BadgeMetrics { text(font); rows(height); wide(digit); }
    crate::toast::elastic::ToastMetrics { text(base.font); rows(row); grows(height: row); }
    crate::tooltip::elastic::TooltipMetrics { text(base.font); rows(row); }
    crate::skeleton::elastic::SkeletonMetrics { text(line_h); rows(pitch); }
    crate::containers::list::ListMetrics { text(font); holds(row: font); }
    crate::containers::swipe::SwipeMetrics { text(font); wide(action_w); holds(row: font); }
    crate::containers::expander::ExpanderMetrics { text(font); holds(header: font); }
    crate::calendar::elastic::CalendarMetrics {
        text(font); text(title_font); rows(row);
        fits(cell: row); fits(header_h: row); fits(weekday_h: row);
    }
    crate::time_field::elastic::FieldMetrics { text(font); rows(row); fits(height: row); }
    crate::date_picker::elastic::DatePickerMetrics { inner(field); inner(calendar); }
    crate::time_dial::elastic::DialMetrics { text(font); rows(row); fits(period_h: row); }
    crate::color_picker::elastic::ColourMetrics { text(font); rows(text_row); fits(row: text_row); }
    crate::popover::elastic::PopoverMetrics {
        text(base.font); wide(action_w); holds(anchor_h: base.font); holds(base.target: base.font);
    }
    crate::menu::elastic::MenuMetrics {
        text(base.font); holds(row_h: base.font); holds(base.target: base.font);
    }
    crate::dialog::elastic::DialogMetrics {
        text(base.font); text(title_font); wide(ghost_w); wide(primary_w); holds(base.target: base.font);
    }
    crate::tabs::elastic::TabsMetrics { text(base.font); holds(base.target: base.font); }
    crate::tab_bar::elastic::TabBarMetrics { text(label_font); follows(bar_h: label_font); }
    crate::app_bar::elastic::AppBarMetrics {
        text(small_font); text(large_font); holds(small_h: small_font);
        follows(large_h: large_font);
    }
    crate::navigation_drawer::elastic::DrawerMetrics { text(base.font); holds(base.target: base.font); }
    crate::floating_toolbar::elastic::ToolbarMetrics { text(base.font); holds(base.target: base.font); }
}
