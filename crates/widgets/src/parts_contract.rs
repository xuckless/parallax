//! The shared parts' contract rows (docs/widgets-parts.md): each part takes its token, and the default token keeps
//! today's look. Layout is read from debug bounds under reduced motion (so a motion lands at once); "frames" rows
//! read the animation frames the window asks for after a press.

use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, AppContext as _, Context, IntoElement, Modifiers, MouseButton, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use parallax_motion::ReduceMotion;

use crate::{
    Button, InkKind, PartTokens, ProgressBar, SegmentItem, SegmentedControl, Slider, SliderState,
    Switch, TabBar, TabBarItem, TabItem, Tabs, Theme, TogglePart, test_support::init_with_theme,
};

type Build = Rc<dyn Fn() -> AnyElement>;

struct Host(Build);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child((self.0)())
    }
}

/// A window showing `build` under a theme whose parts `parts` changed and whose motion is `reduce`.
fn open(
    cx: &mut TestAppContext,
    reduce: ReduceMotion,
    parts: impl FnOnce(&mut PartTokens),
    build: impl Fn() -> AnyElement + 'static,
) -> VisualTestContext {
    cx.update(|cx| {
        init_with_theme(cx);
        let mut theme = cx.global::<Theme>().clone();
        theme.motion.reduce_motion = reduce;
        // The bar with a ripple: the floating one has none.
        theme.size.nav.tab_bar_shape = crate::TabBarShape::Docked;
        parts(&mut theme.parts);
        theme.set(cx);
    });
    let build: Build = Rc::new(build);
    let (_, mut cx) = cx.add_window_view(move |_, _| Host(build.clone()));
    cx.simulate_resize(size(px(400.), px(300.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// The frames the window asks for after a press at `at`, once what the first draw started has settled.
fn frames_after_press(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) -> usize {
    cx.advance_clock(Duration::from_secs(2));
    draw(cx);
    cx.update(|window, cx| window.run_next_frame_callbacks(cx));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    cx.update(|window, cx| window.run_next_frame_callbacks(cx))
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(selector).expect(selector)
}

const RIPPLE: fn(&mut PartTokens) = |p| p.ink.kind = InkKind::Ripple;
const MORPH: fn(&mut PartTokens) = |p| p.press_morph.radius = Some(px(4.));

fn button() -> AnyElement {
    Button::new("b")
        .label("Go")
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn segmented() -> AnyElement {
    SegmentedControl::new("s")
        .selected(Some(0))
        .segments(["A", "B"].map(SegmentItem::new))
        .on_change(|_, _, _| {})
        .into_any_element()
}

/// G4 and G1: (name, parts, press point, build, frames asked by the press). The default's fill fades, so it asks
/// for a few; a morph or a ripple moves too, and asks for more.
#[gpui::test]
fn a_press_asks_for_frames_only_while_a_part_moves(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        fn(&mut PartTokens),
        gpui::Point<gpui::Pixels>,
        fn() -> AnyElement,
        bool,
    );
    let rows: [Row; 8] = [
        (
            "button, default",
            |_| {},
            point(px(10.), px(10.)),
            button,
            false,
        ),
        (
            "button, morph",
            MORPH,
            point(px(10.), px(10.)),
            button,
            true,
        ),
        (
            "button, ripple",
            RIPPLE,
            point(px(10.), px(10.)),
            button,
            true,
        ),
        (
            "segmented, default",
            |_| {},
            point(px(150.), px(24.)),
            segmented,
            false,
        ),
        (
            "segmented, morph",
            MORPH,
            point(px(150.), px(24.)),
            segmented,
            true,
        ),
        (
            "segmented, ripple",
            RIPPLE,
            point(px(150.), px(24.)),
            segmented,
            true,
        ),
        (
            "tabs, ripple",
            RIPPLE,
            point(px(20.), px(20.)),
            || {
                Tabs::new("t")
                    .selected(Some(0))
                    .tabs((0..3).map(|ix| TabItem::new(format!("Tab {ix}")).panel(div())))
                    .on_change(|_, _, _| {})
                    .into_any_element()
            },
            true,
        ),
        (
            "tab bar, ripple",
            RIPPLE,
            point(px(20.), px(20.)),
            || {
                TabBar::new("bar")
                    .selected(0)
                    .items(["A", "B"].map(TabBarItem::new))
                    .on_select(|_, _, _| {})
                    .into_any_element()
            },
            true,
        ),
    ];
    // A button's fill and a segmented control's thumb follow a press by themselves, so their rows compare with their own
    // default's.
    let mut baseline = 0;
    for (name, parts, at, build, frames) in rows {
        let cx = &mut open(cx, ReduceMotion::Never, parts, build);
        let asked = frames_after_press(cx, at);
        match name {
            "button, default" | "segmented, default" => baseline = asked,
            _ if name.starts_with("segmented") || name.starts_with("button") => {
                assert!(asked > baseline, "{name}: {asked} frames")
            }
            _ => assert_eq!(asked > 0, frames, "{name}"),
        }
    }
}

/// G1, C5: a press ends when the button goes up outside the part too, so its held ripple fades (frames are asked)
/// instead of staying drawn. (name, where the button goes up, frames asked after it)
#[gpui::test]
fn a_ripple_ends_when_the_press_is_let_go_outside(cx: &mut TestAppContext) {
    let rows = [
        ("up over the button", point(px(10.), px(10.)), true),
        ("up outside the button", point(px(150.), px(200.)), true),
    ];
    for (name, up, fades) in rows {
        let cx = &mut open(cx, ReduceMotion::Never, RIPPLE, button);
        cx.simulate_mouse_down(
            point(px(10.), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        crate::test_support::pass(cx, 1000);
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        draw(cx);
        let held = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(held, 0, "{name}: a held, grown ripple asks for no frame");
        cx.simulate_mouse_up(up, MouseButton::Left, Modifiers::default());
        draw(cx);
        let after = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(
            after > 0,
            fades,
            "{name}: the ripple fades after the release"
        );
    }
}

fn switch(checked: bool) -> impl Fn() -> AnyElement {
    move || {
        Switch::new("sw")
            .checked(checked)
            .on_change(|_, _, _, _| {})
            .slot(|_| div().into_any_element())
            .part(TogglePart::ThumbIcon, |s| s.size(px(6.)))
            .into_any_element()
    }
}

/// G5: the thumb's size per state, and its icon slot. (name, checked, parts, press or hover first, expected size)
#[gpui::test]
fn the_switch_thumb_takes_its_size_and_icon(cx: &mut TestAppContext) {
    let (off, on, pressed) = (
        size(px(10.), px(8.)),
        size(px(24.), px(12.)),
        size(px(30.), px(12.)),
    );
    type Row = (
        &'static str,
        bool,
        fn(&mut PartTokens),
        u8,
        Option<gpui::Size<gpui::Pixels>>,
    );
    let rows: [Row; 5] = [
        ("default", false, |_| {}, 0, None),
        (
            "off",
            false,
            |p| p.switch_thumb.off = Some(size(px(10.), px(8.))),
            0,
            Some(off),
        ),
        (
            "on",
            true,
            |p| p.switch_thumb.on = Some(size(px(24.), px(12.))),
            0,
            Some(on),
        ),
        (
            "pressed",
            true,
            |p| p.switch_thumb.pressed = Some(size(px(30.), px(12.))),
            1,
            Some(pressed),
        ),
        (
            "hover",
            false,
            |p| p.switch_thumb.hover = Some(size(px(24.), px(12.))),
            2,
            Some(on),
        ),
    ];
    let mut default_size = None;
    for (name, checked, parts, act, expected) in rows {
        let cx = &mut open(cx, ReduceMotion::Always, parts, switch(checked));
        match act {
            1 => cx.simulate_mouse_down(
                point(px(10.), px(10.)),
                MouseButton::Left,
                Modifiers::default(),
            ),
            2 => cx.simulate_mouse_move(point(px(10.), px(10.)), None, Modifiers::default()),
            _ => {}
        }
        draw(cx);
        let thumb = bounds(cx, "switch-thumb");
        let track = bounds(cx, "switch-track");
        match expected {
            Some(expected) => {
                assert_eq!(thumb.size, expected, "{name}");
                assert_eq!(
                    thumb.origin.y - track.origin.y,
                    (track.size.height - expected.height) / 2.,
                    "{name}: centred"
                );
            }
            None => default_size = Some(thumb.size),
        }
    }
    assert!(
        default_size.is_some_and(|s| s.width == s.height),
        "the default thumb is round"
    );

    for (icon, shown) in [(false, false), (true, true)] {
        let cx = &mut open(
            cx,
            ReduceMotion::Always,
            move |p| p.switch_thumb.icon = icon,
            switch(false),
        );
        let found = cx.debug_bounds("switch-thumb-icon");
        assert_eq!(
            found.map(|b| b.size),
            shown.then_some(size(px(6.), px(6.))),
            "icon {icon}"
        );
    }
}

fn slider(state: &gpui::Entity<SliderState>) -> impl Fn() -> AnyElement + use<> {
    let state = state.clone();
    move || Slider::new(&state).into_any_element()
}

/// G7 and G25: the track's gap, stops, label, indicator thickness, bar thumb and inner thumb.
#[gpui::test]
fn the_slider_track_takes_its_tokens(cx: &mut TestAppContext) {
    let state = cx.new(|_| SliderState::new().min(0.).max(100.).default_value(50.));

    // The test's pointer rests at the corner, on the slider, where the thumb would grow.
    let plain = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.thumb_grows = None,
        slider(&state),
    );
    let (fill, thumb) = (
        bounds(plain, "slider-fill"),
        bounds(plain, "slider-thumb-End"),
    );
    assert!(
        plain.debug_bounds("slider-track-piece").is_none(),
        "default: one track"
    );
    assert!(
        plain.debug_bounds("slider-stop-1").is_none(),
        "default: no stop"
    );
    assert!(
        plain.debug_bounds("slider-inner-thumb").is_none(),
        "default: no inner thumb"
    );
    assert_eq!(
        fill.size.height,
        bounds(plain, "slider-track").size.height,
        "default: fill as thick as the track"
    );
    let (round_width, round_height) = (thumb.size.width, thumb.size.height);

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.gap = px(6.),
        slider(&state),
    );
    let (fill, thumb, piece) = (
        bounds(cx, "slider-fill"),
        bounds(cx, "slider-thumb-End"),
        bounds(cx, "slider-track-piece"),
    );
    assert_eq!(thumb.left() - fill.right(), px(6.), "gap before the thumb");
    assert_eq!(piece.left() - thumb.right(), px(6.), "gap after the thumb");

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.stop_size = px(4.),
        slider(&state),
    );
    assert_eq!(
        bounds(cx, "slider-stop-1").size,
        size(px(4.), px(4.)),
        "stop dot"
    );

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.indicator_thickness = Some(px(12.)),
        slider(&state),
    );
    assert_eq!(
        bounds(cx, "slider-fill").size.height,
        px(12.),
        "thick indicator"
    );

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.thumb_width = Some(px(4.)),
        slider(&state),
    );
    assert_eq!(
        bounds(cx, "slider-thumb-End").size,
        size(px(4.), round_height),
        "bar thumb (the round one was {round_width} wide)"
    );

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.inner_thumb = Some(px(8.)),
        slider(&state),
    );
    assert_eq!(
        bounds(cx, "slider-inner-thumb").size,
        size(px(8.), px(8.)),
        "inner thumb"
    );

    for (label, shown) in [(false, false), (true, true)] {
        let cx = &mut open(
            cx,
            ReduceMotion::Always,
            move |p| p.track.value_label = label,
            slider(&state),
        );
        let thumb = bounds(cx, "slider-thumb-End");
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::default());
        draw(cx);
        assert_eq!(
            cx.debug_bounds("slider-value-label").is_some(),
            shown,
            "value label {label}"
        );
    }
}

fn progress() -> AnyElement {
    ProgressBar::new("p").value(Some(50.)).into_any_element()
}

/// G7: a progress bar's gap after the value, its stop and a thicker indicator.
#[gpui::test]
fn the_progress_track_takes_its_tokens(cx: &mut TestAppContext) {
    let plain = &mut open(cx, ReduceMotion::Always, |_| {}, progress);
    assert!(
        plain.debug_bounds("progress-stop").is_none(),
        "default: no stop"
    );
    let (indicator, track) = (
        bounds(plain, "progress-indicator"),
        bounds(plain, "progress-track"),
    );
    assert_eq!(
        track.left(),
        indicator.left(),
        "default: the track runs under the value"
    );

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.progress_gap = px(4.),
        progress,
    );
    let (indicator, track) = (
        bounds(cx, "progress-indicator"),
        bounds(cx, "progress-track"),
    );
    assert_eq!(
        track.left() - indicator.right(),
        px(4.),
        "gap after the value"
    );

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.stop_size = px(4.),
        progress,
    );
    assert_eq!(
        bounds(cx, "progress-stop").size,
        size(px(4.), px(4.)),
        "stop dot"
    );

    let cx = &mut open(
        cx,
        ReduceMotion::Always,
        |p| p.track.indicator_thickness = Some(px(10.)),
        progress,
    );
    assert_eq!(
        bounds(cx, "progress-indicator").size.height,
        px(10.),
        "thick indicator"
    );
}

/// G1: an open menu's row takes the ink too: a press asks for more frames than the default's highlight does.
#[gpui::test]
fn a_menu_row_takes_ink(cx: &mut TestAppContext) {
    use crate::menu::MenuBuilder as _;
    use gpui::InteractiveElement as _;
    let mut baseline = 0;
    for (name, parts) in [
        ("default", (|_| {}) as fn(&mut PartTokens)),
        ("ripple", RIPPLE),
    ] {
        let cx = &mut open(cx, ReduceMotion::Never, parts, || {
            crate::DropdownMenu::new("m")
                .trigger(
                    Button::new("trigger")
                        .debug_selector(|| "trigger".into())
                        .child("Edit"),
                )
                .items([
                    crate::MenuItem::new("Cut").on_select(|_, _| {}),
                    crate::MenuItem::new("Paste"),
                ])
                .into_any_element()
        });
        let trigger = bounds(cx, "trigger").center();
        cx.simulate_click(trigger, Modifiers::default());
        draw(cx);
        cx.advance_clock(Duration::from_secs(2));
        draw(cx);
        let row = bounds(cx, "menu-item:Cut").center();
        let asked = frames_after_press(cx, row);
        match name {
            "default" => baseline = asked,
            _ => assert!(asked > baseline, "{name}: {asked} frames"),
        }
    }
}

/// G1: a list row takes the ink.
#[gpui::test]
fn a_list_row_takes_ink(cx: &mut TestAppContext) {
    use crate::{List, ListRow, ListSection};
    use gpui::InteractiveElement as _;
    let rows = [
        ("default", (|_| {}) as fn(&mut PartTokens), false),
        ("ripple", RIPPLE, true),
    ];
    for (name, parts, frames) in rows {
        let cx = &mut open(cx, ReduceMotion::Never, parts, || {
            let row = ListRow::new("r").title("Row").on_click(|_, _, _| {});
            let list = List::new("l").section(ListSection::new("s").row(row));
            div()
                .debug_selector(|| "row".into())
                .child(list)
                .into_any_element()
        });
        let row = bounds(cx, "row").center();
        assert_eq!(frames_after_press(cx, row) > 0, frames, "{name}");
    }
}
