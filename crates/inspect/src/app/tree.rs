//! The semantics tree of a window: what GPUI told the platform's accessibility last, with every box in window
//! coordinates and what of it shows.

use std::collections::HashMap;

use gpui::accesskit::{self, Affine, NodeId, Toggled, TreeId, TreeUpdate};
use gpui::{AnyWindowHandle, AsyncApp, Bounds, Window, point, px, size};
use parallax_widgets::dev::SemanticsRow;

use super::answer::with_window;
use super::frames::{POLL, SETTLE};
use crate::protocol::{Failure, Node, Rect};

/// The window's tree. The first call has GPUI build it, in this frame and all after it, whether or not a screen reader runs.
pub(super) async fn window_tree(
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Result<Node, Failure> {
    let clock = cx.background_executor().clone();
    let start = clock.now();
    loop {
        let tree = with_window(window, cx, |window, _| {
            if !window.is_a11y_active() {
                window.keep_a11y_tree(true);
            }
            last_tree(window)
        })?;
        match tree {
            Some(tree) => return Ok(tree),
            None if clock.now().saturating_duration_since(start) < SETTLE => {
                clock.timer(POLL).await;
            }
            None => {
                return Err(Failure::NotAvailable {
                    what: "the semantics tree".into(),
                    reason: "the window draws no frames: it is hidden or covered".into(),
                });
            }
        }
    }
}

/// The last frame's tree, with those of native views in it; `None` until a frame was drawn that built one.
fn last_tree(window: &Window) -> Option<Node> {
    let trees = window.a11y_tree_updates();
    let tree = trees.iter().find(|tree| tree.tree_id == TreeId::ROOT)?;
    let root = tree.tree.as_ref()?.root;
    let size = window.viewport_size();
    let reader = Reader {
        trees: trees
            .iter()
            .map(|tree| (tree.tree_id, Tree::new(tree)))
            .collect(),
        element_ids: element_ids(window),
        focus: tree.focus,
        scale: window.scale_factor(),
    };
    let shown = Rect {
        x: 0.,
        y: 0.,
        width: size.width.into(),
        height: size.height.into(),
    };
    reader.read(TreeId::ROOT, root, Affine::IDENTITY, Some(shown))
}

/// The window's tree as the dev overlay lists it (`dev::Reads`). Called while a frame is drawn, it reads the frame before.
pub(super) fn rows(window: &mut Window) -> Result<Vec<SemanticsRow>, String> {
    let Some(root) = last_tree(window) else {
        match window.is_a11y_active() {
            // This frame builds the first one: once more to show it.
            true => window.on_next_frame(|window, _| window.refresh()),
            false => window.keep_a11y_tree(true),
        }
        return Err("The semantics tree comes with the next frame".into());
    };
    let mut rows = Vec::new();
    push_rows(&root, 0, &mut rows);
    Ok(rows)
}

fn push_rows(node: &Node, depth: usize, rows: &mut Vec<SemanticsRow>) {
    let said = node.label.as_ref().or(node.value.as_ref());
    let state = (!node.state.is_empty()).then(|| node.state.join(", "));
    rows.push(SemanticsRow {
        depth,
        text: [
            Some(node.role.clone()),
            said.map(|text| format!("\"{text}\"")),
            node.id.as_ref().map(|id| format!("#{id}")),
            state,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" "),
        bounds: node
            .visible
            .map(|r| Bounds::new(point(px(r.x), px(r.y)), size(px(r.width), px(r.height)))),
    });
    for child in &node.children {
        push_rows(child, depth + 1, rows);
    }
}

/// Each node's element id, which AccessKit's nodes do not have; debug builds keep it with the tree.
fn element_ids(window: &Window) -> HashMap<u64, String> {
    let dump = window
        .debug_a11y_tree_json()
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
    let nodes = dump.as_ref().and_then(|dump| dump["nodes"].as_object());
    nodes
        .into_iter()
        .flat_map(|nodes| nodes.values())
        .filter_map(|node| {
            let id = node["accesskit_id"].as_str()?.parse().ok()?;
            // The whole path, each part as `ElementId`'s `Debug`; an app names the last part. One made of a number or a
            // place in the source is no name. A child's, `NamedChild(Name("split"), "handle")`, reads `split-handle`, as
            // `ElementId` displays it.
            let (_, name) = node["element_id"].as_str()?.rsplit_once("Name(\"")?;
            let name = name.trim_end_matches(')').strip_suffix('"')?;
            Some((id, name.replace("\"), \"", "-")))
        })
        .collect()
}

struct Tree<'a> {
    root: Option<NodeId>,
    nodes: HashMap<NodeId, &'a accesskit::Node>,
}

impl<'a> Tree<'a> {
    fn new(update: &'a TreeUpdate) -> Self {
        Self {
            root: update.tree.as_ref().map(|tree| tree.root),
            nodes: update.nodes.iter().map(|(id, node)| (*id, node)).collect(),
        }
    }
}

/// Whether a node is so.
type Is = fn(&accesskit::Node) -> bool;

/// `Is` → what its `state` says. To tell more: a row.
const STATES: [(&str, Is); 11] = [
    ("disabled", |node| node.is_disabled()),
    ("hidden", |node| node.is_hidden()),
    ("selected", |node| node.is_selected() == Some(true)),
    ("expanded", |node| node.is_expanded() == Some(true)),
    ("collapsed", |node| node.is_expanded() == Some(false)),
    ("checked", |node| node.toggled() == Some(Toggled::True)),
    ("unchecked", |node| node.toggled() == Some(Toggled::False)),
    ("mixed", |node| node.toggled() == Some(Toggled::Mixed)),
    ("modal", |node| node.is_modal()),
    ("busy", |node| node.is_busy()),
    ("read_only", |node| node.is_read_only()),
];

struct Reader<'a> {
    trees: HashMap<TreeId, Tree<'a>>,
    element_ids: HashMap<u64, String>,
    focus: NodeId,
    scale: f32,
}

impl Reader<'_> {
    /// Node `id` of `tree` and what is in it. `parent` maps its parent's space to the window's (AccessKit's rule: a
    /// node's box is in its own space); `shown` is what the clips around it leave, `None` for nothing.
    fn read(&self, tree: TreeId, id: NodeId, parent: Affine, shown: Option<Rect>) -> Option<Node> {
        let nodes = self.trees.get(&tree)?;
        let node = nodes.nodes.get(&id)?;
        let transform = node.transform().map_or(parent, |own| parent * *own);
        let bounds = node.bounds().map(|bounds| {
            let device = transform.transform_rect_bbox(bounds);
            let logical = |v: f64| v as f32 / self.scale;
            Rect {
                x: logical(device.x0),
                y: logical(device.y0),
                width: logical(device.width()),
                height: logical(device.height()),
            }
        });
        let visible = bounds
            .zip(shown)
            .and_then(|(bounds, shown)| bounds.intersect(shown));
        let shown_inside = match node.clips_children() {
            true => visible,
            false => shown,
        };
        // A native view's own nodes are another tree, grafted in at its placeholder.
        let graft = node
            .tree_id()
            .and_then(|graft| Some((graft, self.trees.get(&graft)?.root?)));
        let children = node
            .children()
            .iter()
            .map(|child| (tree, *child))
            .chain(graft)
            .filter_map(|(tree, child)| self.read(tree, child, transform, shown_inside))
            .collect();
        let mut state: Vec<String> = STATES
            .iter()
            .filter(|(_, is)| is(node))
            .map(|(name, _)| (*name).to_owned())
            .collect();
        if tree == TreeId::ROOT && id == self.focus {
            state.push("focused".into());
        }
        // A text's lines carry their text's id.
        let element_id = (tree == TreeId::ROOT && node.role() != accesskit::Role::TextRun)
            .then(|| self.element_ids.get(&id.0).cloned())
            .flatten();
        let text = |text: Option<&str>| text.map(str::to_owned);
        Some(Node {
            id: text(node.author_id()).or(element_id),
            role: format!("{:?}", node.role()),
            label: text(node.label()),
            value: text(node.value()).or_else(|| Some(node.numeric_value()?.to_string())),
            placeholder: text(node.placeholder()),
            description: text(node.description()),
            bounds,
            visible,
            actions: (0..)
                .map_while(accesskit::Action::n)
                .filter(|action| node.supports_action(*action))
                .map(|action| format!("{action:?}"))
                .collect(),
            state,
            native_view: node.tree_id().is_some(),
            children,
        })
    }
}
