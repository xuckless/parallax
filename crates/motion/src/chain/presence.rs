//! A keyed host for entering and exiting children (Reanimated's `entering`/`exiting` layout animations, framer's
//! `AnimatePresence`). Written for Parallax: GPUI elements live for one frame, so the host keeps each child's
//! builder, and when the app stops listing a key it keeps building that child, under its exiting chain, until the
//! chain completes. Entering plays when a key first appears (also on the host's first frame), and again when it comes
//! back while exiting. Each chain is an [`Animate`], so idle frames and timing are the chain's; reduce motion is its
//! controller's `MotionKind::Presence` row.

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    sync::Arc,
};

use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Window,
};

use super::{AnimateExt, Chain, Controlled, Effects};
use crate::motion::{MotionKind, ReduceMotion};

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Life {
    /// Listed by the app.
    Present { generation: u32 },
    /// No longer listed; drawn while its exiting chain runs.
    Exiting { generation: u32 },
    /// Its exiting chain completed: dropped on the next frame unless listed again.
    Exited { generation: u32 },
}

impl Life {
    /// The exiting chain of `generation` completed (a child that came back since keeps its life).
    pub(super) fn exit_completed(self, completed: u32) -> Life {
        match self {
            Life::Exiting { generation } if generation == completed => Life::Exited { generation },
            Life::Present { .. } | Life::Exiting { .. } | Life::Exited { .. } => self,
        }
    }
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
/// Each child's (life, listed now) → next life is one arm below.
pub(super) fn merge(
    previous: Vec<Item>,
    next: Vec<(ElementId, Builder)>,
    exits: bool,
) -> Vec<Item> {
    let mut items: Vec<Item> = next
        .into_iter()
        .map(|(key, build)| {
            let life = match previous.iter().find(|item| item.key == key).map(|i| i.life) {
                None => Life::Present { generation: 0 },
                Some(Life::Present { generation }) => Life::Present { generation },
                Some(Life::Exiting { generation } | Life::Exited { generation }) => Life::Present {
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
            Life::Present { generation } if exits => Life::Exiting { generation },
            Life::Present { .. } | Life::Exited { .. } => continue,
            // The exiting chain was taken away mid-exit: nothing would ever finish this exit, so the child goes now.
            Life::Exiting { .. } if !exits => continue,
            Life::Exiting { generation } => Life::Exiting { generation },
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

/// The host's children, shared with their exiting chains' completion callbacks.
type Items = Rc<RefCell<Vec<Item>>>;

impl Presence {
    /// Builds one child for this frame, under its chain; an exiting chain marks its child `Exited` in `host` when it
    /// completes.
    fn build(
        &self,
        item: &Item,
        host: Weak<RefCell<Vec<Item>>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let child = (item.build)(window, cx);
        let id = |phase: &str, generation: u32| {
            ElementId::NamedChild(
                Arc::new(item.key.clone()),
                format!("{phase}{generation}").into(),
            )
        };
        let chain = |child: AnyElement, phase: &str, generation: u32, effects: &Effects| {
            let mut animate = child
                .animate(id(phase, generation))
                .add_effects(effects.clone())
                .reduce_motion(self.reduce_motion);
            animate.controls_mut().kind = MotionKind::Presence;
            animate
        };
        match (item.life, &self.entering, &self.exiting) {
            (Life::Present { generation }, Some(entering), _) => {
                chain(child, "in", generation, entering).into_any_element()
            }
            (Life::Present { .. }, None, _) => child,
            (Life::Exiting { generation }, _, Some(exiting)) => {
                let key = item.key.clone();
                chain(child, "out", generation, exiting)
                    .on_complete(move |_, window, _| {
                        if let Some(host) = host.upgrade() {
                            for item in host.borrow_mut().iter_mut().filter(|item| item.key == key)
                            {
                                item.life = item.life.exit_completed(generation);
                            }
                        }
                        // The host drops the child on the next frame.
                        window.request_animation_frame();
                    })
                    .into_any_element()
            }
            // `merge` drops exited children and keeps no exiting child without an exiting chain.
            (Life::Exiting { .. } | Life::Exited { .. }, _, _) => child,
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
        let host = window.with_element_state(
            global_id.expect("Presence has an id"),
            |host: Option<Items>, _| {
                let host = host.unwrap_or_default();
                let merged = merge(host.take(), next, exits);
                *host.borrow_mut() = merged;
                (host.clone(), host)
            },
        );
        let items = host.borrow().clone();
        let children: Vec<AnyElement> = items
            .iter()
            .map(|item| self.build(item, Rc::downgrade(&host), window, cx))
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
