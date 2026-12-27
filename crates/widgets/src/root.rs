// Ported from longbridge/gpui-kit crates/base/src/root.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the text selection layer and its Copy binding, the macOS hit-test forwarder, the test-support frame hook.
// Changed: `Root::read`/`update` return `Error::NoRoot` instead of panicking; `advance_focus` takes a closure, so its
// test scripts the tab order without a thread-local.

//! The window root: application content with an overlay layer above it. Overlays that cover the window (dialogs,
//! sheets, toasts) mount as [`RootPlugin`]s; anchored popups (popovers, menus, tooltips) paint through
//! [`crate::Popup`]. Root also runs Tab and Shift-Tab, keeping focus inside an active [`crate::FocusTrapElement`].
//! See docs/widgets-overlays.md.

use crate::{Error, GlobalState, Modals, StyledExt, TextTokens, Theme};
use gpui::{
    Action, AnyElement, AnyView, App, AppContext, Context, Div, Entity, Global, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Render, SharedString, Stateful, StyleRefinement,
    Styled, Subscription, Window, actions, div, prelude::FluentBuilder as _,
};
use std::{any::TypeId, rc::Rc};

actions!(
    root,
    [
        /// Tab: focus moves to the next tab stop, kept inside an active focus trap.
        Tab,
        /// Shift-Tab: focus moves to the previous tab stop, kept inside an active focus trap.
        TabPrev
    ]
);
pub(crate) const CONTEXT: &str = "Root";

/// Scan at most one cycle of the rendered tab order, preserving containment
/// regardless of how many controls exist behind a modal. GPUI exposes traversal
/// but not candidate enumeration. This scan is synchronous: only the final
/// focus path is published at the next draw, not the background candidates.
pub(crate) fn advance_focus(
    window: &mut Window,
    cx: &mut App,
    mut advance: impl FnMut(&mut Window, &mut App),
) {
    let Some(container) = crate::focus_trap::active_focus_trap(window, cx) else {
        advance(window, cx);
        return;
    };

    advance(window, cx);
    // GPUI's tab order can cycle short of the whole window (a stop whose
    // previous stop is itself), so the walk ends at the first repeated stop,
    // not only on a return to the one it began with.
    let mut visited = Vec::new();
    while !container.contains_focused(window, cx) {
        let focused = window.focused(cx);
        if visited.contains(&focused) {
            // No tab stop in the trap is reachable. Its own handle remains a
            // safe focus target even when excluded from ordinary tab order.
            container.focus(window, cx);
            break;
        }
        visited.push(focused);
        advance(window, cx);
    }
}

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Tab, Some(CONTEXT)),
        KeyBinding::new("shift-tab", TabPrev, Some(CONTEXT)),
    ]);
}

/// A presentation layer's retained, per-window facilities.
///
/// Register during explicit application initialization, before creating windows.
/// The view renders above application content. Base owns the root regardless of
/// which plugins are registered; Cargo features never select its type.
///
/// On every root render, each plugin participates in three stages:
///
/// 1. [`RootPlugin::prepare`] synchronizes window state before elements are built.
/// 2. [`RootPlugin::style`] supplies defaults for the root surface.
/// 3. [`RootPlugin::decorate`] wraps the completed surface in presentation owned
///    by the plugin.
///
/// The plugin's [`Render`] output is mounted as an overlay above application
/// content. Plugins and their overlays are processed in registration order, so
/// later plugins appear above earlier ones. Notify the plugin entity after its
/// state changes to render the root again; `prepare` and `style` must not notify,
/// because they run during that render.
///
/// Factories are captured when a root is created, so registration affects only
/// future windows.
pub trait RootPlugin: Render + Sized {
    /// Synchronize settings derived from this plugin with the window.
    ///
    /// This runs before the root surface and plugin overlays are built. It is
    /// intended for window-scoped state such as rem size or the active text
    /// selection scope, not for producing elements.
    fn prepare(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    /// Apply this plugin's default styles directly to the root surface.
    ///
    /// Styles set on the [`Root`] instance are refined onto the surface after
    /// this hook and therefore take precedence over plugin defaults.
    fn style(&self, _surface: &mut Stateful<Div>, _window: &mut Window, _cx: &mut App) {}

    /// Add presentation around the completed root surface.
    ///
    /// This runs after plugin defaults and instance styles have been applied.
    /// Return `surface` unchanged when no outer presentation is needed. Typical
    /// uses include client-side window borders or another structural wrapper.
    /// `root` provides read-only access to the root and its application view.
    fn decorate(
        &self,
        surface: AnyElement,
        _root: &Root,
        _window: &mut Window,
        _cx: &mut App,
    ) -> impl IntoElement {
        surface
    }

    /// Whether this plugin's overlay currently presents anything, such as an
    /// open dialog or a visible toast.
    ///
    /// While the GPUI Inspector is picking, every element is pickable, so an
    /// empty full-window overlay would cover the application content. Root
    /// collapses the overlay container of a plugin that returns `false` during
    /// picking only; normal rendering and hit testing are unaffected. The
    /// default keeps the overlay in place.
    fn has_open_layers(&self, _cx: &App) -> bool {
        true
    }
}

type PluginFactory = Rc<dyn Fn(&mut Window, &mut Context<Root>) -> Plugin>;
type Prepare = Rc<dyn Fn(&mut Window, &mut App)>;
type SurfaceStyle = Rc<dyn Fn(&mut Stateful<Div>, &mut Window, &mut App)>;
type Decorate = Rc<dyn Fn(AnyElement, &Root, &mut Window, &mut App) -> AnyElement>;
type HasOpenLayers = Rc<dyn Fn(&App) -> bool>;
#[derive(Default)]
struct PluginRegistry(Vec<(TypeId, PluginFactory)>);
impl Global for PluginRegistry {}
struct Plugin {
    view: AnyView,
    prepare: Prepare,
    style: SurfaceStyle,
    decorate: Decorate,
    has_open_layers: HasOpenLayers,
}

/// The window's content and overlay host, independent of any styled component library.
pub struct Root {
    view: AnyView,
    style: StyleRefinement,
    plugins: Vec<Plugin>,
    /// Runs Tab, Shift-Tab and, in debug builds, the layout inspector's toggle while nothing in the
    /// window is focused. GPUI
    /// dispatches a keystroke from the focused element, or from the window's
    /// root element when nothing is focused, which is above the root's key
    /// context, so the bindings below match nothing there.
    _unfocused_tab: Subscription,
    /// The theme's text tokens last seen and the families they resolved to: the text system's family list is read
    /// again only when the theme's families or fallbacks change.
    font: Option<(TextTokens, Fonts)>,
}

/// The families a window's text is set in, each one the text system has.
#[derive(Clone)]
struct Fonts {
    /// Every text's ([`TextTokens::usable_family`]); `None`: GPUI's.
    family: Option<SharedString>,
    /// Monospaced text's ([`TextTokens::usable_mono`]); `None`: the window's family.
    mono: Option<SharedString>,
}

impl Root {
    /// Register a presentation plugin once per application. Re-registering its
    /// type replaces the factory for future windows rather than mounting it twice.
    pub fn register_plugin<V: RootPlugin>(
        cx: &mut App,
        build: fn(&mut Window, &mut Context<V>) -> V,
    ) {
        if !cx.has_global::<PluginRegistry>() {
            cx.set_global(PluginRegistry::default());
        }
        let factory: PluginFactory = Rc::new(move |window, cx| {
            let entity = cx.new(|cx| build(window, cx));
            let root = cx.weak_entity();
            let observed = entity.clone();
            // Plugin construction can enqueue notifications. Observe only after
            // that effect cycle so mounting a Root does not immediately render
            // application content a second time.
            cx.defer(move |cx| {
                cx.observe(&observed, move |_, cx| {
                    let _ = root.update(cx, |_, cx| cx.notify());
                })
                .detach();
            });
            let prepare = entity.clone();
            let style = entity.clone();
            let decorate = entity.clone();
            let has_open_layers = entity.clone();
            Plugin {
                view: entity.into(),
                prepare: Rc::new(move |window, cx| {
                    prepare.update(cx, |state, cx| state.prepare(window, cx))
                }),
                style: Rc::new(move |surface, window, cx| {
                    style.update(cx, |state, cx| state.style(surface, window, cx))
                }),
                decorate: Rc::new(move |surface, root, window, cx| {
                    decorate.update(cx, |state, cx| {
                        state.decorate(surface, root, window, cx).into_any_element()
                    })
                }),
                has_open_layers: Rc::new(move |cx| has_open_layers.read(cx).has_open_layers(cx)),
            }
        });
        let plugins = &mut cx.global_mut::<PluginRegistry>().0;
        if let Some(entry) = plugins.iter_mut().find(|(id, _)| *id == TypeId::of::<V>()) {
            entry.1 = factory;
        } else {
            plugins.push((TypeId::of::<V>(), factory));
        }
    }

    /// A root around `view`, with every registered [`RootPlugin`] built for this window.
    pub fn new(view: impl Into<AnyView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let factories = cx
            .try_global::<PluginRegistry>()
            .map(|e| e.0.clone())
            .unwrap_or_default();
        let window_handle = window.window_handle();
        let unfocused_tab = cx.observe_keystrokes(move |_, event, window, cx| {
            // Only a key no binding took, in this window, with nothing focused.
            if event.action.is_some()
                || window.window_handle() != window_handle
                || window.focused(cx).is_some()
            {
                return;
            }
            let bound_to = |action: &dyn Action, cx: &App| {
                cx.key_bindings()
                    .borrow()
                    .bindings_for_action(action)
                    .any(|binding| {
                        binding.match_keystrokes(std::slice::from_ref(&event.keystroke))
                            == Some(false)
                    })
            };
            if bound_to(&Tab, cx) {
                advance_focus(window, cx, Window::focus_next);
            } else if bound_to(&TabPrev, cx) {
                advance_focus(window, cx, Window::focus_prev);
            }
            #[cfg(any(debug_assertions, feature = "inspector"))]
            if bound_to(&crate::inspector::ToggleInspector, cx) {
                crate::inspector::toggle(window, cx);
            }
        });
        Self {
            view: view.into(),
            style: StyleRefinement::default(),
            plugins: factories
                .into_iter()
                .map(|(_, build)| build(window, cx))
                .collect(),
            _unfocused_tab: unfocused_tab,
            font: None,
        }
    }

    /// The original application content entity.
    pub fn view(&self) -> &AnyView {
        &self.view
    }

    /// Find a presentation plugin owned by this window.
    pub fn plugin<V: RootPlugin>(&self) -> Option<Entity<V>> {
        self.plugins
            .iter()
            .find_map(|entry| entry.view.clone().downcast::<V>().ok())
    }

    /// The family this window's text is set in, for what is drawn outside the root; `None`: GPUI's.
    #[cfg(any(debug_assertions, feature = "inspector"))]
    pub(crate) fn family(&self) -> Option<&SharedString> {
        self.font.as_ref()?.1.family.as_ref()
    }

    /// The monospaced family this window's text system has ([`TextTokens::mono_families`]), `None` before the first
    /// frame or when it has none: [`Text::mono`](crate::Text::mono) then keeps the window's family.
    pub(crate) fn mono_family(&self) -> Option<&SharedString> {
        self.font
            .as_ref()
            .and_then(|(_, fonts)| fonts.mono.as_ref())
    }

    /// The window's root, or [`Error::NoRoot`] when its root view is not a `Root`.
    pub fn read<'a>(window: &'a Window, cx: &'a App) -> Result<&'a Self, Error> {
        let root = window.root::<Self>().flatten().ok_or(Error::NoRoot)?;
        Ok(root.read(cx))
    }

    /// Whether something of the widgets' covers the window's content: a dialog, sheet or drawer, until it has left the
    /// screen, or an open popover, menu or select. Toasts and tooltips don't count. For what GPUI can't paint over (an
    /// OS view above it), which must step back meanwhile.
    pub fn overlay_shown(window: &Window, cx: &App) -> bool {
        GlobalState::is_in_deferred_context(cx)
            || Self::read(window, cx)
                .ok()
                .and_then(|root| root.plugin::<Modals>())
                .is_some_and(|modals| modals.read(cx).has_open_layers(cx))
    }

    /// Updates the window's root, or [`Error::NoRoot`] when its root view is not a `Root`.
    pub fn update<R>(
        window: &mut Window,
        cx: &mut App,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) -> R,
    ) -> Result<R, Error> {
        let root = window.root::<Self>().flatten().ok_or(Error::NoRoot)?;
        Ok(root.update(cx, |root, cx| f(root, window, cx)))
    }
    fn on_action_tab(&mut self, _: &Tab, window: &mut Window, cx: &mut Context<Self>) {
        advance_focus(window, cx, Window::focus_next);
    }

    fn on_action_tab_prev(&mut self, _: &TabPrev, window: &mut Window, cx: &mut Context<Self>) {
        advance_focus(window, cx, Window::focus_prev);
    }
}
impl Styled for Root {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for plugin in &self.plugins {
            (plugin.prepare)(window, cx);
        }
        let picking = window.is_inspector_picking(cx);
        // The theme's font family and fallbacks, inherited by every widget and the app's text (none: GPUI's), the
        // family one the text system resolves.
        let text = Theme::try_global(cx).ok().map(|theme| theme.text.clone());
        let fallbacks = text.as_ref().and_then(|text| text.font_fallbacks.clone());
        let family = match (&self.font, text) {
            (Some((seen, fonts)), Some(text))
                if seen.font_family == text.font_family
                    && seen.font_fallbacks == text.font_fallbacks
                    && seen.mono_families == text.mono_families =>
            {
                fonts.family.clone()
            }
            (_, Some(text)) => {
                let have = window.text_system().all_font_names();
                let fonts = Fonts {
                    family: text.usable_family(&have),
                    mono: text.usable_mono(&have),
                };
                let family = fonts.family.clone();
                self.font = Some((text, fonts));
                family
            }
            (_, None) => None,
        };
        let content = div()
            .id("root")
            .key_context(CONTEXT)
            .when_some(family, |this, family| this.font_family(family))
            .when_some(fallbacks, |mut this, fallbacks| {
                this.text_style().font_fallbacks = Some(fallbacks);
                this
            })
            .on_action(cx.listener(Self::on_action_tab))
            .on_action(cx.listener(Self::on_action_tab_prev))
            .relative()
            .size_full()
            .child(self.view.clone())
            .children(self.plugins.iter().map(|plugin| {
                // An idle overlay collapses while the Inspector picks, so the
                // pick reaches application content rather than its container.
                let collapse = picking && !(plugin.has_open_layers)(cx);
                div()
                    .absolute()
                    .map(|this| {
                        if collapse {
                            this.size_0()
                        } else {
                            this.inset_0()
                        }
                    })
                    .child(plugin.view.clone())
            }));
        // The layout inspector's toggle while something in the window is focused (docs/inspector.md).
        #[cfg(any(debug_assertions, feature = "inspector"))]
        let content = content.on_action(|_: &crate::inspector::ToggleInspector, window, cx| {
            crate::inspector::toggle(window, cx)
        });
        #[cfg(debug_assertions)]
        let content = content.children(crate::dev::notice(cx));
        let mut content = content;
        for plugin in &self.plugins {
            (plugin.style)(&mut content, window, cx);
        }
        let mut content = content.refine_style(&self.style).into_any_element();
        for plugin in &self.plugins {
            content = (plugin.decorate)(content, self, window, cx);
        }
        content
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FocusTrapElement as _;
    use crate::test_support::init_with_theme;
    use gpui::{FocusHandle, Focusable as _, Subscription, TestAppContext, VisualTestContext, px};
    use std::cell::Cell;

    struct TrapContent {
        background: Vec<FocusHandle>,
        container: FocusHandle,
        controls: Vec<FocusHandle>,
        _focus_subscriptions: Vec<Subscription>,
    }

    impl Render for TrapContent {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .tab_group()
                .size_full()
                .children(self.background.iter().enumerate().map(|(index, handle)| {
                    div()
                        .id(("background", index))
                        .track_focus(handle)
                        .tab_index(0)
                        .size(px(1.))
                }))
                .child(
                    div()
                        .id("trap")
                        .track_focus(&self.container)
                        .tab_stop(false)
                        .children(self.controls.iter().enumerate().map(|(index, handle)| {
                            div()
                                .id(("control", index))
                                .track_focus(handle)
                                .tab_index(0)
                                .size(px(1.))
                        }))
                        .focus_trap("modal", &self.container),
                )
        }
    }

    fn trap_harness(
        cx: &mut TestAppContext,
        control_count: usize,
    ) -> (
        VisualTestContext,
        FocusHandle,
        Vec<FocusHandle>,
        Vec<FocusHandle>,
        Rc<Cell<usize>>,
    ) {
        cx.update(init_with_theme);
        let (container, controls, background) = cx.update(|cx| {
            (
                cx.focus_handle(),
                (0..control_count)
                    .map(|_| cx.focus_handle().tab_stop(true))
                    .collect::<Vec<_>>(),
                // Regression: traversing past the modal must cross more than
                // the former 100-attempt limit before reaching its other end.
                (0..256)
                    .map(|_| cx.focus_handle().tab_stop(true))
                    .collect::<Vec<_>>(),
            )
        });
        let background_focuses = Rc::new(Cell::new(0));
        let (_, mut cx) = cx.add_window_view({
            let container = container.clone();
            let controls = controls.clone();
            let background = background.clone();
            let background_focuses = background_focuses.clone();
            move |window, cx| {
                let content = cx.new(|cx| {
                    let subscriptions = background
                        .iter()
                        .map(|handle| {
                            let focuses = background_focuses.clone();
                            cx.on_focus(handle, window, move |_, _, _| {
                                focuses.set(focuses.get() + 1)
                            })
                        })
                        .collect();
                    TrapContent {
                        background,
                        container,
                        controls,
                        _focus_subscriptions: subscriptions,
                    }
                });
                Root::new(content, window, cx)
            }
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (cx, container, controls, background, background_focuses)
    }

    fn assert_trapped_focus(
        cx: &mut VisualTestContext,
        container: &FocusHandle,
        expected: &FocusHandle,
    ) {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(window.focused(cx).as_ref(), Some(expected));
            assert!(container.contains_focused(window, cx));
        });
    }

    #[gpui::test]
    fn focus_trap_wraps_forward_past_more_than_100_background_stops(cx: &mut TestAppContext) {
        let (ref mut cx, container, controls, _, background_focuses) = trap_harness(cx, 2);
        cx.update(|window, cx| {
            controls[1].focus(window, cx);
            window.draw(cx).clear(cx);
        });

        cx.dispatch_action(Tab);
        assert_trapped_focus(cx, &container, &controls[0]);
        cx.dispatch_action(Tab);
        assert_trapped_focus(cx, &container, &controls[1]);
        assert_eq!(background_focuses.get(), 0);
    }

    #[gpui::test]
    fn focus_trap_wraps_backward_past_more_than_100_background_stops(cx: &mut TestAppContext) {
        let (ref mut cx, container, controls, _, background_focuses) = trap_harness(cx, 2);
        cx.update(|window, cx| {
            controls[0].focus(window, cx);
            window.draw(cx).clear(cx);
        });

        cx.dispatch_action(TabPrev);
        assert_trapped_focus(cx, &container, &controls[1]);
        cx.dispatch_action(TabPrev);
        assert_trapped_focus(cx, &container, &controls[0]);
        assert_eq!(background_focuses.get(), 0);
    }

    #[gpui::test]
    fn focus_trap_without_tab_stops_keeps_its_container_focused(cx: &mut TestAppContext) {
        let (ref mut cx, container, _, _, background_focuses) = trap_harness(cx, 0);
        cx.update(|window, cx| {
            container.focus(window, cx);
            window.draw(cx).clear(cx);
        });

        cx.dispatch_action(Tab);
        assert_trapped_focus(cx, &container, &container);
        cx.dispatch_action(TabPrev);
        assert_trapped_focus(cx, &container, &container);
        assert_eq!(background_focuses.get(), 0);
    }

    #[gpui::test]
    fn focus_trap_search_ends_at_a_short_cycle_on_its_container(cx: &mut TestAppContext) {
        let (ref mut cx, container, controls, background, _) = trap_harness(cx, 2);
        cx.update(|window, cx| {
            controls[0].focus(window, cx);
            window.draw(cx).clear(cx);
        });
        // A tab order in which the second stop is its own neighbor never
        // returns to the first. Popped from the end: first, second, second.
        let (first, second) = (background[0].clone(), background[1].clone());
        let mut stops = vec![second.clone(), second, first];

        // Moves focus to the next scripted stop, in place of `focus_prev`. Running
        // out fails the test, so a search that never stops cannot hang it.
        cx.update(|window, cx| {
            advance_focus(window, cx, |window, cx| {
                stops
                    .pop()
                    .expect("the search kept advancing after a stop repeated")
                    .focus(window, cx)
            })
        });
        assert_trapped_focus(cx, &container, &container);
        assert!(stops.is_empty());
    }

    #[gpui::test]
    fn inactive_focus_trap_does_not_capture_background_navigation(cx: &mut TestAppContext) {
        let (ref mut cx, _, _, background, background_focuses) = trap_harness(cx, 2);
        cx.update(|window, cx| {
            background[0].focus(window, cx);
            window.draw(cx).clear(cx);
        });
        // Prove that the observers used by the containment regressions really
        // receive native focus notifications when a background control is used.
        assert_eq!(background_focuses.get(), 1);

        cx.dispatch_action(Tab);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(window.focused(cx), Some(background[1].clone()));
        });
        cx.dispatch_action(TabPrev);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(window.focused(cx), Some(background[0].clone()));
        });
        assert_eq!(background_focuses.get(), 3);
    }

    struct Content;
    impl Render for Content {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    struct Layer;
    impl Render for Layer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    impl RootPlugin for Layer {}
    fn layer(_: &mut Window, _: &mut Context<Layer>) -> Layer {
        Layer
    }

    #[gpui::test]
    fn plugin_registration_is_idempotent_and_state_is_per_window(cx: &mut TestAppContext) {
        cx.update(|cx| {
            init_with_theme(cx);
            Root::register_plugin(cx, layer);
            Root::register_plugin(cx, layer);
        });
        let mut ids = Vec::new();
        for _ in 0..2 {
            let (root, _) = cx.add_window_view(|window, cx| {
                let content = cx.new(|_| Content);
                Root::new(content, window, cx)
            });
            let id = root.read_with(cx, |root, _| {
                // Once, beside the layers `init` registers (tooltips, dialogs).
                let layers = root.plugins.iter();
                let mounted =
                    layers.filter(|plugin| plugin.view.clone().downcast::<Layer>().is_ok());
                assert_eq!(mounted.count(), 1);
                root.plugin::<Layer>()
                    .expect("the plugin is mounted")
                    .entity_id()
            });
            ids.push(id);
        }
        assert_ne!(ids[0], ids[1]);
    }

    mod nested_traps {
        use super::*;

        struct NestedTraps {
            containers: Vec<FocusHandle>,
            controls: Vec<[FocusHandle; 2]>,
            depth: usize,
        }

        impl Render for NestedTraps {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut child = div().into_any_element();
                for index in (0..self.depth).rev() {
                    let control = |side: usize| {
                        div()
                            .id(("nested-control", index * 2 + side))
                            .track_focus(&self.controls[index][side])
                            .tab_index(0)
                            .size(px(10.))
                    };
                    child = div()
                        .tab_stop(false)
                        .child(control(0))
                        .child(child)
                        .child(control(1))
                        .focus_trap(("nested-trap", index), &self.containers[index])
                        .into_any_element();
                }
                div().tab_group().size_full().child(child)
            }
        }

        #[gpui::test]
        fn nested_traps_keep_the_innermost_scope_across_close_and_reopen(cx: &mut TestAppContext) {
            cx.update(init_with_theme);
            let (containers, controls) = cx.update(|cx| {
                (
                    (0..6).map(|_| cx.focus_handle()).collect::<Vec<_>>(),
                    (0..6)
                        .map(|_| {
                            [
                                cx.focus_handle().tab_stop(true),
                                cx.focus_handle().tab_stop(true),
                            ]
                        })
                        .collect::<Vec<_>>(),
                )
            });
            let (root, ref mut cx) = cx.add_window_view({
                let containers = containers.clone();
                let controls = controls.clone();
                move |window, cx| {
                    let view = cx.new(|_| NestedTraps {
                        containers,
                        controls,
                        depth: 6,
                    });
                    Root::new(view, window, cx)
                }
            });
            let view = root.read_with(cx, |root, _| {
                root.view
                    .clone()
                    .downcast::<NestedTraps>()
                    .expect("the root's view")
            });

            // Retain every container handle while inner scopes disappear and
            // return. Rendered containment, not registration order or ownership
            // lifetime, must decide which remaining scope handles Tab.
            for depth in [6, 5, 4, 3, 2, 1, 2, 3, 4, 5, 6] {
                view.update(cx, |view, cx| {
                    view.depth = depth;
                    cx.notify();
                });
                let index = depth - 1;
                cx.update(|window, cx| {
                    controls[index][1].focus(window, cx);
                    window.draw(cx).clear(cx);
                });
                cx.dispatch_action(Tab);
                assert_trapped_focus(cx, &containers[index], &controls[index][0]);
                cx.dispatch_action(TabPrev);
                assert_trapped_focus(cx, &containers[index], &controls[index][1]);
            }
        }
    }
    struct BottomBarDemo {
        bar: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    }

    impl Render for BottomBarDemo {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let bar = self.bar.clone();
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(div().flex_1().w_full())
                .child(
                    div().h(px(40.)).w_full().child(
                        gpui::canvas(move |bounds, _, _| bar.set(Some(bounds)), |_, _, _, _| {})
                            .size_full(),
                    ),
                )
        }
    }

    /// #3857: a `size_full` view inside `Root` fills the window height, so a
    /// bar at the end of a column sits at the window's bottom edge.
    #[gpui::test]
    fn size_full_view_fills_window_height(cx: &mut TestAppContext) {
        cx.update(init_with_theme);
        let bar = Rc::new(Cell::new(None));
        let (_, ref mut cx) = cx.add_window_view({
            let bar = bar.clone();
            move |window, cx| {
                let view = cx.new(|_| BottomBarDemo { bar });
                Root::new(view, window, cx)
            }
        });
        let viewport = cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.viewport_size()
        });
        let bounds = bar.get().expect("bar painted");
        assert_eq!(
            bounds.bottom(),
            viewport.height,
            "bar at {bounds:?}, viewport {viewport:?}"
        );
    }

    /// Which open dropdown a trap holds.
    #[derive(Clone, Copy, Debug)]
    enum Dropdown {
        Menu,
        Select,
        Combobox,
    }

    /// A background stop, then a modal trap holding a dropdown and one more control.
    struct DropdownInTrap {
        background: FocusHandle,
        container: FocusHandle,
        trigger: FocusHandle,
        other: FocusHandle,
        select: Entity<crate::SelectState>,
        combobox: Entity<crate::ComboboxState>,
        kind: Dropdown,
    }

    impl Render for DropdownInTrap {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use crate::MenuBuilder as _;
            let dropdown = match self.kind {
                Dropdown::Menu => crate::DropdownMenu::new("menu")
                    .trigger(
                        crate::Button::new("menu-button")
                            .track_focus(&self.trigger)
                            .child("Edit"),
                    )
                    .items([crate::MenuItem::new("Cut"), crate::MenuItem::new("Paste")])
                    .into_any_element(),
                Dropdown::Select => crate::Select::new("select", &self.select).into_any_element(),
                Dropdown::Combobox => {
                    crate::Combobox::new("combobox", &self.combobox).into_any_element()
                }
            };
            div()
                .tab_group()
                .size_full()
                .child(
                    div()
                        .id("background")
                        .track_focus(&self.background)
                        .tab_index(0)
                        .size(px(1.)),
                )
                .child(
                    div()
                        .id("trap")
                        .track_focus(&self.container)
                        .tab_stop(false)
                        .child(dropdown)
                        .child(
                            div()
                                .id("other")
                                .track_focus(&self.other)
                                .tab_index(0)
                                .size(px(1.)),
                        )
                        .focus_trap("modal", &self.container),
                )
        }
    }

    /// Review A2 #1: Tab or Shift+Tab in an open menu, select or combobox inside a modal trap closes it and keeps
    /// focus in the trap (Root's `advance_focus`), instead of reaching the page behind.
    #[gpui::test]
    fn tab_in_an_open_dropdown_stays_in_the_focus_trap(cx: &mut TestAppContext) {
        cx.update(init_with_theme);
        let rows = [
            (Dropdown::Menu, "tab"),
            (Dropdown::Menu, "shift-tab"),
            (Dropdown::Select, "tab"),
            (Dropdown::Select, "shift-tab"),
            (Dropdown::Combobox, "tab"),
            (Dropdown::Combobox, "shift-tab"),
        ];
        for (kind, key) in rows {
            let (view, ref mut cx) = cx.add_window_view(move |window, cx| {
                let content = cx.new(|cx| DropdownInTrap {
                    background: cx.focus_handle().tab_stop(true),
                    container: cx.focus_handle(),
                    trigger: cx.focus_handle(),
                    other: cx.focus_handle().tab_stop(true),
                    select: cx.new(|cx| {
                        crate::SelectState::new(
                            vec![
                                crate::SelectItem::new("Apple"),
                                crate::SelectItem::new("Pear"),
                            ],
                            None,
                            cx,
                        )
                    }),
                    combobox: cx.new(|cx| {
                        crate::ComboboxState::new(
                            vec![
                                crate::SelectItem::new("Rust"),
                                crate::SelectItem::new("Ruby"),
                            ],
                            None,
                            |cx| crate::text_field::TextField::new("field", cx),
                            window,
                            cx,
                        )
                    }),
                    kind,
                });
                Root::new(content, window, cx)
            });
            cx.update(|window, _| window.activate_window());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let content = view.read_with(cx, |root, _| root.view.clone());
            let content: Entity<DropdownInTrap> = content.downcast().expect("the trap view");
            let focus = content.read_with(cx, |this, cx| match this.kind {
                Dropdown::Menu => this.trigger.clone(),
                Dropdown::Select => this.select.focus_handle(cx),
                Dropdown::Combobox => this.combobox.focus_handle(cx),
            });
            cx.update(|window, cx| window.focus(&focus, cx));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            crate::button::tests::press(cx, "down");
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            crate::button::tests::press(cx, key);
            cx.run_until_parked();
            let (container, background) = content.read_with(cx, |this, _| {
                (this.container.clone(), this.background.clone())
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                assert!(
                    container.contains_focused(window, cx),
                    "{kind:?} {key}: focus left the trap"
                );
                assert!(!background.is_focused(window), "{kind:?} {key}");
            });
        }
    }
}
