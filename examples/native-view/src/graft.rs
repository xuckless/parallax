//! The `graft` option (docs/examples-native-view.md#accessibility): the first native view gets a grafted
//! accessibility tree, a small "browser page" (a heading, a link, a button) standing in for what CEF's
//! `CefAccessibilityHandler` would hand over, so every target's screen reader shows a graft. Activating the button
//! signs in, which changes its label: the page's tree is sent again.

use std::{cell::Cell, rc::Rc};

use parallax::gpui::{
    App, Bounds, NativeView, Pixels, Window,
    accesskit::{Action, ActionRequest, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate},
};

const PAGE: NodeId = NodeId(1);
const HEADING: NodeId = NodeId(2);
const LINK: NodeId = NodeId(3);
const BUTTON: NodeId = NodeId(4);

/// A node of the page: what a screen reader reads (its label signed out, then signed in; its link's address), and
/// where (fractions of the view: left, top, right, bottom).
struct PageNode {
    id: NodeId,
    role: Role,
    labels: [&'static str; 2],
    url: Option<&'static str>,
    actions: &'static [Action],
    at: [f64; 4],
}

/// The page under its document node, in reading order. Add a row per node.
const NODES: [PageNode; 3] = [
    PageNode {
        id: HEADING,
        role: Role::Heading,
        labels: ["Welcome to the example page"; 2],
        url: None,
        actions: &[],
        at: [0.1, 0.1, 0.9, 0.3],
    },
    PageNode {
        id: LINK,
        role: Role::Link,
        labels: ["Read the privacy notice"; 2],
        url: Some("https://example.com/privacy"),
        actions: &[Action::Click, Action::Focus],
        at: [0.1, 0.4, 0.9, 0.55],
    },
    PageNode {
        id: BUTTON,
        role: Role::Button,
        labels: ["Sign in", "Signed in"],
        url: None,
        actions: &[Action::Click, Action::Focus],
        at: [0.1, 0.65, 0.6, 0.85],
    },
];

/// What the page shows: before and after its button is activated. The discriminant picks a node's label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    SignedOut = 0,
    SignedIn = 1,
}

/// The page's tree, its nodes placed in `bounds`: the view's, in the window's physical pixels, as GPUI's own nodes.
pub fn page(state: Page, bounds: Rect) -> TreeUpdate {
    let (width, height) = (bounds.x1 - bounds.x0, bounds.y1 - bounds.y0);
    let place = |[x0, y0, x1, y1]: [f64; 4]| {
        Rect::new(
            bounds.x0 + x0 * width,
            bounds.y0 + y0 * height,
            bounds.x0 + x1 * width,
            bounds.y0 + y1 * height,
        )
    };
    let mut document = Node::new(Role::Document);
    document.set_label("Example page");
    document.set_bounds(bounds);
    document.set_children(NODES.iter().map(|node| node.id).collect::<Vec<_>>());
    let mut nodes = vec![(PAGE, document)];
    for row in &NODES {
        let mut node = Node::new(row.role);
        node.set_label(row.labels[state as usize]);
        node.set_bounds(place(row.at));
        for action in row.actions {
            node.add_action(*action);
        }
        if let Some(url) = row.url {
            node.set_url(url);
        }
        nodes.push((row.id, node));
    }
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(PAGE)),
        // GPUI gives the graft its own tree id.
        tree_id: TreeId::ROOT,
        focus: PAGE,
    }
}

/// One view's grafted page: its state and where it was last placed.
pub struct Graft {
    view: NativeView,
    state: Cell<Page>,
    placed: Cell<Option<Rect>>,
}

impl Graft {
    /// Grafts the page onto `view` once it is placed ([`Graft::place`]) and handles its actions: the link logs, the
    /// button signs in.
    pub fn new(view: &NativeView) -> Rc<Self> {
        view.set_accessibility_label("Example page");
        let graft = Rc::new(Self {
            view: view.clone(),
            state: Cell::new(Page::SignedOut),
            placed: Cell::new(None),
        });
        let handler = Rc::downgrade(&graft);
        view.on_accessibility_action(move |request: ActionRequest, _, cx| {
            let Some(graft) = handler.upgrade() else {
                return;
            };
            match (request.target_node, request.action) {
                (BUTTON, Action::Click) => {
                    log::info!("native-view: page: sign in");
                    graft.state.set(Page::SignedIn);
                    graft.send(cx);
                }
                (LINK, Action::Click) => log::info!("native-view: page: privacy notice"),
                (node, action) => log::info!("native-view: page: {action:?} on {node:?}"),
            }
        });
        graft
    }

    /// The view showed at `bounds` (logical, window coordinates) in the frame last drawn: the page follows it.
    pub fn place(&self, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
        let scale = f64::from(window.scale_factor());
        let edge = |value: Pixels| f64::from(f32::from(value)) * scale;
        let rect = Rect::new(
            edge(bounds.left()),
            edge(bounds.top()),
            edge(bounds.right()),
            edge(bounds.bottom()),
        );
        if self.placed.replace(Some(rect)) != Some(rect) {
            self.send(cx);
        }
    }

    fn send(&self, cx: &mut App) {
        if let Some(bounds) = self.placed.get()
            && let Err(error) = self
                .view
                .set_accessibility_tree(Some(page(self.state.get(), bounds)), cx)
        {
            log::error!("native-view: the page's tree was not grafted: {error}");
        }
    }
}

#[cfg(test)]
mod tests;
