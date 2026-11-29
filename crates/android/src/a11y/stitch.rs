//! Native views stitched into the accessibility tree, after Flutter's hybrid composition
//! (`AccessibilityBridge.createAccessibilityNodeInfo`, `updateSemantics`, `removeSemanticsNode` @ 3.50.1): a
//! placeholder node GPUI's tree has for a native view's real Android `View` is that `View` in the node infos
//! (`addChild(View)`), so TalkBack reads the View's own tree in reading order. Parallax's glue, pure: the JNI half is
//! in native_view.rs. How it fits together: docs/android-a11y.md#native-views.

use accesskit::{NodeId, TreeId};
use accesskit_consumer::Node;

/// `View.IMPORTANT_FOR_ACCESSIBILITY_*`: whether a native View is read. Discriminants are Android's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Importance {
    /// `AUTO`: its placeholder is in the tree, so the View is read there.
    Auto = 0,
    /// `NO_HIDE_DESCENDANTS`: not in the tree (as attached, or its placeholder went): the View and everything in
    /// it are hidden, and Android clears an accessibility focus inside it.
    NoHideDescendants = 4,
}

/// The placeholders GPUI's last tree update has for Views, by the View's handle in Java's `NativeViews`. A grafted
/// placeholder is not here: its content is the graft (`NativeView::set_accessibility_tree`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stitched(Vec<(NodeId, i32)>);

impl Stitched {
    /// From `PlatformWindow::a11y_native_views`: `(placeholder, handle, grafted)` per native view that has a View.
    pub(crate) fn of(nodes: impl IntoIterator<Item = (NodeId, i32, bool)>) -> Self {
        Self(
            nodes
                .into_iter()
                .filter(|(_, _, grafted)| !grafted)
                .map(|(node, handle, _)| (node, handle))
                .collect(),
        )
    }

    /// The handle of the View `node` stands for: a placeholder of the window's own tree (not a grafted tree's node).
    pub(crate) fn view_at(&self, node: &Node) -> Option<i32> {
        let (id, tree) = node.locate();
        self.0
            .iter()
            .find(|(placeholder, _)| tree == TreeId::ROOT && *placeholder == id)
            .map(|(_, handle)| *handle)
    }

    /// The Views whose importance changes from this update to `next`: a View whose placeholder came becomes
    /// important (Flutter's `updateSemantics`: "explicitly mark it as important"), one whose placeholder went is
    /// hidden with its descendants (`removeSemanticsNode`).
    pub(crate) fn importance_changes(&self, next: &Self) -> Vec<(i32, Importance)> {
        let has = |stitched: &Self, handle: i32| stitched.0.iter().any(|(_, h)| *h == handle);
        let came = next.0.iter().filter(|(_, handle)| !has(self, *handle));
        let went = self.0.iter().filter(|(_, handle)| !has(next, *handle));
        came.map(|(_, handle)| (*handle, Importance::Auto))
            .chain(went.map(|(_, handle)| (*handle, Importance::NoHideDescendants)))
            .collect()
    }
}
