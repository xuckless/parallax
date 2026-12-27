// Ported from flutter/flutter packages/flutter/lib/src/widgets/navigator.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `_RouteLifecycle`, `_RouteEntry`, and `NavigatorState`'s imperative API
// (`push`, `pushReplacement`, `pushAndRemoveUntil`, `replace`, `pop`, `maybePop`, `canPop`, `popUntil`,
// `removeRoute`, `removeRouteBelow`, `finalizeRoute`, `didStartUserGesture`, `didStopUserGesture`,
// `_flushHistoryUpdates`, `_flushObserverNotifications`, `_flushRouteAnnouncement`), with routes.dart's
// `TransitionRoute` lifecycle calls (`install`, `didPush`, `didAdd`, `didReplace`, `didPop`, `didPopNext`,
// `didChangeNext`, `_handleStatusChanged`, `dispose`) and `ModalRoute.popDisposition`. Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! The page stack itself: pure data and Flutter's rules, no window. Operations queue [`Delivery`]s (observer events,
//! pop callbacks, results) that the [`super::Navigator`] shell runs.

use std::{
    any::{Any, TypeId},
    collections::VecDeque,
};

use futures_channel::oneshot;
use web_time::Instant;

use gpui::WeakEntity;

use super::{
    BackGestureStyle, Navigator, NavigatorEvent, PopDisposition, PopInvokedCallback, Route,
    RouteAnimation, RouteContext, RouteId, RouteRef,
    back::{BackGesture, Settling},
    route::RouteTransition,
};
use crate::{
    Error,
    hero::HeroScope,
    motion::{AnimationController, AnimationStatus, MotionKind, latch_direction},
    transitions::{PageTransitions, TextDirection},
};

/// A pop result on its way to the pusher, type-erased; [`super::Popped`] downcasts it.
pub(crate) type Payload = Box<dyn Any>;
/// The pusher's end of a route's result (Flutter's `_popCompleter`).
pub(crate) type Completer = oneshot::Sender<Option<Payload>>;

/// Flutter's `_RouteLifecycle`, without `staging` (the pages API's transition delegate) and `disposing`/`disposed`
/// (a GPUI element tree holds no route resources: a disposed entry leaves the history).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lifecycle {
    /// The initial route: install, `didAdd`.
    Add,
    /// Waiting for the routes above to settle before `didAdd`.
    Adding,
    /// Pushed: install, `didPush`.
    Push,
    /// Pushed in place of the top route: install, `didPush`, reported as a replace.
    PushReplace,
    /// The push transition is running.
    Pushing,
    /// Put in place of another route without a transition: install, `didReplace`.
    Replace,
    Idle,
    /// To be popped: `didPop`.
    Pop,
    /// To be completed and removed without a pop; `replaced` reports a replace instead of a removal.
    Complete {
        replaced: bool,
    },
    /// To be removed: `didRemove` to observers unless `replaced`.
    Remove {
        replaced: bool,
    },
    /// The pop transition is running; `finalizeRoute` ends it.
    Popping,
    /// Removed, waiting for the routes above to settle.
    Removing,
    /// Leaves the history at the next flush.
    Dispose,
}

/// What happens to a route entry (the `_RouteEntry` methods that change `currentState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LifecycleEvent {
    HandleAdd,
    DidAdd,
    HandlePush,
    /// The push transition's `TickerFuture` completed or was cancelled.
    PushDone,
    Pop,
    HandlePop,
    Complete {
        replaced: bool,
    },
    HandleComplete,
    HandleRemoval {
        installed: bool,
    },
    /// The routes above settled, so a removing route may go (`canRemoveOrAdd`).
    Removable,
    Finalize,
}

impl Lifecycle {
    /// The variant's place in Flutter's enum order, which its predicates compare. To add a variant: its row here at
    /// its place in Flutter's `_RouteLifecycle`, renumbering the rows after it.
    fn rank(self) -> u8 {
        match self {
            Lifecycle::Add => 1,
            Lifecycle::Adding => 2,
            Lifecycle::Push => 3,
            Lifecycle::PushReplace => 4,
            Lifecycle::Pushing => 5,
            Lifecycle::Replace => 6,
            Lifecycle::Idle => 7,
            Lifecycle::Pop => 8,
            Lifecycle::Complete { .. } => 9,
            Lifecycle::Remove { .. } => 10,
            Lifecycle::Popping => 11,
            Lifecycle::Removing => 12,
            Lifecycle::Dispose => 13,
        }
    }

    fn within(self, low: Lifecycle, high: Lifecycle) -> bool {
        (low.rank()..=high.rank()).contains(&self.rank())
    }

    /// `willBePresent`.
    pub(crate) fn will_be_present(self) -> bool {
        self.within(Lifecycle::Add, Lifecycle::Idle)
    }

    /// `isPresent`.
    pub(crate) fn is_present(self) -> bool {
        self.within(Lifecycle::Add, Lifecycle::Remove { replaced: false })
    }

    /// `suitableForAnnouncement`.
    fn suitable_for_announcement(self) -> bool {
        self.within(Lifecycle::Push, Lifecycle::Removing)
    }

    /// `suitableForTransitionAnimation`.
    fn suitable_for_transition_animation(self) -> bool {
        self.within(Lifecycle::Push, Lifecycle::Remove { replaced: false })
    }

    /// The only place an entry's state changes: state × event → next, `None` when Flutter would assert or ignore.
    /// Every pair is a row: the accepted ones, then each event's rejected states. To add a state or event, add its
    /// rows here (the compiler lists the missing ones) and in `tests::lifecycle_transitions`.
    pub(crate) fn next(self, event: LifecycleEvent) -> Option<Lifecycle> {
        use Lifecycle as L;
        use LifecycleEvent as E;
        match (self, event) {
            (L::Add, E::HandleAdd) => Some(L::Adding),
            (L::Adding, E::DidAdd) => Some(L::Idle),
            (L::Push | L::PushReplace, E::HandlePush) => Some(L::Pushing),
            (L::Replace, E::HandlePush) => Some(L::Idle),
            (L::Pushing, E::PushDone) => Some(L::Idle),
            (state, E::Pop) => state.is_present().then_some(L::Pop),
            (L::Pop, E::HandlePop) => Some(L::Popping),
            // `complete` ignores routes already removed (index >= remove).
            (state, E::Complete { replaced }) => {
                (state.rank() < L::Remove { replaced }.rank()).then_some(L::Complete { replaced })
            }
            (L::Complete { replaced }, E::HandleComplete) => Some(L::Remove { replaced }),
            (L::Remove { .. }, E::HandleRemoval { installed: true }) => Some(L::Removing),
            (L::Remove { .. }, E::HandleRemoval { installed: false }) => Some(L::Dispose),
            (L::Removing, E::Removable) => Some(L::Dispose),
            (L::Dispose, E::Finalize) => None,
            (
                L::Add
                | L::Adding
                | L::Push
                | L::PushReplace
                | L::Pushing
                | L::Replace
                | L::Idle
                | L::Pop
                | L::Complete { .. }
                | L::Remove { .. }
                | L::Popping
                | L::Removing,
                E::Finalize,
            ) => Some(L::Dispose),
            // Rejected: each event in the states Flutter asserts against.
            (
                L::Adding
                | L::Push
                | L::PushReplace
                | L::Pushing
                | L::Replace
                | L::Idle
                | L::Pop
                | L::Complete { .. }
                | L::Remove { .. }
                | L::Popping
                | L::Removing
                | L::Dispose,
                E::HandleAdd,
            )
            | (
                L::Add
                | L::Push
                | L::PushReplace
                | L::Pushing
                | L::Replace
                | L::Idle
                | L::Pop
                | L::Complete { .. }
                | L::Remove { .. }
                | L::Popping
                | L::Removing
                | L::Dispose,
                E::DidAdd,
            )
            | (
                L::Add
                | L::Adding
                | L::Pushing
                | L::Idle
                | L::Pop
                | L::Complete { .. }
                | L::Remove { .. }
                | L::Popping
                | L::Removing
                | L::Dispose,
                E::HandlePush,
            )
            | (
                L::Add
                | L::Adding
                | L::Push
                | L::PushReplace
                | L::Replace
                | L::Idle
                | L::Pop
                | L::Complete { .. }
                | L::Remove { .. }
                | L::Popping
                | L::Removing
                | L::Dispose,
                E::PushDone,
            )
            | (
                L::Add
                | L::Adding
                | L::Push
                | L::PushReplace
                | L::Pushing
                | L::Replace
                | L::Idle
                | L::Complete { .. }
                | L::Remove { .. }
                | L::Popping
                | L::Removing
                | L::Dispose,
                E::HandlePop,
            )
            | (
                L::Add
                | L::Adding
                | L::Push
                | L::PushReplace
                | L::Pushing
                | L::Replace
                | L::Idle
                | L::Pop
                | L::Remove { .. }
                | L::Popping
                | L::Removing
                | L::Dispose,
                E::HandleComplete,
            )
            | (
                L::Add
                | L::Adding
                | L::Push
                | L::PushReplace
                | L::Pushing
                | L::Replace
                | L::Idle
                | L::Pop
                | L::Complete { .. }
                | L::Popping
                | L::Removing
                | L::Dispose,
                E::HandleRemoval { .. },
            )
            | (
                L::Add
                | L::Adding
                | L::Push
                | L::PushReplace
                | L::Pushing
                | L::Replace
                | L::Idle
                | L::Pop
                | L::Complete { .. }
                | L::Remove { .. }
                | L::Popping
                | L::Dispose,
                E::Removable,
            ) => None,
        }
    }
}

/// Flutter's `_RoutePlaceholder? lastAnnounced…`: `notAnnounced`, or the route (or none) last announced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Announced {
    NotAnnounced,
    Route(Option<RouteId>),
}

/// What observers were told of a route's transition (`TransitionStarted`, `TransitionEnded`). The contract (start with
/// `closing`, end, both together for a page that moves at once) is Native Shell's `NavPage` events' (Apache-2.0,
/// website/elements/nav-stack.md @ 6a5c80aa).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transition {
    /// Told of nothing, or of the last one's end.
    Resting,
    /// Began in this operation; told at its end, after `didPush` or `didPop`.
    Starting { closing: bool },
    /// Told of its start.
    Running { closing: bool },
}

/// One route in the history (`_RouteEntry` with its `TransitionRoute` state).
pub(crate) struct Entry {
    pub(crate) id: RouteId,
    pub(crate) route: Route,
    pub(crate) state: Lifecycle,
    /// The route's animation controller, created at install (`createAnimationController`).
    pub(crate) controller: Option<AnimationController>,
    /// The type `Popped<T>` expects, so a pop with another type is refused (`_debugCheckCanConsumeResult`); `None`
    /// takes any (an initial route: Flutter's `Route<dynamic>`).
    result_type: Option<TypeId>,
    pending_result: Option<Payload>,
    completer: Option<Completer>,
    /// The route whose animation is this route's `secondaryAnimation` (`_secondaryAnimation.parent`).
    pub(crate) secondary: Option<RouteId>,
    /// The route's transition and back gesture style, its own or the navigator's when it was added.
    pub(crate) transition: RouteTransition,
    pub(crate) back_gesture: BackGestureStyle,
    /// The controller's latched direction (`CurvedAnimation._curveDirection`), read once a frame.
    direction: Option<AnimationStatus>,
    told: Transition,
    last_announced_previous: Announced,
    last_announced_next: Announced,
    last_announced_popped_next: Announced,
}

impl Entry {
    pub(crate) fn route_ref(&self) -> RouteRef {
        RouteRef {
            id: self.id,
            name: self.route.name.clone(),
        }
    }

    /// Queues the start of a transition not told of yet, and the end of one whose page `rests`.
    fn report_transition(&mut self, rests: bool, events: &mut Vec<NavigatorEvent>) {
        if let Transition::Starting { closing } = self.told {
            self.told = Transition::Running { closing };
            events.push(NavigatorEvent::TransitionStarted {
                route: self.route_ref(),
                closing,
            });
        }
        if rests && self.told != Transition::Resting {
            self.told = Transition::Resting;
            events.push(NavigatorEvent::TransitionEnded {
                route: self.route_ref(),
            });
        }
    }
}

/// A callback or result the shell must deliver after an operation, in order.
pub(crate) enum Delivery {
    /// The route popped (`didPop` → `didComplete`, then `onPopInvokedWithResult(true, result)`): run the callback with
    /// the result, then hand the result to the pusher.
    Popped {
        callback: Option<PopInvokedCallback>,
        result: Option<Payload>,
        completer: Option<Completer>,
    },
    /// The route's `canPop` vetoed a pop (`onPopInvokedWithResult(false, result)`).
    PopVetoed {
        callback: Option<PopInvokedCallback>,
        result: Option<Payload>,
    },
    /// The route completed without a pop (removed or replaced): hand the result to the pusher.
    Completed {
        result: Option<Payload>,
        completer: Option<Completer>,
    },
}

/// The page stack (`NavigatorState`'s `_history` and what it tracks).
pub(crate) struct History {
    pub(crate) entries: Vec<Entry>,
    next_id: u64,
    effects: Vec<Delivery>,
    /// What observers hear (`NavigatorObserver`), in order.
    pub(crate) events: Vec<NavigatorEvent>,
    observed_additions: Vec<NavigatorEvent>,
    observed_deletions: VecDeque<NavigatorEvent>,
    last_topmost: Option<RouteRef>,
    user_gestures: u32,
    flushing: bool,
    /// The back gesture being followed, and release animations that still hold the user gesture.
    pub(crate) back_gesture: BackGesture,
    pub(crate) settling: Vec<Settling>,
    /// The OS asks for less motion (`App::reduce_motion`): every controller reads it, see [`Self::set_reduce_motion`].
    reduce_motion: bool,
    /// The transition and back gesture style of routes added without their own.
    pub(crate) defaults: PageTransitions,
    /// Flutter's route call log (`install`, `didPush`, …), the oracle `routes_test.dart` reads.
    #[cfg(test)]
    pub(crate) trace: Vec<String>,
}

impl History {
    /// An empty history whose routes default to `defaults`.
    pub(crate) fn new(defaults: PageTransitions) -> Self {
        Self {
            entries: Vec::new(),
            next_id: 0,
            effects: Vec::new(),
            events: Vec::new(),
            observed_additions: Vec::new(),
            observed_deletions: VecDeque::new(),
            last_topmost: None,
            user_gestures: 0,
            flushing: false,
            back_gesture: BackGesture::Idle,
            settling: Vec::new(),
            reduce_motion: false,
            defaults,
            #[cfg(test)]
            trace: Vec::new(),
        }
    }

    #[cfg(test)]
    fn log(&mut self, i: usize, call: impl FnOnce(&History) -> String) {
        let line = format!("{}: {}", self.name_of(self.entries[i].id), call(self));
        self.trace.push(line);
    }

    #[cfg(not(test))]
    fn log(&mut self, _i: usize, _call: impl FnOnce(&History) -> String) {}

    /// A route's name for the trace, or its id.
    pub(crate) fn name_of(&self, id: RouteId) -> String {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.route.name.as_ref().map(|name| name.to_string()))
            .unwrap_or_else(|| format!("{id:?}"))
    }

    pub(crate) fn take_effects(&mut self) -> Vec<Delivery> {
        std::mem::take(&mut self.effects)
    }

    pub(crate) fn take_events(&mut self) -> Vec<NavigatorEvent> {
        std::mem::take(&mut self.events)
    }

    fn new_entry(
        &mut self,
        route: Route,
        state: Lifecycle,
        result_type: Option<TypeId>,
        completer: Option<Completer>,
    ) -> Entry {
        self.next_id += 1;
        Entry {
            id: RouteId(self.next_id),
            transition: route.transition.resolve(self.defaults.transition),
            back_gesture: route.back_gesture.unwrap_or(self.defaults.back_gesture),
            direction: None,
            told: Transition::Resting,
            route,
            state,
            controller: None,
            result_type,
            pending_result: None,
            completer,
            secondary: None,
            last_announced_previous: Announced::NotAnnounced,
            last_announced_next: Announced::NotAnnounced,
            last_announced_popped_next: Announced::NotAnnounced,
        }
    }

    fn set_state(&mut self, i: usize, event: LifecycleEvent) {
        let entry = &mut self.entries[i];
        // Callers only send events their state accepts; a refused one leaves the state as it is.
        if let Some(next) = entry.state.next(event) {
            entry.state = next;
        }
    }

    pub(crate) fn index_of(&self, id: RouteId) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    /// `_getRouteBefore`: the nearest entry at or below `index` matching `predicate`.
    fn route_before(&self, index: isize, predicate: fn(Lifecycle) -> bool) -> Option<usize> {
        (0..=index)
            .rev()
            .map(|i| i as usize)
            .find(|&i| predicate(self.entries[i].state))
    }

    /// `_getRouteAfter`: the nearest entry at or above `index` matching `predicate`.
    fn route_after(&self, index: usize, predicate: fn(Lifecycle) -> bool) -> Option<usize> {
        (index..self.entries.len()).find(|&i| predicate(self.entries[i].state))
    }

    fn ref_at(&self, i: Option<usize>) -> Option<RouteRef> {
        i.map(|i| self.entries[i].route_ref())
    }

    /// The top present route (`_lastRouteEntryWhereOrNull(isPresentPredicate)`).
    pub(crate) fn last_present(&self) -> Option<usize> {
        self.entries
            .iter()
            .rposition(|entry| entry.state.is_present())
    }

    fn first_present(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.state.is_present())
    }

    /// `Route.isCurrent`.
    pub(crate) fn is_current(&self, id: RouteId) -> bool {
        self.last_present()
            .is_some_and(|i| self.entries[i].id == id)
    }

    /// `Route.isActive`.
    pub(crate) fn is_active(&self, id: RouteId) -> bool {
        self.index_of(id)
            .is_some_and(|i| self.entries[i].state.is_present())
    }

    /// `Route.isFirst`.
    fn is_first(&self, i: usize) -> bool {
        self.first_present() == Some(i)
    }

    /// `ModalRoute.popDisposition`: a vetoing `canPop` wins, then the first route bubbles to the platform.
    pub(crate) fn pop_disposition(&self, i: usize) -> PopDisposition {
        match (self.entries[i].route.can_pop, self.is_first(i)) {
            (false, _) => PopDisposition::DoNotPop,
            (true, true) => PopDisposition::Bubble,
            (true, false) => PopDisposition::Pop,
        }
    }

    /// `ModalRoute.popGestureEnabled`: not the first route, not vetoed, not mid-transition.
    pub(crate) fn pop_gesture_enabled(&self, i: usize) -> bool {
        !self.is_first(i)
            && self.pop_disposition(i) != PopDisposition::DoNotPop
            && self.entries[i]
                .controller
                .as_ref()
                .is_some_and(|controller| controller.status().is_completed())
    }

    pub(crate) fn user_gesture_in_progress(&self) -> bool {
        self.user_gestures > 0
    }

    fn check_result(&self, i: usize, result: &Option<Payload>) -> Result<(), Error> {
        match (result, self.entries[i].result_type) {
            (Some(result), Some(result_type)) if result.as_ref().type_id() != result_type => {
                Err(Error::ResultType {
                    route: self.entries[i].route_ref(),
                })
            }
            _ => Ok(()),
        }
    }

    /// The initial routes, bottom first (`onGenerateInitialRoutes`): added without a transition. Nobody waits for
    /// their results.
    pub(crate) fn add_initial(&mut self, routes: impl IntoIterator<Item = Route>) {
        for route in routes {
            let entry = self.new_entry(route, Lifecycle::Add, None, None);
            self.entries.push(entry);
        }
        self.flush_history_updates();
    }

    /// `push`.
    pub(crate) fn push(
        &mut self,
        route: Route,
        result_type: TypeId,
        completer: Completer,
    ) -> RouteId {
        self.push_entry(route, Lifecycle::Push, result_type, completer)
    }

    /// `_pushEntry`: a new entry on top in `state`, then a flush.
    fn push_entry(
        &mut self,
        route: Route,
        state: Lifecycle,
        result_type: TypeId,
        completer: Completer,
    ) -> RouteId {
        let entry = self.new_entry(route, state, Some(result_type), Some(completer));
        let id = entry.id;
        self.entries.push(entry);
        self.flush_history_updates();
        id
    }

    /// `pushReplacement`: the top route completes with `result` as the new one pushes.
    pub(crate) fn push_replacement(
        &mut self,
        route: Route,
        result_type: TypeId,
        completer: Completer,
        result: Option<Payload>,
    ) -> Result<RouteId, Error> {
        let top = self.last_present().ok_or(Error::NoRoute)?;
        self.check_result(top, &result)?;
        self.complete(top, result, true);
        Ok(self.push_entry(route, Lifecycle::PushReplace, result_type, completer))
    }

    /// `pushAndRemoveUntil`: removes every route above the first that `keep` accepts, from the top down.
    pub(crate) fn push_and_remove_until(
        &mut self,
        route: Route,
        result_type: TypeId,
        completer: Completer,
        keep: impl Fn(&RouteRef) -> bool,
    ) -> RouteId {
        let entry = self.new_entry(route, Lifecycle::Push, Some(result_type), Some(completer));
        let id = entry.id;
        let mut index = self.entries.len();
        self.entries.push(entry);
        while index > 0 && !keep(&self.entries[index - 1].route_ref()) {
            if self.entries[index - 1].state.is_present() {
                self.complete(index - 1, None, false);
            }
            index -= 1;
        }
        self.flush_history_updates();
        id
    }

    /// `replace`: `new` takes `old`'s place without a transition; `old` completes with no result.
    pub(crate) fn replace(
        &mut self,
        old: RouteId,
        route: Route,
        result_type: TypeId,
        completer: Completer,
    ) -> Result<RouteId, Error> {
        let index = self.present_index(old)?;
        let entry = self.new_entry(
            route,
            Lifecycle::Replace,
            Some(result_type),
            Some(completer),
        );
        let id = entry.id;
        self.entries.insert(index + 1, entry);
        self.complete(index, None, true);
        self.flush_history_updates();
        Ok(id)
    }

    fn present_index(&self, id: RouteId) -> Result<usize, Error> {
        self.index_of(id)
            .filter(|&i| self.entries[i].state.is_present())
            .ok_or(Error::RouteNotPresent(id))
    }

    /// `_RouteEntry.complete`.
    fn complete(&mut self, i: usize, result: Option<Payload>, replaced: bool) {
        if self.entries[i]
            .state
            .next(LifecycleEvent::Complete { replaced })
            .is_none()
        {
            return;
        }
        self.entries[i].pending_result = result;
        self.set_state(i, LifecycleEvent::Complete { replaced });
    }

    /// `pop`: pops the top route with `result`.
    pub(crate) fn pop(&mut self, result: Option<Payload>) -> Result<(), Error> {
        let top = self.last_present().ok_or(Error::NoRoute)?;
        self.check_result(top, &result)?;
        self.entries[top].pending_result = result;
        self.set_state(top, LifecycleEvent::Pop);
        self.flush_history_updates();
        Ok(())
    }

    /// `maybePop`: consults the top route's [`PopDisposition`]. `Ok(false)` means nothing here handles the pop (the
    /// platform should: on Android, finish the Activity).
    pub(crate) fn maybe_pop(&mut self, result: Option<Payload>) -> Result<bool, Error> {
        let Some(top) = self.last_present() else {
            return Ok(false);
        };
        self.check_result(top, &result)?;
        match self.pop_disposition(top) {
            PopDisposition::Bubble => Ok(false),
            PopDisposition::Pop => self.pop(result).map(|()| true),
            PopDisposition::DoNotPop => {
                self.effects.push(Delivery::PopVetoed {
                    callback: self.entries[top].route.on_pop_invoked.clone(),
                    result,
                });
                Ok(true)
            }
        }
    }

    /// `canPop`: more than one route is present.
    pub(crate) fn can_pop(&self) -> bool {
        self.entries
            .iter()
            .filter(|entry| entry.state.is_present())
            .nth(1)
            .is_some()
    }

    /// Whether a back press is the navigator's (Flutter's `NavigationNotification.canHandlePop`, which becomes
    /// `SystemNavigator.setFrameworkHandlesBack`): it can pop, or the top route vetoes pops.
    pub(crate) fn handles_back(&self) -> bool {
        self.can_pop()
            || self
                .last_present()
                .is_some_and(|top| self.pop_disposition(top) == PopDisposition::DoNotPop)
    }

    /// `popUntil`: pops until `keep` accepts the top route.
    pub(crate) fn pop_until(&mut self, keep: impl Fn(&RouteRef) -> bool) {
        while let Some(top) = self.last_present() {
            if keep(&self.entries[top].route_ref()) {
                return;
            }
            // The top present route exists, so the pop cannot fail.
            let _ = self.pop(None);
        }
    }

    /// `removeRoute`: removes `id` without a transition; it completes with `result`.
    pub(crate) fn remove_route(
        &mut self,
        id: RouteId,
        result: Option<Payload>,
    ) -> Result<(), Error> {
        let index = self.present_index(id)?;
        self.check_result(index, &result)?;
        self.complete(index, result, false);
        self.flush_history_updates();
        Ok(())
    }

    /// `removeRouteBelow`: removes the present route just below `anchor`.
    pub(crate) fn remove_route_below(
        &mut self,
        anchor: RouteId,
        result: Option<Payload>,
    ) -> Result<(), Error> {
        let anchor_index = self.present_index(anchor)?;
        let index = (0..anchor_index)
            .rev()
            .find(|&i| self.entries[i].state.is_present())
            .ok_or(Error::NoRouteBelow(anchor))?;
        self.check_result(index, &result)?;
        self.complete(index, result, false);
        self.flush_history_updates();
        Ok(())
    }

    /// `PopScope.canPop` changed.
    pub(crate) fn set_can_pop(&mut self, id: RouteId, can_pop: bool) -> Result<(), Error> {
        let index = self.index_of(id).ok_or(Error::RouteNotPresent(id))?;
        self.entries[index].route.can_pop = can_pop;
        Ok(())
    }

    /// Advances every running controller to the frame at `now`, then runs the status listeners. The history reads
    /// statuses directly, so the controllers' queued events are dropped.
    pub(crate) fn tick(&mut self, now: Instant) {
        for controller in self
            .entries
            .iter_mut()
            .filter_map(|entry| entry.controller.as_mut())
        {
            controller.tick(now, self.reduce_motion);
            controller.take_events();
        }
        self.settle();
    }

    /// Sets the OS reduce-motion setting (`App::reduce_motion`) the next `tick` passes every controller: a run starting
    /// then answers it by the `MotionKind::Route` row (5% of its duration).
    pub(crate) fn set_reduce_motion(&mut self, reduce_motion: bool) {
        self.reduce_motion = reduce_motion;
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.controller.as_ref())
            .any(AnimationController::is_animating)
    }

    /// The controller listeners: a finished push goes idle (`didPush`'s `TickerFuture`), a pop that reached dismissed
    /// is finalized (`TransitionRoute._handleStatusChanged`).
    pub(crate) fn settle(&mut self) {
        let mut changed = false;
        for entry in &mut self.entries {
            let Some(controller) = &entry.controller else {
                continue;
            };
            let event = match entry.state {
                Lifecycle::Pushing if !controller.is_animating() => LifecycleEvent::PushDone,
                Lifecycle::Popping if controller.status().is_dismissed() => {
                    LifecycleEvent::Finalize
                }
                // Still running, or a state no controller listener moves.
                Lifecycle::Pushing
                | Lifecycle::Popping
                | Lifecycle::Add
                | Lifecycle::Adding
                | Lifecycle::Push
                | Lifecycle::PushReplace
                | Lifecycle::Replace
                | Lifecycle::Idle
                | Lifecycle::Pop
                | Lifecycle::Complete { .. }
                | Lifecycle::Remove { .. }
                | Lifecycle::Removing
                | Lifecycle::Dispose => continue,
            };
            if let Some(next) = entry.state.next(event) {
                entry.state = next;
                changed = true;
            }
        }
        if changed && !self.flushing {
            self.flush_history_updates();
        }
        self.settle_gestures();
        self.report_transitions();
    }

    /// `route`'s transition began, unless observers know it runs that way already (a back gesture that commits).
    pub(crate) fn begin_transition(&mut self, i: usize, closing: bool) {
        let entry = &mut self.entries[i];
        if entry.told != (Transition::Running { closing }) {
            entry.told = Transition::Starting { closing };
        }
    }

    /// Tells observers of transitions that began or came to rest. A page a finger holds still has not.
    fn report_transitions(&mut self) {
        let held = match self.back_gesture {
            BackGesture::Tracking { route, .. } => Some(route),
            BackGesture::Idle | BackGesture::Button => None,
        };
        for entry in &mut self.entries {
            let rests = held != Some(entry.id)
                && !entry
                    .controller
                    .as_ref()
                    .is_some_and(AnimationController::is_animating);
            entry.report_transition(rests, &mut self.events);
        }
    }

    /// `didStartUserGesture`: observers hear about the first of overlapping gestures.
    pub(crate) fn did_start_user_gesture(&mut self) {
        self.user_gestures += 1;
        if self.user_gestures != 1 {
            return;
        }
        let Some(route_index) = self
            .entries
            .iter()
            .rposition(|entry| entry.state.will_be_present())
        else {
            return;
        };
        let previous = self.route_before(route_index as isize - 1, Lifecycle::will_be_present);
        self.events.push(NavigatorEvent::DidStartUserGesture {
            route: self.entries[route_index].route_ref(),
            previous: self.ref_at(previous),
        });
    }

    /// `didStopUserGesture`.
    pub(crate) fn did_stop_user_gesture(&mut self) {
        self.user_gestures = self.user_gestures.saturating_sub(1);
        if self.user_gestures == 0 {
            self.events.push(NavigatorEvent::DidStopUserGesture);
        }
    }

    pub(crate) fn controller_mut(&mut self, id: RouteId) -> Option<&mut AnimationController> {
        let index = self.index_of(id)?;
        self.entries[index].controller.as_mut()
    }

    pub(crate) fn controller(&self, id: RouteId) -> Option<&AnimationController> {
        let index = self.index_of(id)?;
        self.entries[index].controller.as_ref()
    }

    /// `id`'s animation as transitions read it, or `kAlwaysDismissedAnimation` once it is gone.
    pub(crate) fn route_animation(&self, id: Option<RouteId>) -> RouteAnimation {
        let Some(index) = id.and_then(|id| self.index_of(id)) else {
            return RouteAnimation::DISMISSED;
        };
        let entry = &self.entries[index];
        let Some(controller) = &entry.controller else {
            return RouteAnimation::DISMISSED;
        };
        RouteAnimation {
            value: controller.value() as f32,
            status: controller.status(),
            direction: entry.direction.unwrap_or(controller.status()),
        }
    }

    /// What the route at `index` and its transition see.
    pub(crate) fn route_context(
        &self,
        index: usize,
        text_direction: TextDirection,
        navigator: WeakEntity<Navigator>,
        heroes: HeroScope,
    ) -> RouteContext {
        let entry = &self.entries[index];
        let above = entry.secondary.and_then(|id| self.index_of(id));
        RouteContext {
            id: entry.id,
            name: entry.route.name.clone(),
            animation: self.route_animation(Some(entry.id)),
            secondary_animation: self.route_animation(entry.secondary),
            secondary_transition: above.and_then(|above| self.entries[above].transition.builtin()),
            opaque: entry.route.opaque,
            user_gesture_in_progress: self.user_gesture_in_progress(),
            back_gesture: self.pop_gesture(entry.id),
            text_direction,
            navigator,
            heroes,
        }
    }

    /// Latches each controller's direction as `CurvedAnimation` does when it reads its parent: once a frame, before
    /// the pages build.
    pub(crate) fn observe_directions(&mut self) {
        for entry in &mut self.entries {
            if let Some(controller) = &entry.controller {
                entry.direction = latch_direction(entry.direction, controller.status());
            }
        }
    }

    pub(crate) fn status_of(&self, id: RouteId) -> Option<AnimationStatus> {
        self.controller(id).map(AnimationController::status)
    }

    // The flush: `_flushHistoryUpdates` and the `_RouteEntry.handle…` methods it calls.

    fn flush_history_updates(&mut self) {
        self.flushing = true;
        let mut index = self.entries.len() as isize - 1;
        // Flutter's `next != null`: whether an entry above the current one survived this flush.
        let mut has_next = false;
        // Whether there is a fully opaque route on top to silently remove or add route underneath.
        let mut can_remove_or_add = false;
        // The route that should trigger didPopNext on the top active route.
        let mut popped_route: Option<RouteRef> = None;
        // Whether we've seen the route that would get didPopNext.
        let mut seen_top_active_route = false;
        let mut to_be_disposed: Vec<Entry> = Vec::new();
        while index >= 0 {
            let i = index as usize;
            // `continue` re-runs the match on the same entry, as Flutter's `continue` does; falling out of the match
            // moves down one entry.
            match self.entries[i].state {
                Lifecycle::Add => {
                    let previous_present = self.route_before(index - 1, Lifecycle::is_present);
                    self.set_state(i, LifecycleEvent::HandleAdd);
                    self.observed_additions.push(NavigatorEvent::DidPush {
                        route: self.entries[i].route_ref(),
                        previous: self.ref_at(previous_present),
                    });
                    continue;
                }
                Lifecycle::Adding => {
                    if can_remove_or_add || !has_next {
                        self.did_add(i, !has_next);
                        continue;
                    }
                }
                Lifecycle::Push | Lifecycle::PushReplace | Lifecycle::Replace => {
                    let previous = i.checked_sub(1);
                    let previous_present = self.route_before(index - 1, Lifecycle::is_present);
                    self.handle_push(i, previous, previous_present, !has_next);
                    if self.entries[i].state == Lifecycle::Idle {
                        continue;
                    }
                }
                Lifecycle::Pushing => {
                    if !seen_top_active_route && let Some(popped) = &popped_route {
                        self.handle_did_pop_next(i, popped);
                    }
                    seen_top_active_route = true;
                }
                Lifecycle::Idle => {
                    if !seen_top_active_route && let Some(popped) = &popped_route {
                        self.handle_did_pop_next(i, popped);
                    }
                    seen_top_active_route = true;
                    // This route is idle, so we are allowed to remove subsequent (earlier) routes that are waiting
                    // to be removed silently.
                    can_remove_or_add = true;
                }
                Lifecycle::Pop => {
                    self.handle_pop(i);
                    if !seen_top_active_route {
                        if let Some(popped) = &popped_route {
                            self.handle_did_pop_next(i, popped);
                        }
                        popped_route = Some(self.entries[i].route_ref());
                    }
                    let previous = self.route_before(index, Lifecycle::will_be_present);
                    self.observed_deletions.push_back(NavigatorEvent::DidPop {
                        route: self.entries[i].route_ref(),
                        previous: self.ref_at(previous),
                    });
                    if self.entries[i].state == Lifecycle::Dispose {
                        // The pop finished synchronously. This can happen if transition duration is zero.
                        continue;
                    }
                    can_remove_or_add = true;
                }
                Lifecycle::Popping => {
                    // Will exit this state when animation completes.
                }
                Lifecycle::Complete { .. } => {
                    self.handle_complete(i);
                    continue;
                }
                Lifecycle::Remove { replaced } => {
                    // Routes that are not yet added (not installed) exit as if they had never been on the navigator.
                    if !seen_top_active_route && self.entries[i].controller.is_some() {
                        if let Some(popped) = &popped_route {
                            self.handle_did_pop_next(i, popped);
                        }
                        popped_route = None;
                    }
                    let previous_present = self.route_before(index, Lifecycle::will_be_present);
                    let installed = self.entries[i].controller.is_some();
                    self.set_state(i, LifecycleEvent::HandleRemoval { installed });
                    if !replaced {
                        self.observed_deletions
                            .push_back(NavigatorEvent::DidRemove {
                                route: self.entries[i].route_ref(),
                                previous: self.ref_at(previous_present),
                            });
                    }
                    continue;
                }
                Lifecycle::Removing => {
                    // We aren't allowed to remove this route yet.
                    if can_remove_or_add || !has_next {
                        self.set_state(i, LifecycleEvent::Removable);
                        continue;
                    }
                }
                Lifecycle::Dispose => {
                    // Delay disposal until didChangeNext/didChangePrevious have been sent. The entry above stays the
                    // next one.
                    to_be_disposed.push(self.entries.remove(i));
                    index -= 1;
                    continue;
                }
            }
            index -= 1;
            has_next = true;
        }
        self.flush_observer_notifications();
        self.flush_route_announcement();
        let top = self.ref_at(self.last_present());
        if let Some(top) = top.clone()
            && self.last_topmost.as_ref().map(|r| r.id) != Some(top.id)
        {
            self.events.push(NavigatorEvent::DidChangeTop {
                top,
                previous: self.last_topmost.clone(),
            });
        }
        self.last_topmost = top;
        for entry in to_be_disposed {
            self.dispose_entry(entry);
        }
        self.flushing = false;
        // The controller listeners that the flush made due (a push that finished at once, a pop already at 0), as
        // Flutter's `TickerFuture` callbacks run right after it.
        self.settle();
    }

    /// `_flushObserverNotifications`: additions newest first, deletions in order.
    fn flush_observer_notifications(&mut self) {
        while let Some(event) = self.observed_additions.pop() {
            self.events.push(event);
        }
        while let Some(event) = self.observed_deletions.pop_front() {
            self.events.push(event);
        }
    }

    /// `_flushRouteAnnouncement`: `didChangeNext` / `didChangePrevious` to routes whose neighbours changed.
    fn flush_route_announcement(&mut self) {
        for index in (0..self.entries.len()).rev() {
            if !self.entries[index].state.suitable_for_announcement() {
                continue;
            }
            let next = self
                .route_after(index + 1, Lifecycle::suitable_for_transition_animation)
                .map(|i| self.entries[i].id);
            if Announced::Route(next) != self.entries[index].last_announced_next {
                if self.should_announce_change_to_next(index, next) {
                    self.did_change_next(index, next);
                }
                self.entries[index].last_announced_next = Announced::Route(next);
            }
            let previous = self
                .route_before(
                    index as isize - 1,
                    Lifecycle::suitable_for_transition_animation,
                )
                .map(|i| self.entries[i].id);
            if Announced::Route(previous) != self.entries[index].last_announced_previous {
                self.entries[index].last_announced_previous = Announced::Route(previous);
            }
        }
    }

    /// `shouldAnnounceChangeToNext`: do not announce if `next` changes from a just popped route to null. We already
    /// announced this change by calling didPopNext.
    fn should_announce_change_to_next(&self, i: usize, next: Option<RouteId>) -> bool {
        let entry = &self.entries[i];
        !(next.is_none() && entry.last_announced_popped_next == entry.last_announced_next)
    }

    /// `TransitionRoute.install`: the route gets its controller.
    fn install(&mut self, i: usize) {
        let entry = &self.entries[i];
        let (duration, reverse_duration) = entry
            .route
            .durations
            .unwrap_or_else(|| entry.transition.durations());
        let controller = AnimationController::new()
            .with_duration(duration)
            .with_reverse_duration(reverse_duration)
            .with_kind(MotionKind::Route);
        self.entries[i].controller = Some(controller);
        self.log(i, |_| "install".into());
    }

    /// `_RouteEntry.didAdd` with `TransitionRoute.didAdd`: the controller starts at its end.
    fn did_add(&mut self, i: usize, is_new_first: bool) {
        self.install(i);
        if let Some(controller) = self.entries[i].controller.as_mut() {
            controller.set_value(1.);
        }
        self.log(i, |_| "didAdd".into());
        self.set_state(i, LifecycleEvent::DidAdd);
        if is_new_first {
            self.did_change_next(i, None);
        }
    }

    /// `_RouteEntry.handlePush`.
    #[allow(
        clippy::expect_used,
        reason = "install gives every route controller both durations"
    )]
    fn handle_push(
        &mut self,
        i: usize,
        previous: Option<usize>,
        previous_present: Option<usize>,
        is_new_first: bool,
    ) {
        let previous_state = self.entries[i].state;
        self.install(i);
        match previous_state {
            Lifecycle::Push | Lifecycle::PushReplace => {
                self.begin_transition(i, false);
                self.log(i, |_| "didPush".into());
                if let Some(controller) = self.entries[i].controller.as_mut() {
                    controller
                        .forward(None)
                        .expect("install sets the route's durations");
                }
            }
            _ => {
                let old_value = previous.and_then(|p| {
                    self.entries[p]
                        .controller
                        .as_ref()
                        .map(AnimationController::value)
                });
                if let (Some(value), Some(controller)) =
                    (old_value, self.entries[i].controller.as_mut())
                {
                    controller.set_value(value);
                }
                self.log(i, |history| {
                    format!(
                        "didReplace {}",
                        previous
                            .map_or_else(String::new, |p| history.name_of(history.entries[p].id))
                    )
                });
            }
        }
        self.set_state(i, LifecycleEvent::HandlePush);
        if is_new_first {
            self.did_change_next(i, None);
        }
        let route = self.entries[i].route_ref();
        let previous = self.ref_at(previous_present);
        self.observed_additions.push(match previous_state {
            Lifecycle::Replace | Lifecycle::PushReplace => NavigatorEvent::DidReplace {
                new: route,
                old: previous,
            },
            _ => NavigatorEvent::DidPush { route, previous },
        });
    }

    /// `handleDidPopNext` with `TransitionRoute.didPopNext`: the popped route's animation stays the secondary one.
    fn handle_did_pop_next(&mut self, i: usize, popped: &RouteRef) {
        self.log(i, |_| {
            format!(
                "didPopNext {}",
                popped
                    .name
                    .as_ref()
                    .map_or_else(|| format!("{:?}", popped.id), |n| n.to_string())
            )
        });
        self.entries[i].secondary = Some(popped.id);
        self.entries[i].last_announced_popped_next = Announced::Route(Some(popped.id));
    }

    /// `TransitionRoute.didChangeNext`: the next route's animation becomes the secondary one (no train hopping).
    fn did_change_next(&mut self, i: usize, next: Option<RouteId>) {
        self.log(i, |history| {
            format!(
                "didChangeNext {}",
                next.map_or_else(|| "null".into(), |id| history.name_of(id))
            )
        });
        self.entries[i].secondary = next;
    }

    /// `_RouteEntry.handlePop` with `TransitionRoute.didPop`: reverse, complete, `onPopInvokedWithResult(true)`.
    #[allow(
        clippy::expect_used,
        reason = "install gives every route controller both durations"
    )]
    fn handle_pop(&mut self, i: usize) {
        self.set_state(i, LifecycleEvent::HandlePop);
        self.begin_transition(i, true);
        let result = self.entries[i].pending_result.take();
        self.log(i, |_| {
            format!(
                "didPop {}",
                result
                    .as_ref()
                    .and_then(|result| result.downcast_ref::<&str>())
                    .map_or("null", |result| result)
            )
        });
        let dismissed = self.entries[i]
            .controller
            .as_mut()
            .is_some_and(|controller| {
                controller
                    .reverse(None)
                    .expect("install sets the route's durations");
                controller.status().is_dismissed()
            });
        if dismissed {
            // `_handleStatusChanged(dismissed)` → `finalizeRoute`, inline.
            self.set_state(i, LifecycleEvent::Finalize);
        }
        let entry = &mut self.entries[i];
        self.effects.push(Delivery::Popped {
            callback: entry.route.on_pop_invoked.clone(),
            result,
            completer: entry.completer.take(),
        });
    }

    /// `_RouteEntry.handleComplete`.
    fn handle_complete(&mut self, i: usize) {
        let entry = &mut self.entries[i];
        self.effects.push(Delivery::Completed {
            result: entry.pending_result.take(),
            completer: entry.completer.take(),
        });
        self.set_state(i, LifecycleEvent::HandleComplete);
    }

    /// `_disposeRouteEntry`: the entry leaves; an uncompleted pusher sees `None`.
    fn dispose_entry(&mut self, mut entry: Entry) {
        entry.report_transition(true, &mut self.events);
        #[cfg(test)]
        self.trace.push(format!(
            "{}: dispose",
            entry
                .route
                .name
                .as_ref()
                .map_or_else(|| format!("{:?}", entry.id), |n| n.to_string())
        ));
        drop(entry);
    }
}
