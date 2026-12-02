//! A keyed host for entering and exiting children (Reanimated's `entering`/`exiting` layout animations, framer's
//! `AnimatePresence`). Written for Parallax: GPUI elements live for one frame, so the host keeps each child's
//! builder, and when the app stops listing a key it keeps building that child, under its exiting chain, until the
//! chain completes. Entering plays when a key first appears (also on the host's first frame), and again when it comes
//! back while exiting. Each chain is an [`Animate`], so reduce motion, idle frames and timing are the chain's.

use std::{cell::Cell, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Window,
};

use super::{AnimateExt, Chain, Controlled, Effects};
use crate::motion::ReduceMotion;

/// Builds a child each frame it is shown.
pub type Builder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Hosts keyed children in `container`, playing `entering` as a key appears and `exiting` as it goes:
///
/// ```ignore
/// Presence::new("toasts", div().flex().flex_col())
///     .entering(FadeInDown.springify())
///     .exiting(FadeOutUp)
///     .children(toasts.iter().map(|t| (t.id, toast_builder(t))))
/// ```
pub struct Presence {
    id: ElementId,
    container: Option<Div>,
    entering: Option<Effects>,
    exiting: Option<Effects>,
    children: Vec<(ElementId, Builder)>,
    reduce_motion: ReduceMotion,
}

impl Presence {
    /// A host keyed by `id`, laying its children out in `container`.
    pub fn new(id: impl Into<ElementId>, container: Div) -> Self {
        Presence {
            id: id.into(),
            container: Some(container),
            entering: None,
            exiting: None,
            children: Vec::new(),
            reduce_motion: ReduceMotion::System,
        }
    }

    /// The chain a child plays as it appears (a preset, or any [`Effects`]).
    pub fn entering(mut self, entering: impl Into<Effects>) -> Self {
        self.entering = Some(entering.into());
        self
    }

    /// The chain a child plays as it goes; without one, a child goes at once.
    pub fn exiting(mut self, exiting: impl Into<Effects>) -> Self {
        self.exiting = Some(exiting.into());
        self
    }

    /// A child under `key`, built by `build` each frame it is shown (and while it exits).
    pub fn child(
        mut self,
        key: impl Into<ElementId>,
        build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.children.push((key.into(), Rc::new(build)));
        self
    }

    /// Children under their keys.
    pub fn children(mut self, children: impl IntoIterator<Item = (ElementId, Builder)>) -> Self {
        self.children.extend(children);
        self
    }

    /// How the chains answer the OS reduce-motion setting (default: follow it).
    pub fn reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }
}

/// Where a child is in its life. `generation` counts its comings back, so each entering and exiting chain gets a
/// new element id and plays from its start.
#[derive(Clone, Debug)]
pub(super) enum Life {
    /// Listed by the app.
    Present { generation: u32 },
    /// No longer listed; drawn until its exiting chain sets `done`.
    Exiting {
        generation: u32,
        done: Rc<Cell<bool>>,
    },
}

/// A hosted child.
#[derive(Clone)]
pub(super) struct Item {
    pub key: ElementId,
    pub build: Builder,
    pub life: Life,
}

/// The children for this frame: the app's, in its order, then each child that left kept after the child it followed
/// before; finished exits dropped. `exits` is whether there is an exiting chain (without one, a child goes at once).
pub(super) fn merge(
    previous: Vec<Item>,
    next: Vec<(ElementId, Builder)>,
    exits: bool,
) -> Vec<Item> {
    let mut items: Vec<Item> = next
        .into_iter()
        .map(|(key, build)| {
            let life = match previous
                .iter()
                .find(|item| item.key == key)
                .map(|i| &i.life)
            {
                None => Life::Present { generation: 0 },
                Some(Life::Present { generation }) => Life::Present {
                    generation: *generation,
                },
                Some(Life::Exiting { generation, .. }) => Life::Present {
                    generation: generation + 1,
                },
            };
            Item { key, build, life }
        })
        .collect();
    let mut after: Option<ElementId> = None;
    for item in previous {
        if items.iter().any(|kept| kept.key == item.key) {
            after = Some(item.key);
            continue;
        }
        let life = match item.life {
            Life::Present { generation } if exits => Life::Exiting {
                generation,
                done: Rc::new(Cell::new(false)),
            },
            Life::Exiting { generation, done } if !done.get() => Life::Exiting { generation, done },
            Life::Present { .. } | Life::Exiting { .. } => continue,
        };
        let at = after
            .as_ref()
            .and_then(|key| items.iter().position(|kept| kept.key == *key))
            .map_or(0, |index| index + 1);
        after = Some(item.key.clone());
        items.insert(at, Item { life, ..item });
    }
    items
}

impl Presence {
    /// Builds one child for this frame, under its chain.
    fn build(&self, item: &Item, window: &mut Window, cx: &mut App) -> AnyElement {
        let child = (item.build)(window, cx);
        let id = |phase: &str, generation: u32| {
            ElementId::NamedChild(
                Arc::new(item.key.clone()),
                format!("{phase}{generation}").into(),
            )
        };
        match (&item.life, &self.entering, &self.exiting) {
            (Life::Present { generation }, Some(entering), _) => child
                .animate(id("in", *generation))
                .add_effects(entering.clone())
                .reduce_motion(self.reduce_motion)
                .into_any_element(),
            (Life::Present { .. }, None, _) => child,
            (Life::Exiting { generation, done }, _, Some(exiting)) => {
                let done = done.clone();
                child
                    .animate(id("out", *generation))
                    .add_effects(exiting.clone())
                    .reduce_motion(self.reduce_motion)
                    .on_complete(move |_, window, _| {
                        done.set(true);
                        // The host drops the child on the next frame.
                        window.request_animation_frame();
                    })
                    .into_any_element()
            }
            // `merge` keeps no exiting child without an exiting chain.
            (Life::Exiting { .. }, _, None) => child,
        }
    }
}

impl Element for Presence {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI calls request_layout once per element, with a global id when id() is Some"
    )]
    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let next = std::mem::take(&mut self.children);
        let exits = self.exiting.is_some();
        let items = window.with_element_state(
            global_id.expect("Presence has an id"),
            |previous: Option<Vec<Item>>, _| {
                let items = merge(previous.unwrap_or_default(), next, exits);
                (items.clone(), items)
            },
        );
        let children: Vec<AnyElement> = items
            .iter()
            .map(|item| self.build(item, window, cx))
            .collect();
        let mut container = self
            .container
            .take()
            .expect("request_layout runs once per element")
            .children(children)
            .into_any_element();
        (container.request_layout(window, cx), container)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        container: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        container.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        container: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        container.paint(window, cx);
    }
}
