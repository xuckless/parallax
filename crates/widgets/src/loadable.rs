// The loads follow longbridge/nsh crates/nsh-core/src/element/resource.rs (`Resource`: the value kept while loading again and
// after a failure, `refetch`, `mutate`, a new load dropping the one before) and crates/nsh-core/src/resource.rs (`Runs`)
// @ 6a5c80aa. Copyright 2026 Longbridge. Apache-2.0, see third_party/nsh/LICENSE-APACHE. The three states are the ones
// Flutter's `AsyncSnapshot` tells apart (packages/flutter/lib/src/widgets/async.dart @ 3.50.1, BSD-3-Clause, see
// third_party/flutter/LICENSE).
//
// Dropped: nsh's reactive graph, tracked source and run numbers (dropping a GPUI task ends its load, so only the latest
// one can answer); Flutter's streams and `ConnectionState`. The widget is Parallax's own.

//! What an app loads: [`Loadable`] is where it is, [`Loader`] the entity that loads it, and [`LoadableView`] shows it,
//! morphing between a spinner, a failure with a retry, and the app's content. See docs/loadable.md.

use std::{pin::Pin, rc::Rc};

use gpui::{
    AnyElement, App, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Task, Window, accesskit::Live, div, prelude::FluentBuilder as _, px,
};
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, Customize, MotionTokens, Spinner, State,
    StateStyle, StyleSheet, StyledExt as _,
    i18n::{Text as Words, text},
    measure::measure,
    toggle_control::ThumbMotion,
};

/// Where something an app loads is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loadable<T, E> {
    /// Nothing to show yet.
    #[default]
    Waiting,
    /// The last load failed.
    Failed(E),
    /// There is a value.
    Ready(T),
}

type Load<T, E> = Rc<dyn Fn(&mut App) -> Pin<Box<dyn Future<Output = Result<T, E>>>>>;

/// Loads a value and holds it as a [`Loadable`]. An entity: views that read it draw again when it changes.
///
/// ```ignore
/// let feed = cx.new(|cx| Loader::new(|cx| cx.background_spawn(fetch_feed()), cx));
/// ```
pub struct Loader<T, E> {
    state: Loadable<T, E>,
    /// The value from before the failure, while the state is `Failed`.
    before_failure: Option<T>,
    load: Load<T, E>,
    /// The load that runs. Dropping it ends it.
    running: Option<Task<()>>,
}

impl<T: 'static, E: 'static> Loader<T, E> {
    /// Loads at once, on GPUI's foreground executor. Work that takes the processor goes to
    /// `cx.background_spawn`, whose task is a future `load` can give back.
    pub fn new<F>(load: impl Fn(&mut App) -> F + 'static, cx: &mut Context<Self>) -> Self
    where
        F: Future<Output = Result<T, E>> + 'static,
    {
        let mut this = Self {
            state: Loadable::Waiting,
            before_failure: None,
            load: boxed(load),
            running: None,
        };
        this.reload(cx);
        this
    }

    /// Where it is. A value stays `Ready` while it loads again ([`is_loading`](Self::is_loading)).
    pub fn state(&self) -> &Loadable<T, E> {
        &self.state
    }

    /// The latest value, also after a later load failed.
    pub fn value(&self) -> Option<&T> {
        match &self.state {
            Loadable::Ready(value) => Some(value),
            Loadable::Waiting | Loadable::Failed(_) => self.before_failure.as_ref(),
        }
    }

    /// Whether a load runs, the first or a later one.
    pub fn is_loading(&self) -> bool {
        self.running.is_some()
    }

    /// Loads again: a retry, a pull to refresh. A load that still runs is dropped, and with it what it awaited. The
    /// value stays meanwhile; after a failure the value from before it comes back, or the wait if there was none.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, Loadable::Failed(_)) {
            self.state = match self.before_failure.take() {
                Some(value) => Loadable::Ready(value),
                None => Loadable::Waiting,
            };
        }
        let load = (self.load)(cx);
        self.running = Some(cx.spawn(async move |this, cx| {
            let loaded = load.await;
            // The loader may have gone meanwhile: then nobody waits.
            this.update(cx, |this, cx| this.loaded(loaded, cx)).ok();
        }));
        cx.notify();
    }

    /// Loads with `load` from now on, and at once: another page, another search.
    pub fn load_with<F>(&mut self, load: impl Fn(&mut App) -> F + 'static, cx: &mut Context<Self>)
    where
        F: Future<Output = Result<T, E>> + 'static,
    {
        self.load = boxed(load);
        self.reload(cx);
    }

    /// Sets the value ahead of the answer: what the person just changed, or a copy kept from last time. A load that
    /// still runs replaces it when it ends.
    pub fn set(&mut self, value: T, cx: &mut Context<Self>) {
        self.state = Loadable::Ready(value);
        self.before_failure = None;
        cx.notify();
    }

    fn loaded(&mut self, loaded: Result<T, E>, cx: &mut Context<Self>) {
        self.running = None;
        match loaded {
            Ok(value) => self.set(value, cx),
            Err(error) => {
                if let Loadable::Ready(value) =
                    std::mem::replace(&mut self.state, Loadable::Failed(error))
                {
                    self.before_failure = Some(value);
                }
                cx.notify();
            }
        }
    }
}

fn boxed<T, E, F>(load: impl Fn(&mut App) -> F + 'static) -> Load<T, E>
where
    F: Future<Output = Result<T, E>> + 'static,
{
    Rc::new(move |cx| Box::pin(load(cx)))
}

/// A [`LoadableView`]'s pieces, for [`LoadableView::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoadablePart {
    /// The box around the spinner.
    Waiting,
    /// The column of the message and the button.
    Failed,
    /// The message.
    Message,
    /// The retry button's surface (its rows reach the [`Button`] as `ButtonPart::Surface`).
    Retry,
}

/// The transitions a [`LoadableView`] runs; defaults from `theme.motion`. Change them with [`LoadableView::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct LoadableMotion {
    /// What comes fades in, and the height moves to its own (`theme.motion.open`).
    pub show: Transition,
    /// What goes fades out (`theme.motion.close`).
    pub hide: Transition,
}

impl LoadableMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            show: motion.open.clone(),
            hide: motion.close.clone(),
        }
    }

    /// Sets how the next state comes.
    pub fn show(mut self, transition: impl Into<Transition>) -> Self {
        self.show = transition.into();
        self
    }

    /// Sets how the last state goes.
    pub fn hide(mut self, transition: impl Into<Transition>) -> Self {
        self.hide = transition.into();
        self
    }
}

type Content<T> = Box<dyn Fn(&T, &Window, &App) -> AnyElement>;
type Waiting = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Message<E> = Rc<dyn Fn(&E) -> SharedString>;

/// Shows a [`Loader`]: a spinner while it waits, a message and a retry button when it failed, else what `ready` makes of
/// the value. One fades into the next, and the height goes from the one's to the other's. A view with a height of its
/// own (`.h(..)`, `.size_full()`, `.flex_1()`) keeps it and gives it to the content, as a scrolling list needs.
///
/// A value that loads again stays on screen, marked busy for screen readers; to show it, read
/// [`Loader::is_loading`].
#[derive(IntoElement)]
pub struct LoadableView<T: 'static, E: 'static> {
    id: ElementId,
    loader: Entity<Loader<T, E>>,
    ready: Content<T>,
    waiting: Option<Waiting>,
    message: Option<Message<E>>,
    label: Option<SharedString>,
    style: StyleRefinement,
    parts: StyleSheet<LoadablePart>,
    motion: Option<Customize<LoadableMotion>>,
}

impl<T: 'static, E: 'static> LoadableView<T, E> {
    /// Shows `loader`, its value as `ready` draws it. What needs the window or the app to change goes into a view or a
    /// component that `ready` returns.
    pub fn new<R: IntoElement>(
        id: impl Into<ElementId>,
        loader: &Entity<Loader<T, E>>,
        ready: impl Fn(&T, &Window, &App) -> R + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            loader: loader.clone(),
            ready: Box::new(move |value, window, cx| ready(value, window, cx).into_any_element()),
            waiting: None,
            message: None,
            label: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
        }
    }

    /// Shows this while it waits, in place of the spinner: skeletons in the content's shape.
    pub fn waiting<R: IntoElement>(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> R + 'static,
    ) -> Self {
        self.waiting = Some(Rc::new(move |window, cx| {
            build(window, cx).into_any_element()
        }));
        self
    }

    /// What a failure says, in the person's words. Without it: "Couldn't load", in the app's language.
    pub fn error_message<S: Into<SharedString>>(
        mut self,
        message: impl Fn(&E) -> S + 'static,
    ) -> Self {
        self.message = Some(Rc::new(move |error| message(error).into()));
        self
    }

    /// What screen readers call the whole.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Styles `part`, over the theme's look.
    pub fn part(
        mut self,
        part: LoadablePart,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part(part, build);
        self
    }

    /// Changes its transitions, starting from the theme's.
    pub fn motion(mut self, build: impl Fn(LoadableMotion) -> LoadableMotion + 'static) -> Self {
        self.motion = Some(Rc::new(build));
        self
    }
}

impl<T: 'static, E: 'static> Styled for LoadableView<T, E> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The three panes, one per state of a [`Loadable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    Waiting,
    Failed,
    Ready,
}

const PANES: [Pane; 3] = [Pane::Waiting, Pane::Failed, Pane::Ready];

/// What a view keeps between frames.
struct Shown {
    /// Each pane's opacity, in the order of [`PANES`]: 1 for the state's own, 0 for the others.
    opacity: [ThumbMotion; 3],
    /// The last failure's words, which fade out once the failure itself is gone.
    message: SharedString,
    /// The state's own pane when it was last measured, and its height.
    measured: Option<(Pane, f32)>,
    height: Option<Height>,
}

struct Height {
    motion: ThumbMotion,
    /// The pane whose height it has or goes to.
    of: Pane,
    to: f32,
    /// Where it was last frame.
    at: f32,
}

impl<T: 'static, E: 'static> RenderOnce for LoadableView<T, E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let loader = self.loader.read(cx);
        let busy = loader.is_loading();
        let (pane, message) = match loader.state() {
            Loadable::Waiting => (Pane::Waiting, None),
            Loadable::Failed(error) => (
                Pane::Failed,
                Some(match &self.message {
                    Some(message) => message(error),
                    None => text(Words::LoadingFailed).into(),
                }),
            ),
            Loadable::Ready(_) => (Pane::Ready, None),
        };
        let theme = cx.theme();
        let parts = theme.styles.loadable.then(&self.parts);
        let reduce = theme.motion.reduce_motion;
        let motion = LoadableMotion::from_theme(&theme.motion);
        let motion = match &self.motion {
            Some(build) => build(motion),
            None => motion,
        };

        let shown = window.use_keyed_state((self.id.clone(), "shown"), cx, |_, _| Shown {
            // A wait fades in too, so a quick answer shows no flash of a spinner.
            opacity: PANES.map(|each| {
                let there = each == pane && pane != Pane::Waiting;
                ThumbMotion::new(if there { 1. } else { 0. }, reduce)
            }),
            message: SharedString::default(),
            measured: None,
            height: None,
        });
        let own_height =
            self.style.size.height.is_some() || self.style.flex_grow.is_some_and(|grow| grow > 0.);
        let (opacity, message, height) = shown.update(cx, |shown, cx| {
            if let Some(message) = message {
                shown.message = message;
            }
            let mut opacity = [0.; 3];
            for ((now, thumb), each) in opacity.iter_mut().zip(&mut shown.opacity).zip(PANES) {
                let (target, transition) = match each == pane {
                    true => (1., &motion.show),
                    false => (0., &motion.hide),
                };
                *now = thumb
                    .sample(target, Some(transition.clone()), window, cx)
                    .clamp(0., 1.);
            }
            let height = shown.measured.filter(|_| !own_height).and_then(|(of, to)| {
                let height = shown.height.get_or_insert_with(|| Height {
                    motion: ThumbMotion::new(to, reduce),
                    of,
                    to,
                    at: to,
                });
                // Content that grows by itself is followed at once; only a change of state moves.
                let moves = height.of != of || height.at != height.to;
                (height.of, height.to) = (of, to);
                height.at =
                    height
                        .motion
                        .sample(to, moves.then(|| motion.show.clone()), window, cx);
                // The new pane is measured this frame, so until the next the box keeps its height.
                (of != pane || height.at != to).then_some(px(height.at.max(0.)))
            });
            (opacity, shown.message.clone(), height)
        });

        let resolve = |part| parts.resolve(part, &[] as &[State]);
        let gap = cx.theme().size.control(crate::ControlSize::Medium).gap;
        let panes = PANES
            .into_iter()
            .zip(opacity)
            .filter_map(|(each, opacity)| {
                let current = each == pane;
                if !current && opacity <= 0. {
                    return None;
                }
                let content = match each {
                    Pane::Waiting => match &self.waiting {
                        Some(waiting) => waiting(window, cx),
                        None => div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .p(gap)
                            .refine_style(&resolve(LoadablePart::Waiting))
                            .child(
                                Spinner::new((self.id.clone(), "spinner"))
                                    .accessibility_label(text(Words::Loading)),
                            )
                            .into_any_element(),
                    },
                    Pane::Failed => {
                        let loader = self.loader.clone();
                        div()
                            .id((self.id.clone(), "failed"))
                            .role(Role::Alert)
                            .aria_live(Live::Polite)
                            .aria_label(message.clone())
                            .size_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(gap)
                            .p(gap)
                            .refine_style(&resolve(LoadablePart::Failed))
                            .child(
                                div()
                                    .text_center()
                                    .refine_style(&resolve(LoadablePart::Message))
                                    .child(message.clone()),
                            )
                            .child(
                                Button::new((self.id.clone(), "retry"))
                                    .variant(ButtonVariant::Secondary)
                                    .accessibility_label(text(Words::Retry))
                                    .label(text(Words::Retry))
                                    .parts(parts.forward(LoadablePart::Retry, ButtonPart::Surface))
                                    .on_click(move |_, _, cx| {
                                        loader.update(cx, |loader, cx| loader.reload(cx));
                                    }),
                            )
                            .into_any_element()
                    }
                    Pane::Ready => (self.ready)(self.loader.read(cx).value()?, window, cx),
                };
                let shown = shown.clone();
                Some(
                    div()
                        .id((self.id.clone(), PANE_IDS[each as usize]))
                        .aria_hidden(!current)
                        .opacity(opacity)
                        .w_full()
                        .map(|this| match (own_height, current) {
                            (true, _) => this.absolute().inset_0(),
                            (false, true) => this.relative().flex_none(),
                            (false, false) => this.absolute().top_0().left_0(),
                        })
                        .child(content)
                        .when(current && !own_height, |this| {
                            this.child(measure(move |bounds, _, cx| {
                                shown.update(cx, |shown, _| {
                                    let now = Some((each, f32::from(bounds.size.height)));
                                    std::mem::replace(&mut shown.measured, now) != now
                                })
                            }))
                        }),
                )
            });
        let panes: Vec<_> = panes.collect();
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_busy(busy)
            .when_some(self.label, |this, label| this.aria_label(label))
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .when_some(height, |this, height| this.h(height).overflow_hidden())
            .refine_style(&self.style)
            .children(panes)
    }
}

/// Each pane's id, in the order of [`PANES`].
const PANE_IDS: [&str; 3] = ["waiting-pane", "failed-pane", "ready-pane"];
