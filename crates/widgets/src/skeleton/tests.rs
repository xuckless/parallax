//! Skeleton rows: gpui-kit's pulse and flutter_animate's shimmer as a table, the shapes, screen readers (hidden
//! shapes, a busy group), reduced motion and the styling contract.

use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, Context, Render, TestAppContext, VisualTestContext, accesskit::Role as A11yRole,
    px, size,
};
use parallax_motion::curves::Linear;

use super::*;
use crate::test_support::init_with_theme;

type Build = Rc<dyn Fn() -> AnyElement>;

struct Host(Build);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child((self.0)())
    }
}

fn harness(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(init_with_theme);
    let build: Build = Rc::new(build);
    let (_, cx) = cx.add_window_view(move |_, _| Host(build.clone()));
    cx.simulate_resize(size(px(400.), px(300.)));
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn frames_asked(cx: &mut VisualTestContext) -> usize {
    cx.executor().advance_clock(Duration::from_millis(16));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.simulate_next_frame(cx))
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(selector).expect(selector)
}

/// gpui-kit's pulse (`1 - delta * 0.5`) and the shimmer band crossing the bone: (name, effect, phase, look).
#[test]
fn each_effect_looks_as_its_source() {
    let rows = [
        (
            "pulse at rest",
            SkeletonEffect::Pulse,
            Some(0.),
            Look::Pulse { opacity: 1. },
        ),
        (
            "pulse at its dimmest",
            SkeletonEffect::Pulse,
            Some(1.),
            Look::Pulse { opacity: 0.5 },
        ),
        (
            "shimmer enters from the start",
            SkeletonEffect::Shimmer,
            Some(0.),
            Look::Shimmer { band_left: -BAND },
        ),
        (
            "shimmer leaves at the end",
            SkeletonEffect::Shimmer,
            Some(1.),
            Look::Shimmer { band_left: 1. },
        ),
        (
            "reduced motion: still",
            SkeletonEffect::Shimmer,
            None,
            Look::Still,
        ),
    ];
    for (name, effect, phase, expected) in rows {
        assert_eq!(look(effect, phase, &Linear), expected, "{name}");
    }
}

/// Shapes: a rect is one full bone, text is lines with a shorter last one, a circle one round bone.
#[gpui::test]
fn shapes_lay_out_their_bones(cx: &mut TestAppContext) {
    assert_eq!(bones(SkeletonShape::Text { lines: 3 }), vec![1., 1., 0.6]);
    assert_eq!(bones(SkeletonShape::Text { lines: 1 }), vec![1.]);
    let cx = harness(cx, || {
        div()
            .flex()
            .flex_col()
            .child(Skeleton::new("lines").shape(SkeletonShape::Text { lines: 2 }))
            .into_any_element()
    });
    let (first, last) = (bounds(cx, "skeleton-bone-0"), bounds(cx, "skeleton-bone-1"));
    assert_eq!(first.size.width, px(200.));
    assert_eq!(last.size.width, px(120.), "the last line is shorter");
    assert!(last.top() > first.bottom(), "lines stack with a gap");
}

/// Screen readers: the shapes are hidden; the group around them is a busy group with its label.
#[gpui::test]
fn skeletons_are_hidden_inside_a_busy_group(cx: &mut TestAppContext) {
    let cx = harness(cx, || {
        SkeletonGroup::new("card")
            .accessibility_label("Loading profile")
            .child(Skeleton::new("avatar").shape(SkeletonShape::Circle))
            .child(Skeleton::new("text").shape(SkeletonShape::Text { lines: 2 }))
            .into_any_element()
    });
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    let (_, group) = nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::Group)
        .expect("the group");
    assert_eq!(group.label(), Some("Loading profile"));
    assert!(group.is_busy());
    assert!(
        nodes.iter().all(|(_, node)| node.role() == A11yRole::Group
            || node.role() == A11yRole::Window
            || node.is_hidden()),
        "the shapes are hidden: {nodes:?}"
    );
}

/// An animating skeleton asks for frames while drawn; under reduced motion it is still and asks for none.
#[gpui::test]
fn reduced_motion_skeleton_is_still(cx: &mut TestAppContext) {
    for effect in [SkeletonEffect::Pulse, SkeletonEffect::Shimmer] {
        for (reduce, asks) in [(false, true), (true, false)] {
            let cx = harness(cx, move || {
                Skeleton::new("bone").effect(effect).into_any_element()
            });
            cx.update(|_, cx| cx.set_reduce_motion(reduce));
            frames_asked(cx);
            assert_eq!(frames_asked(cx) > 0, asks, "{effect:?}, reduced {reduce}");
        }
    }
}

/// The styling contract: (a) root style, (b) a bone part style, (c) the busy state's style (a skeleton is always
/// busy), (d) a slower cycle leaves the shimmer band further back.
#[gpui::test]
fn root_part_and_motion_overrides_take_effect(cx: &mut TestAppContext) {
    let cx = harness(cx, || {
        Skeleton::new("styled")
            .w(px(100.))
            .part(SkeletonPart::Bone, |s| s.h(px(20.)))
            .part_state(SkeletonPart::Bone, State::Busy, |s| s.min_h(px(24.)))
            .into_any_element()
    });
    let bone = bounds(cx, "skeleton-bone-0");
    assert_eq!(bone.size.width, px(100.), "root style");
    assert_eq!(bone.size.height, px(24.), "part, then busy state");

    let mut lefts = Vec::new();
    for period in [Duration::from_millis(1000), Duration::from_secs(10)] {
        let cx = harness(cx, move || {
            Skeleton::new("sweep")
                .effect(SkeletonEffect::Shimmer)
                .motion(move |m| m.cycle(period, Linear))
                .into_any_element()
        });
        for _ in 0..30 {
            frames_asked(cx);
        }
        lefts.push(bounds(cx, "skeleton-highlight-0").left());
    }
    assert!(
        lefts[1] < lefts[0],
        "a slower sweep is further back: {lefts:?}"
    );
}
