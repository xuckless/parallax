//! gpui-kit's avatar tests as rows (initials, the group's limit), and the avatar's accessibility and styling.

use gpui::{
    Context, Render, TestAppContext, VisualTestContext,
    accesskit::{Node, Role as A11yRole},
    px,
};

use super::*;
use crate::test_support::{init_with_theme, redraw_with_sheet};

/// gpui-kit's `test_avatar_text_initials`, plus the edge cases: (name, initials).
#[test]
fn initials_take_two_words_or_two_letters() {
    let rows = [
        ("Jason Lee", "JL"),
        ("Foo Bar Dar", "FB"),
        ("huacnlee", "HU"),
        ("  Ada   Lovelace ", "AL"),
        ("é", "É"),
        ("", ""),
    ];
    for (name, expected) in rows {
        assert_eq!(initials(name), expected, "{name:?}");
    }
}

/// gpui-kit's group `limit` (3 by default): (avatars, limit) → (shown, "+N").
#[test]
fn a_group_shows_its_limit_and_counts_the_rest() {
    let rows = [
        (4, 3, (3, 1)),
        (3, 3, (3, 0)),
        (0, 3, (0, 0)),
        (10, 5, (5, 5)),
    ];
    for (count, limit, expected) in rows {
        assert_eq!(
            group_split(count, limit),
            expected,
            "{count} avatars, limit {limit}"
        );
    }
}

type Build = fn(Avatar) -> Avatar;

struct Harness {
    build: Build,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child((self.build)(
                Avatar::new()
                    .id("jason")
                    .name("Jason Lee")
                    .status(AvatarStatus::Online),
            ))
            .child(Avatar::new().id("anonymous"))
            .child(
                AvatarGroup::new("team")
                    .accessibility_label("Team")
                    .size(AvatarSize::Small)
                    .children(
                        ["Ada", "Bob", "Cy", "Dee", "Eve"].map(|name| Avatar::new().name(name)),
                    ),
            )
    }
}

fn open(cx: &mut TestAppContext, build: Build) -> VisualTestContext {
    cx.update(init_with_theme);
    let (_, mut cx) = cx.add_window_view(move |_, _| Harness { build });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn live(cx: &mut VisualTestContext) -> Vec<Node> {
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    update.nodes.into_iter().map(|(_, node)| node).collect()
}

/// Screen readers: an avatar is an image named by its name and status; one with no name is decorative; a group is
/// a named group of its shown avatars and the "+N".
#[gpui::test]
fn names_and_groups_reach_screen_readers(cx: &mut TestAppContext) {
    let cx = &mut open(cx, |avatar| avatar);
    let nodes = live(cx);
    let image = |label: &str| {
        nodes
            .iter()
            .find(|node| node.label() == Some(label))
            .map(|node| node.role())
    };
    let rows = [
        ("Jason Lee, online", Some(A11yRole::Image)),
        ("Ada", Some(A11yRole::Image)),
        ("Cy", Some(A11yRole::Image)),
        ("Dee", None),
        ("2 more", Some(A11yRole::Image)),
        ("Team", Some(A11yRole::Group)),
    ];
    for (label, role) in rows {
        assert_eq!(image(label), role, "{label}");
    }
    let images = nodes
        .iter()
        .filter(|node| node.role() == A11yRole::Image)
        .count();
    assert_eq!(
        images, 5,
        "Jason, three of the team and +2; the nameless avatar is hidden"
    );
}

/// The styling contract: a root style and a part style set the avatar's size (an avatar sets no state of its own).
#[gpui::test]
fn root_and_part_styles_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 3] = [
        ("the theme's medium size", |avatar| avatar, 32.),
        (
            "root style",
            |avatar| avatar.size(AvatarSize::Custom(px(60.))),
            60.,
        ),
        (
            "part style",
            |avatar| avatar.part(AvatarPart::Root, |s| s.size(px(44.))),
            44.,
        ),
    ];
    for (name, build, diameter) in rows {
        let cx = &mut open(cx, build);
        let scale = cx.update(|window, _| window.scale_factor()) as f64;
        let width = live(cx)
            .into_iter()
            .find(|node| node.label() == Some("Jason Lee, online"))
            .and_then(|node| node.bounds())
            .map(|bounds| ((bounds.x1 - bounds.x0) / scale) as f32);
        assert_eq!(width, Some(diameter), "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.avatar` takes effect, and the app's own row
/// beats it. (name, build, diameter)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |avatar| avatar, 40.),
        (
            "the app's row beats it",
            |avatar| avatar.part(AvatarPart::Root, |s| s.size(px(44.))),
            44.,
        ),
    ];
    for (name, build, diameter) in rows {
        let cx = &mut open(cx, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            avatar: s.avatar.part(AvatarPart::Root, |s| s.size(px(40.))),
            ..s
        });
        let scale = cx.update(|window, _| window.scale_factor()) as f64;
        let width = live(cx)
            .into_iter()
            .find(|node| node.label() == Some("Jason Lee, online"))
            .and_then(|node| node.bounds())
            .map(|bounds| ((bounds.x1 - bounds.x0) / scale) as f32);
        assert_eq!(width, Some(diameter), "{name}");
    }
}
