//! The semantics tree of a window: what GPUI told the platform's accessibility last, with every box in window
//! coordinates and what of it shows.

use std::collections::HashMap;

use gpui::accesskit::{self, Affine, NodeId, Toggled, TreeId, TreeUpdate};
use gpui::{App, Bounds, Window, point, px, size};
use parallax_widgets::dev::SemanticsRow;

use crate::protocol::{Failure, Node, Rect};

/// The window's tree.
pub(super) fn window_tree(window: &Window, cx: &App) -> Result<Node, Failure> {
    let trees = trees(window, cx)?;
    let root = trees
        .iter()
        .find(|tree| tree.tree_id == TreeId::ROOT)
        .and_then(|tree| Some((tree, tree.tree.as_ref()?.root)));
    let Some((tree, root)) = root else {
        return Err(not_available("the window has drawn no frame yet"));
    };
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
    reader
        .read(TreeId::ROOT, root, Affine::IDENTITY, Some(shown))
        .ok_or_else(|| not_available("the window has drawn no frame yet"))
}

/// The window's tree as the dev overlay lists it (`dev::Reads`).
pub(super) fn rows(window: &Window, cx: &App) -> Result<Vec<SemanticsRow>, String> {
    let root = window_tree(window, cx).map_err(|error| error.to_string())?;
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

fn not_available(reason: &str) -> Failure {
    Failure::NotAvailable {
        what: "the semantics tree".into(),
        reason: reason.into(),
    }
}

/// The last trees GPUI built: the window's own, and on the web those its native views graft in.
#[cfg(target_family = "wasm")]
fn trees(window: &Window, cx: &App) -> Result<Vec<TreeUpdate>, Failure> {
    let id = window.window_handle().window_id().as_u64();
    let trees = cx
        .try_global::<parallax_web::Semantics>()
        .map(|semantics| semantics.last_trees(id))
        .unwrap_or_default();
    match trees.is_empty() {
        true => Err(not_available("the window has drawn no frame yet")),
        false => Ok(trees),
    }
}

/// The last tree GPUI built: the window's own. It builds one only while assistive technology reads it, and GPUI has no
/// public way to ask for it: parallax-ios and parallax-android ask as the window opens (their `inspect` features), a
/// desktop needs a screen reader or the like (docs/cli-inspect.md#desktop).
#[cfg(not(target_family = "wasm"))]
fn trees(window: &Window, _cx: &App) -> Result<Vec<TreeUpdate>, Failure> {
    if !window.is_a11y_active() {
        return Err(not_available(
            "GPUI builds it only while accessibility is on in the system: start a screen reader, or on Linux set \
             org.a11y.Status IsEnabled; a point (`120,48`) works without",
        ));
    }
    window
        .last_a11y_tree_update()
        .map(|tree| vec![tree.clone()])
        .ok_or_else(|| not_available("the window has drawn no frame yet"))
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
            // place in the source is no name.
            let (_, name) = node["element_id"].as_str()?.rsplit_once("Name(\"")?;
            Some((id, name.strip_suffix("\")")?.to_owned()))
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
