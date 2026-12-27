//! App bar: the collapse table, the large title folding into the toolbar as content scrolls, the heading, the back
//! button wired to a navigator, the safe area and the styling contract.

use std::time::Duration;

use a11y_table::Tree;
use gpui::{
    AppContext as _, Context, Edges, Modifiers, Render, TestAppContext, VisualTestContext,
    WindowInsets, accesskit::Role as AxRole,
};
use parallax_motion::navigator::Route;

use super::*;

/// How a test row builds the widget.
type Build = fn(AppBar) -> AppBar;
use crate::{
    tabs::tests::settle,
    test_support::{init_with_theme, redraw_with_sheet},
};

struct Harness {
    offset: Pixels,
    build: fn(AppBar) -> AppBar,
    navigator: Entity<Navigator>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col().child((self.build)(
            AppBar::new("bar")
                .debug_selector(|| "bar".into())
                .title("Inbox")
                .navigator(&self.navigator)
                .scroll_offset(self.offset),
        ))
    }
}

fn page(name: &'static str) -> Route {
    Route::new(move |_, _, _| div().child(name).into_any_element()).name(name)
}

fn open(
    cx: &mut TestAppContext,
    pages: usize,
    build: fn(AppBar) -> AppBar,
) -> (VisualTestContext, Entity<Harness>) {
    cx.update(init_with_theme);
    let (view, mut cx) = cx.add_window_view(move |_, cx| {
        let navigator = cx.new(|cx| Navigator::new((0..pages).map(|_| page("page")), cx));
        cx.observe(&navigator, |_, _, cx| cx.notify()).detach();
        Harness {
            offset: px(0.),
            build,
            navigator,
        }
    });
    cx.simulate_a11y_activation();
    settle(&mut cx);
    (cx, view)
}

fn scroll_to(cx: &mut VisualTestContext, view: &Entity<Harness>, offset: f32) {
    view.update(cx, |this, cx| {
        this.offset = px(offset);
        cx.notify();
    });
    settle(cx);
}

fn height(cx: &mut VisualTestContext) -> f32 {
    cx.debug_bounds("bar")
        .expect("the bar")
        .size
        .height
        .as_f32()
}

/// The pure collapse: (name, behaviour, large title, collapsed, offset, toolbar row, large row, scrolled under,
/// toolbar title). Toolbar 56, large title 52.
#[test]
fn layout_follows_the_collapse() {
    type Row = (
        &'static str,
        ScrollBehavior,
        bool,
        f32,
        f32,
        f32,
        f32,
        bool,
        bool,
    );
    let rows: [Row; 6] = [
        (
            "expanded at the top",
            ScrollBehavior::ExitUntilCollapsed,
            true,
            0.,
            0.,
            56.,
            52.,
            false,
            false,
        ),
        (
            "half collapsed",
            ScrollBehavior::ExitUntilCollapsed,
            true,
            26.,
            26.,
            56.,
            26.,
            false,
            false,
        ),
        (
            "collapsed: the toolbar title shows",
            ScrollBehavior::ExitUntilCollapsed,
            true,
            52.,
            80.,
            56.,
            0.,
            true,
            true,
        ),
        (
            "no large title: scrolled under at once",
            ScrollBehavior::Pinned,
            false,
            0.,
            1.,
            56.,
            0.,
            true,
            true,
        ),
        (
            "enter always hides the toolbar too",
            ScrollBehavior::EnterAlways,
            false,
            30.,
            300.,
            26.,
            0.,
            true,
            true,
        ),
        (
            "enter always with a large title: the large row goes first",
            ScrollBehavior::EnterAlways,
            true,
            60.,
            300.,
            48.,
            0.,
            true,
            true,
        ),
    ];
    for (name, behavior, large, collapsed, offset, bar, large_row, under, toolbar_title) in rows {
        let large = if large { px(52.) } else { px(0.) };
        let limit = collapse_limit(behavior, px(56.), large);
        assert!(
            px(collapsed) <= limit,
            "{name}: the row's collapse is within its limit"
        );
        let got = layout(px(56.), large, px(collapsed), px(offset));
        assert_eq!(
            (got.bar, got.large, got.scrolled_under, got.toolbar_title),
            (px(bar), px(large_row), under, toolbar_title),
            "{name}"
        );
    }
}

/// Through the window: the large title folds into the bar as the content scrolls, and the one heading moves from
/// the large title to the toolbar. (offset, bar height, heading's height is the large title's)
#[gpui::test]
fn the_large_title_collapses_with_the_scroll(cx: &mut TestAppContext) {
    let (ref mut cx, view) = open(cx, 1, |bar| bar.large_title(true));
    let rows = [
        (0., 108., true),
        (30., 78., true),
        (200., 56., false),
        (0., 108., true),
    ];
    for (offset, expected, large_heading) in rows {
        scroll_to(cx, &view, offset);
        assert_eq!(height(cx), expected, "offset {offset}");
        let tree = Tree::last(cx);
        let heading = tree.node("bar-title");
        assert_eq!(heading.role(), AxRole::Heading, "offset {offset}");
        // AccessKit counts levels from 0: heading level 1.
        assert_eq!(heading.level(), Some(0), "offset {offset}");
        assert_eq!(heading.label(), Some("Inbox"), "offset {offset}");
        let tall = tree.bounds("bar-title").size.height > px(52.) - px(1.);
        assert_eq!(
            tall, large_heading,
            "offset {offset}: the large title is the heading"
        );
    }
}

/// `EnterAlways`: the bar leaves as the content scrolls forward and comes back on a scroll back.
#[gpui::test]
fn enter_always_hides_and_returns(cx: &mut TestAppContext) {
    let (ref mut cx, view) = open(cx, 1, |bar| {
        bar.scroll_behavior(ScrollBehavior::EnterAlways)
    });
    let rows = [(0., 56.), (20., 36.), (300., 0.), (280., 20.), (0., 56.)];
    for (offset, expected) in rows {
        scroll_to(cx, &view, offset);
        assert_eq!(height(cx), expected, "offset {offset}");
    }
}

/// The back button shows while the navigator can pop and pops it (`maybe_pop`, so pop guards hold); a leading
/// element of the app's replaces it. (name, pages, build, back button shown)
#[gpui::test]
fn the_back_button_follows_the_navigator(cx: &mut TestAppContext) {
    let rows: [(&str, usize, Build, bool); 3] = [
        ("one page: no back button", 1, |b| b, false),
        ("two pages: back", 2, |b| b, true),
        (
            "the app's leading item wins",
            2,
            |b| b.leading(div().child("Menu")),
            false,
        ),
    ];
    for (name, pages, build, shown) in rows {
        let (ref mut cx, view) = open(cx, pages, build);
        let tree = Tree::last(cx);
        assert_eq!(tree.has("bar-back"), shown, "{name}");
        if !shown {
            continue;
        }
        assert_eq!(tree.node("bar-back").label(), Some("Back"), "{name}");
        let at = tree.bounds("bar-back").center();
        cx.simulate_click(at, Modifiers::none());
        settle(cx);
        let routes = view.update(cx, |this, cx| this.navigator.read(cx).routes().len());
        assert_eq!(routes, 1, "{name}: popped");
        assert!(!Tree::last(cx).has("bar-back"), "{name}: gone at the root");
    }
}

/// The bar pads itself by the top safe area (status bar, notch).
#[gpui::test]
fn the_bar_sits_below_the_top_safe_area(cx: &mut TestAppContext) {
    let (ref mut cx, _) = open(cx, 1, |b| b);
    cx.simulate_insets_change(WindowInsets {
        safe_area: Edges {
            top: px(40.),
            ..Edges::default()
        },
        ..WindowInsets::default()
    });
    settle(cx);
    assert_eq!(height(cx), 40. + 56.);
    let title = Tree::last(cx).bounds("bar-title");
    assert!(title.top() >= px(40.), "{title:?}");
}

/// The styling contract: (name, build, offset, bar height). The scrolled-under style applies only while content
/// scrolls under the bar.
#[gpui::test]
fn root_part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32, f32); 4] = [
        ("root style", |b| b.h(px(70.)), 0., 70.),
        (
            "part style",
            |b| b.part(AppBarPart::Root, |s| s.h(px(80.))),
            0.,
            80.,
        ),
        (
            "a scrolled-under style at rest does nothing",
            |b| b.part_state(AppBarPart::Root, State::ScrolledUnder, |s| s.h(px(90.))),
            0.,
            56.,
        ),
        (
            "a scrolled-under style while scrolled",
            |b| b.part_state(AppBarPart::Root, State::ScrolledUnder, |s| s.h(px(90.))),
            10.,
            90.,
        ),
    ];
    for (name, build, offset, expected) in rows {
        let (ref mut cx, view) = open(cx, 1, build);
        scroll_to(cx, &view, offset);
        assert_eq!(height(cx), expected, "{name}");
    }
}

/// `AppBarMotion`: the toolbar title's fade runs the app's transition. (name, build, still fading after 300 ms)
#[gpui::test]
fn a_motion_override_takes_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, bool); 2] = [
        ("theme", |b| b.large_title(true), false),
        (
            "10 s fade",
            |b| {
                b.large_title(true).motion(|m| {
                    m.title(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (name, build, fading) in rows {
        let (ref mut cx, view) = open(cx, 1, build);
        view.update(cx, |this, cx| {
            this.offset = px(200.);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(300));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(frames > 0, fading, "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.app_bar` takes effect, and the app's own row
/// beats it. (name, build, bar height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |b| b, 80.),
        (
            "the app's row beats it",
            |b| b.part(AppBarPart::Root, |s| s.h(px(90.))),
            90.,
        ),
    ];
    for (name, build, expected) in rows {
        let (ref mut cx, _) = open(cx, 1, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            app_bar: s.app_bar.part(AppBarPart::Root, |s| s.h(px(80.))),
            ..s
        });
        assert_eq!(height(cx), expected, "{name}");
    }
}
