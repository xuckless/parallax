// `SemanticsObject` (its fields, dirty bits, `updateSelf`, `recomputePositionAndSize`, `_clearSemanticElementTransform`)
// is ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! One node of the semantics tree as the DOM holds it: the node's last fields, which of them the latest update changed,
//! its place among its siblings, and its role (which owns the element).

use super::node::SemanticsNodeUpdate;

/// A field of [`SemanticsNodeUpdate`] whose change the roles look at (Flutter's `_*Index` dirty bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Flags,
    Actions,
    ScrollPosition,
    ScrollExtent,
    Rect,
    Label,
    Hint,
    Value,
    IncreasedValue,
    DecreasedValue,
    Tooltip,
    Children,
    HeadingLevel,
    Identifier,
    Owns,
    LinkUrl,
    PlatformView,
    SetPosition,
    Range,
    /// Parallax's: `validation_result`, `controls`, `labelled_by`, `described_by`, `active_descendant`, `has_popup`,
    /// `auto_complete`.
    States,
}

/// Field → how to tell it changed. Add a row with each new [`Field`].
type Changed = fn(&SemanticsNodeUpdate, &SemanticsNodeUpdate) -> bool;
const FIELDS: [(Field, Changed); 20] = [
    (Field::Flags, |a, b| {
        a.flags != b.flags || a.input_type != b.input_type
    }),
    (Field::Actions, |a, b| {
        a.actions != b.actions || a.custom_actions != b.custom_actions
    }),
    (Field::ScrollPosition, |a, b| {
        a.scroll_position != b.scroll_position
    }),
    (Field::ScrollExtent, |a, b| {
        a.scroll_extent_min != b.scroll_extent_min || a.scroll_extent_max != b.scroll_extent_max
    }),
    (Field::Rect, |a, b| a.rect != b.rect),
    (Field::Label, |a, b| a.label != b.label),
    (Field::Hint, |a, b| a.hint != b.hint),
    (Field::Value, |a, b| a.value != b.value),
    (Field::IncreasedValue, |a, b| {
        a.increased_value != b.increased_value
    }),
    (Field::DecreasedValue, |a, b| {
        a.decreased_value != b.decreased_value
    }),
    (Field::Tooltip, |a, b| a.tooltip != b.tooltip),
    (Field::Children, |a, b| a.children != b.children),
    (Field::HeadingLevel, |a, b| {
        a.heading_level != b.heading_level || a.role != b.role
    }),
    (Field::Identifier, |a, b| a.identifier != b.identifier),
    (Field::Owns, |a, b| a.owns != b.owns),
    (Field::LinkUrl, |a, b| a.link_url != b.link_url),
    (Field::PlatformView, |a, b| {
        a.platform_view != b.platform_view
    }),
    (Field::SetPosition, |a, b| {
        a.position_in_set != b.position_in_set || a.size_of_set != b.size_of_set
    }),
    (Field::Range, |a, b| {
        a.min_value != b.min_value || a.max_value != b.max_value
    }),
    (Field::States, |a, b| {
        a.validation_result != b.validation_result
            || a.controls != b.controls
            || a.labelled_by != b.labelled_by
            || a.described_by != b.described_by
            || a.active_descendant != b.active_descendant
            || a.has_popup != b.has_popup
            || a.auto_complete != b.auto_complete
    }),
];

/// The fields the latest update changed. A new object has every field dirty (Flutter's `_dirtyFields = -1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dirty(u32);

impl Dirty {
    pub const ALL: Dirty = Dirty(u32::MAX);

    fn bit(field: Field) -> u32 {
        1 << field as u32
    }

    pub fn is(self, field: Field) -> bool {
        self.0 & Self::bit(field) != 0
    }

    /// The fields that differ between `old` and `new`.
    pub fn between(old: &SemanticsNodeUpdate, new: &SemanticsNodeUpdate) -> Dirty {
        Dirty(
            FIELDS
                .iter()
                .filter(|(_, changed)| changed(old, new))
                .fold(0, |bits, (field, _)| bits | Self::bit(*field)),
        )
    }
}

/// The adjustments a node's position takes from its parent: the parent's own offset, and a scrollable parent's
/// scroll offset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Adjustment {
    pub horizontal: f64,
    pub vertical: f64,
}

/// `recomputePositionAndSize`'s placement of an element: its size, and the transform that puts it at its rect in its
/// parent's element (`None`: the cleared transform, `_clearSemanticElementTransform`).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub width: String,
    pub height: String,
    pub transform: Option<String>,
}

/// The pure part of `recomputePositionAndSize`: GPUI's nodes carry no transforms, so the effective transform is the
/// translation to the rect's offset plus the parent's adjustment, as `matrix(1, 0, 0, 1, x, y)`
/// (`matrix4ToCssTransform` of a translation).
pub fn placement(node: &SemanticsNodeUpdate, from_parent: Adjustment) -> Placement {
    let rect = node.rect;
    let left = rect.left + from_parent.horizontal;
    let top = rect.top + from_parent.vertical;
    Placement {
        width: format!("{}px", rect.width()),
        height: format!("{}px", rect.height()),
        transform: (left != 0.0 || top != 0.0)
            .then(|| format!("matrix(1, 0, 0, 1, {left}, {top})")),
    }
}

/// `recomputeChildrenAdjustment`'s adjustment for each child: compensates for the parent's rect and passes down
/// the scroll adjustments.
pub fn children_adjustment(node: &SemanticsNodeUpdate, scroll: Adjustment) -> Adjustment {
    Adjustment {
        horizontal: -node.rect.left + scroll.horizontal,
        vertical: -node.rect.top + scroll.vertical,
    }
}

#[cfg(target_family = "wasm")]
pub use self::dom::SemanticsObject;

#[cfg(target_family = "wasm")]
mod dom {
    use super::{Adjustment, Dirty, Placement, placement};
    use crate::semantics::dom::{remove_style, set_style};
    use crate::semantics::node::SemanticsNodeUpdate;
    use crate::semantics::roles::SemanticRole;
    use gpui::accesskit::NodeId;

    /// Instantiation of a framework-side semantics node in the DOM.
    ///
    /// Instances of this class are retained from frame to frame. Each instance is permanently attached to an id and a
    /// DOM element used to convey semantics information to the browser.
    pub struct SemanticsObject {
        pub id: NodeId,
        pub node: SemanticsNodeUpdate,
        pub dirty: Dirty,
        pub parent: Option<NodeId>,
        /// The order children are currently rendered in.
        pub current_children_in_render_order: Vec<NodeId>,
        /// Role-specific adjustment of the children's position: a scrollable's `scrollTop` / `scrollLeft`.
        pub scroll_adjustment: Adjustment,
        pub adjustment_from_parent: Adjustment,
        pub role: Option<SemanticRole>,
    }

    impl SemanticsObject {
        pub fn new(id: NodeId) -> Self {
            Self {
                id,
                node: SemanticsNodeUpdate {
                    id,
                    ..Default::default()
                },
                dirty: Dirty::ALL,
                parent: None,
                current_children_in_render_order: Vec::new(),
                scroll_adjustment: Adjustment::default(),
                adjustment_from_parent: Adjustment::default(),
                role: None,
            }
        }

        /// `updateSelf`'s field half: takes the update's values and marks the changed fields dirty (all of them on
        /// the first update).
        pub fn update_fields(&mut self, update: SemanticsNodeUpdate) {
            if self.dirty != Dirty::ALL {
                self.dirty = Dirty::between(&self.node, &update);
            }
            self.node = update;
        }

        pub fn element(&self) -> Option<&web_sys::HtmlElement> {
            self.role.as_ref().map(|role| &role.element)
        }

        /// Computes the size and position of the element.
        pub fn recompute_position_and_size(&self, is_mac_or_ios: bool) {
            let Some(element) = self.element() else {
                return;
            };
            let Placement {
                width,
                height,
                transform,
            } = placement(&self.node, self.adjustment_from_parent);
            set_style(element, "width", &width);
            set_style(element, "height", &height);
            match transform {
                Some(transform) => {
                    set_style(element, "transform-origin", "0 0 0");
                    set_style(element, "transform", &transform);
                }
                None => clear_semantic_element_transform(element, is_mac_or_ios),
            }
        }
    }

    /// Clears the transform on a semantic element as if an identity transform is applied.
    ///
    /// On macOS and iOS, VoiceOver requires `left=0; top=0` value to correctly handle traversal order.
    ///
    /// See <https://github.com/flutter/flutter/issues/73347>.
    fn clear_semantic_element_transform(element: &web_sys::HtmlElement, is_mac_or_ios: bool) {
        remove_style(element, "transform-origin");
        remove_style(element, "transform");
        match is_mac_or_ios {
            true => {
                set_style(element, "top", "0px");
                set_style(element, "left", "0px");
            }
            false => {
                remove_style(element, "top");
                remove_style(element, "left");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantics::node::Rect;

    fn at(left: f64, top: f64, right: f64, bottom: f64) -> SemanticsNodeUpdate {
        SemanticsNodeUpdate {
            rect: Rect {
                left,
                top,
                right,
                bottom,
            },
            ..Default::default()
        }
    }

    /// Flutter's `container` group: (name, parent rect, child rect, parent transform, child transform).
    #[test]
    fn children_are_placed_in_their_parents() {
        type Row = (
            &'static str,
            SemanticsNodeUpdate,
            SemanticsNodeUpdate,
            Option<&'static str>,
            Option<&'static str>,
        );
        let rows: [Row; 3] = [
            (
                "child node has no transform when there is no rect offset",
                at(0., 0., 20., 20.),
                at(0., 0., 20., 20.),
                None,
                None,
            ),
            (
                "child node transform compensates for parent rect offset",
                at(10., 10., 20., 20.),
                at(0., 0., 5., 5.),
                Some("matrix(1, 0, 0, 1, 10, 10)"),
                Some("matrix(1, 0, 0, 1, -10, -10)"),
            ),
            (
                "child node transform compensates for parent rect offset when parent rect changed",
                at(33., 33., 20., 20.),
                at(0., 0., 5., 5.),
                Some("matrix(1, 0, 0, 1, 33, 33)"),
                Some("matrix(1, 0, 0, 1, -33, -33)"),
            ),
        ];
        for (name, parent, child, parent_transform, child_transform) in rows {
            let parent_placement = placement(&parent, Adjustment::default());
            let child_placement =
                placement(&child, children_adjustment(&parent, Adjustment::default()));
            assert_eq!(
                parent_placement.transform.as_deref(),
                parent_transform,
                "{name}: parent"
            );
            assert_eq!(
                child_placement.transform.as_deref(),
                child_transform,
                "{name}: child"
            );
        }
    }

    #[test]
    fn dirty_fields_are_the_changed_ones() {
        let old = at(0., 0., 10., 10.);
        let new = SemanticsNodeUpdate {
            label: "Hello".into(),
            ..at(0., 0., 10., 20.)
        };
        let dirty = Dirty::between(&old, &new);
        assert!(dirty.is(Field::Label) && dirty.is(Field::Rect));
        assert!(!dirty.is(Field::Flags) && !dirty.is(Field::Value));
        assert_eq!(Dirty::between(&new, &new), Dirty::default());
    }

    #[test]
    fn every_field_has_one_row() {
        for (field, _) in FIELDS {
            assert_eq!(
                FIELDS.iter().filter(|(f, _)| *f == field).count(),
                1,
                "{field:?}"
            );
        }
    }
}
