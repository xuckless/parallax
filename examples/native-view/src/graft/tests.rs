//! The grafted page through GPUI's test platform playing the screen reader (patch 0073): its tree reaches the
//! adapter after the window's, at its view's place, and activating its button signs in.

use std::ptr::NonNull;

use parallax::gpui::{
    Context, IntoElement, NativeView, ParentElement as _, Render, Styled as _, Window,
    accesskit::{Action, ActionRequest, Rect, Role, TreeId, TreeUpdate},
    div, px,
};
use parallax::gpui::{TestAppContext, VisualTestContext};

use super::{BUTTON, Graft, LINK};

struct Host {
    view: NativeView,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .pt(px(10.))
            .child(div().w(px(200.)).h(px(100.)).child(self.view.clone()))
    }
}

/// The updates sent so far that are the page's (any tree but the window's).
fn pages(cx: &mut VisualTestContext) -> Vec<TreeUpdate> {
    cx.a11y_tree_updates()
        .into_iter()
        .filter(|update| update.tree_id != TreeId::ROOT)
        .collect()
}

/// The label of node `id` in `update`.
fn label(update: &TreeUpdate, id: parallax::gpui::accesskit::NodeId) -> Option<String> {
    let (_, node) = update.nodes.iter().find(|(node_id, _)| *node_id == id)?;
    node.label().map(str::to_string)
}

#[parallax::gpui::test]
fn the_page_is_grafted_where_its_view_shows(cx: &mut TestAppContext) {
    let (host, ref mut cx) = cx.add_window_view(|window, cx| Host {
        // SAFETY: The test platform never reads the view it is given.
        view: unsafe { NativeView::new(NonNull::dangling(), window, cx) }
            .expect("the test platform attaches native views"),
    });
    let graft = cx.update(|_, cx| Graft::new(&host.read(cx).view));
    cx.simulate_a11y_activation();
    cx.run_until_parked_with_frame();
    // The view showed in the first frame; its place grafts the page.
    let bounds = cx
        .update(|window, cx| host.read(cx).view.bounds(window))
        .expect("the view was painted");
    cx.update(|window, cx| graft.place(bounds, window, cx));
    cx.run_until_parked_with_frame();

    let page = pages(cx).pop().expect("the page went to the adapter");
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    let (_, document) = &page.nodes[0];
    assert_eq!(
        (document.role(), document.bounds()),
        (
            Role::Document,
            Some(Rect::new(0.0, 10.0 * scale, 200.0 * scale, 110.0 * scale))
        ),
        "the document covers the view, in physical pixels"
    );
    let roles: Vec<Role> = page.nodes.iter().map(|(_, node)| node.role()).collect();
    assert_eq!(
        roles,
        [Role::Document, Role::Heading, Role::Link, Role::Button],
        "a heading, a link and a button, in reading order"
    );
    let window_tree = cx
        .a11y_tree_updates()
        .into_iter()
        .rfind(|update| update.tree_id == TreeId::ROOT)
        .expect("the window's tree");
    let placeholder = window_tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Example page"))
        .map(|(_, node)| node.tree_id());
    assert_eq!(
        placeholder,
        Some(Some(page.tree_id)),
        "the view's placeholder is the graft node"
    );

    // Placing it again where it is sends nothing.
    let sent = pages(cx).len();
    cx.update(|window, cx| graft.place(bounds, window, cx));
    cx.run_until_parked_with_frame();
    assert_eq!(pages(cx).len(), sent, "an unmoved page is not sent again");

    let click = |target_node| ActionRequest {
        action: Action::Click,
        target_tree: page.tree_id,
        target_node,
        data: None,
    };
    cx.simulate_a11y_action(click(LINK));
    cx.run_until_parked_with_frame();
    assert_eq!(pages(cx).len(), sent, "the link only logs");
    cx.simulate_a11y_action(click(BUTTON));
    cx.run_until_parked_with_frame();
    let signed_in = pages(cx).pop().expect("the page went again");
    assert_eq!(
        label(&signed_in, BUTTON).as_deref(),
        Some("Signed in"),
        "the button signed in"
    );
}
