//! GtkLevelBar's documented offsets and discrete blocks as rows, its meter node, and the styling contract's rows.

use gpui::{TestAppContext, accesskit::Role as A11yRole, px};

use super::*;
use crate::test_support::{a11y_node, open_still as harness, redraw_with_sheet};

/// GTK's rule: the offset whose interval tops the value names the fill, the last one past it. (name, fraction,
/// offsets, expected status)
#[test]
fn the_offset_topping_the_value_picks_the_colour() {
    let shuffled = [DEFAULT_OFFSETS[2], DEFAULT_OFFSETS[0], DEFAULT_OFFSETS[1]];
    // (name, fraction, offsets, the level's status: `None` for no level, `Some(None)` for the accent)
    type Row<'a> = (&'a str, f32, &'a [LevelOffset], Option<Option<Status>>);
    let rows: [Row; 7] = [
        (
            "empty is low",
            0.,
            &DEFAULT_OFFSETS,
            Some(Some(Status::Warning)),
        ),
        (
            "at low's top",
            0.25,
            &DEFAULT_OFFSETS,
            Some(Some(Status::Warning)),
        ),
        ("just past low: high", 0.26, &DEFAULT_OFFSETS, Some(None)),
        ("at high's top", 0.75, &DEFAULT_OFFSETS, Some(None)),
        (
            "past high: full",
            0.9,
            &DEFAULT_OFFSETS,
            Some(Some(Status::Success)),
        ),
        ("order given does not matter", 0.5, &shuffled, Some(None)),
        ("no offsets", 0.5, &[], None),
    ];
    for (name, at, offsets, expected) in rows {
        assert_eq!(level_of(at, offsets).map(|(_, s)| s), expected, "{name}");
    }
    let past = [(0.5, Some(Status::Danger))];
    assert_eq!(
        level_of(0.9, &past).map(|(_, s)| s),
        Some(Some(Status::Danger)),
        "past the last offset: the last one"
    );
}

/// Discrete mode: one block per unit of the range (GTK: 0 to 5 is five blocks), continuous past `MAX_BLOCKS`. (name,
/// value, min, max, (blocks, filled))
#[test]
fn discrete_blocks_count_units_of_the_range() {
    let rows = [
        ("five units", 3., 0., 5., Some((5, 3))),
        ("rounds to the nearest block", 2.6, 0., 5., Some((5, 3))),
        ("clamped above", 9., 0., 5., Some((5, 5))),
        ("clamped below", -1., 0., 5., Some((5, 0))),
        (
            "a range under one unit is one block",
            0.6,
            0.,
            0.5,
            Some((1, 1)),
        ),
        ("the most blocks", 1., 0., 64., Some((64, 1))),
        ("past the most: continuous", 1., 0., 65., None),
        ("a NaN range is one block", 1., f32::NAN, 5., Some((1, 0))),
    ];
    for (name, value, min, max, expected) in rows {
        assert_eq!(blocks(value, min, max), expected, "{name}");
    }
}

/// A meter with its value, minimum, maximum and value text; discrete mode draws the blocks.
#[gpui::test]
fn it_is_a_meter_and_draws_blocks(cx: &mut TestAppContext) {
    let cx = &mut harness(cx, || {
        LevelBar::new("battery")
            .accessibility_label("Battery")
            .range(0., 5.)
            .value(3.)
            .value_text("3 of 5")
            .mode(LevelMode::Discrete)
            .into_any_element()
    });
    let node = a11y_node(cx, A11yRole::Meter, "Battery");
    assert_eq!(node.numeric_value(), Some(3.));
    assert_eq!(node.min_numeric_value(), Some(0.));
    assert_eq!(node.max_numeric_value(), Some(5.));
    assert_eq!(node.value(), Some("3 of 5"));
    assert!(
        cx.debug_bounds("level-bar-block-4").is_some(),
        "five blocks"
    );
    assert!(cx.debug_bounds("level-bar-block-5").is_none(), "only five");
}

/// Bounds that are NaN or upside down draw without a panic, the value inside them. (name, min, max, value read)
#[gpui::test]
fn odd_bounds_draw(cx: &mut TestAppContext) {
    let rows = [
        ("a NaN minimum", f32::NAN, 5., Some(3.)),
        ("a maximum under the minimum", 4., 1., Some(4.)),
    ];
    for (name, min, max, read) in rows {
        let cx = &mut harness(cx, move || {
            LevelBar::new("odd")
                .accessibility_label("Odd")
                .range(min, max)
                .value(3.)
                .mode(LevelMode::Discrete)
                .into_any_element()
        });
        let node = a11y_node(cx, A11yRole::Meter, "Odd");
        assert_eq!(node.numeric_value(), read, "{name}");
    }
}

/// The styling contract: (a) root, (b) part, and (e) a theme sheet row with the app's row beating it.
#[gpui::test]
fn root_part_and_sheet_styles_take_effect(cx: &mut TestAppContext) {
    let cx_ = &mut harness(cx, || {
        LevelBar::new("bar")
            .value(0.5)
            .h(px(12.))
            .part(LevelBarPart::Fill, |s| s.h(px(4.)))
            .into_any_element()
    });
    assert_eq!(
        cx_.debug_bounds("level-bar-trough").map(|b| b.size.height),
        Some(px(12.)),
        "root"
    );
    let fill = cx_.debug_bounds("level-bar-fill").expect("fill");
    assert_eq!(
        (fill.size.height, fill.size.width),
        (px(4.), px(100.)),
        "part, half"
    );

    let rows = [
        ("the sheet's row", false, px(6.)),
        ("the app's row beats it", true, px(8.)),
    ];
    for (name, own, height) in rows {
        let cx = &mut harness(cx, move || {
            LevelBar::new("bar")
                .value(0.5)
                .when(own, |bar| bar.part(LevelBarPart::Fill, |s| s.h(px(8.))))
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            level_bar: s.level_bar.part(LevelBarPart::Fill, |s| s.h(px(6.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("level-bar-fill").map(|b| b.size.height),
            Some(height),
            "{name}"
        );
    }
}
