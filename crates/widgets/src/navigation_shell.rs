// The navigation per width is ported from flutter/packages packages/flutter_adaptive_scaffold/lib/src/adaptive_scaffold.dart
// @ 6e26197 (`AdaptiveScaffold.build`: `bottomNavigation`, a `standardBottomNavigationBar`, at `smallBreakpoint`;
// `primaryNavigation`, a `standardNavigationRail`, at `mediumBreakpoint` and an extended one from
// `mediumLargeBreakpoint`; one `destinations` list and `selectedIndex` / `onSelectedIndexChange` for all three).
// Copyright 2013 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. The rail's width is Material 3's
// `NavigationRail` minimum, flutter/flutter packages/flutter/lib/src/material/navigation_rail.dart @ 3.50.1
// (`_NavigationRailDefaultsM3.minWidth`, 80: the theme's `nav.rail_width`, which the rail already reads).
//
// Changed: from the mediumLarge breakpoint the extended rail becomes a permanent navigation drawer beside the body
// (owner decision, 2026-12-08), as wide as the Scaffold's modal drawer (Flutter `Drawer`'s `_kWidth`, 304); the
// breakpoints are the size classes' (adaptive.rs). Dropped: the 1 s slide transitions (`transitionDuration`,
// `internalAnimations`): the presentation swaps; the secondary body and `bodyRatio`, `drawerBreakpoint` (an app bar
// with a modal drawer on small desktops), the rail's leading and trailing slots, `groupAlignment`, the large and
// extra-large breakpoints (they keep the drawer).

//! An app's top-level navigation (docs/widgets-navigation-shell.md): one list of destinations shown as a bottom tab
//! bar on a compact window, a navigation rail on a medium one and a permanent sidebar on an expanded one, on a
//! [`Scaffold`] with a fixed body that holds the selected destination's content.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};
use parallax_icons::icon;

use crate::{
    ActiveTheme as _, AppBar, LayoutDirection, NavigationDrawer, NavigationDrawerItem, Scaffold,
    SizeClass, SurfaceTier, TabBar, TabBarItem, TabBarLayout,
};

/// What shows a [`NavigationShell`]'s destinations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShellNavigation {
    /// A [`TabBar`] along the bottom (Material's navigation bar).
    TabBar,
    /// A [`TabBar`] laid out as a rail at the start edge: the neutral look's slim column of icons, or, where the look's
    /// bar is docked, icons over labels, 80 px wide (Material's navigation rail).
    Rail,
    /// A [`NavigationDrawer`] always open at the start edge (Material's standard navigation drawer).
    Sidebar,
}

impl ShellNavigation {
    /// The navigation for a size class (`AdaptiveScaffold`'s per-breakpoint slots). One arm per class: change an arm
    /// to change the shell everywhere.
    pub fn for_class(class: SizeClass) -> Self {
        match class {
            SizeClass::Compact => ShellNavigation::TabBar,
            SizeClass::Medium => ShellNavigation::Rail,
            SizeClass::Expanded => ShellNavigation::Sidebar,
        }
    }
}

type Content = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;

/// The app's handler for the person's choice of destination.
type OnChange = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// One place a [`NavigationShell`] goes: its id, its label (also its accessible name), its icon's name in the
/// parallax-icons set, and how its content is built.
pub struct NavigationDestination {
    id: SharedString,
    label: SharedString,
    icon: SharedString,
    content: Content,
}

impl NavigationDestination {
    /// A destination: `id` keys its content's element state (unique among the shell's destinations), `content` builds
    /// it while it is the selected one.
    pub fn new<E: IntoElement>(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        content: impl FnOnce(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            content: Box::new(move |window, cx| content(window, cx).into_any_element()),
        }
    }
}

/// The app's top-level navigation, controlled: shows destination `selected`, reports the person's choice.
///
/// ```ignore
/// NavigationShell::new("app", self.place)
///     .destination(NavigationDestination::new("inbox", "Inbox", "mail", |_, _| inbox()))
///     .destination(NavigationDestination::new("sent", "Sent", "send", |_, _| sent()))
///     .on_change(cx.listener(|this, place: &usize, _, cx| {
///         this.place = *place;
///         cx.notify();
///     }))
/// ```
///
/// The window's size class picks the navigation ([`ShellNavigation::for_class`]): a bottom tab bar under 600 px, a
/// rail under 840, a sidebar from 840. It is a [`Scaffold`] with a fixed body: each destination's content fills the
/// room beside or above the navigation and scrolls its own parts (a `ScrollView`, a list). Mount it as a window's
/// view inside [`crate::Root`], not inside a scrolling body.
#[derive(IntoElement)]
pub struct NavigationShell {
    id: SharedString,
    selected: usize,
    destinations: Vec<NavigationDestination>,
    on_change: Option<OnChange>,
    app_bar: Option<AppBar>,
    accessibility_label: Option<SharedString>,
    sidebar_width: Option<Pixels>,
}

impl NavigationShell {
    /// A shell keyed `id` showing destination `selected` (clamped to the last one).
    pub fn new(id: impl Into<SharedString>, selected: usize) -> Self {
        Self {
            id: id.into(),
            selected,
            destinations: Vec::new(),
            on_change: None,
            app_bar: None,
            accessibility_label: None,
            sidebar_width: None,
        }
    }

    /// Adds a destination.
    pub fn destination(mut self, destination: NavigationDestination) -> Self {
        self.destinations.push(destination);
        self
    }

    /// Adds destinations.
    pub fn destinations(
        mut self,
        destinations: impl IntoIterator<Item = NavigationDestination>,
    ) -> Self {
        self.destinations.extend(destinations);
        self
    }

    /// Called with the chosen destination's index when the person picks another one. Without it, nothing changes.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// The bar on top, over the navigation and the content.
    pub fn app_bar(mut self, bar: AppBar) -> Self {
        self.app_bar = Some(bar);
        self
    }

    /// The navigation's name screen readers read ("Sections").
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The sidebar's width in place of the theme's drawer width (`theme.layout.scaffold.drawer_width`).
    pub fn sidebar_width(mut self, width: Pixels) -> Self {
        self.sidebar_width = Some(width);
        self
    }
}

impl RenderOnce for NavigationShell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        // The sidebar paints one tier up from the ground the content sits on, as a sheet's drawer does.
        let tier = SurfaceTier::Ground.up();
        let (sidebar_ground, drawer_width) =
            (theme.ground(tier), theme.layout.scaffold.drawer_width);
        let navigation = ShellNavigation::for_class(SizeClass::of_window(window));
        let rtl = LayoutDirection::global(cx).is_rtl();
        let selected = self.selected.min(self.destinations.len().saturating_sub(1));
        // Only a change reaches the app: picking the shown destination again is not one.
        let on_change = self.on_change;
        let on_select = move |ix: usize, window: &mut Window, cx: &mut App| {
            if let Some(on_change) = on_change.as_ref().filter(|_| ix != selected) {
                on_change(&ix, window, cx);
            }
        };

        let mut places = Vec::with_capacity(self.destinations.len());
        let mut content = None;
        for (ix, destination) in self.destinations.into_iter().enumerate() {
            places.push((destination.label, destination.icon));
            if ix == selected {
                content = Some((destination.id, destination.content));
            }
        }
        let body = content.map(|(id, build)| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(build(window, cx))
        });

        let tab_bar =
            |layout: TabBarLayout| {
                TabBar::new(self.id.clone())
                    .layout(layout)
                    .when_some(self.accessibility_label.clone(), |bar, label| {
                        bar.accessibility_label(label)
                    })
                    .items(places.iter().map(|(label, glyph)| {
                        TabBarItem::new(label.clone()).icon(icon(glyph.clone()))
                    }))
                    .selected(selected)
                    .on_select(on_select.clone())
            };
        // (navigation → the bottom bar, what sits at the body's start edge). The rail and the sidebar sit in the
        // Scaffold's fixed frame, which is already clear of the safe area; the bottom bar pads itself.
        let (bottom, side) = match navigation {
            ShellNavigation::TabBar => (Some(tab_bar(TabBarLayout::Bottom)), None),
            ShellNavigation::Rail => (
                None,
                Some(
                    tab_bar(TabBarLayout::Rail)
                        .safe_area(false)
                        .into_any_element(),
                ),
            ),
            ShellNavigation::Sidebar => (
                None,
                Some(
                    NavigationDrawer::new(self.id.clone())
                        .tier(tier)
                        .when_some(self.accessibility_label, |drawer, label| {
                            drawer.accessibility_label(label)
                        })
                        .items(places.into_iter().map(|(label, glyph)| {
                            NavigationDrawerItem::new(label).icon(icon(glyph))
                        }))
                        .selected(selected)
                        .on_select(on_select)
                        .w(self.sidebar_width.unwrap_or(drawer_width))
                        .h_full()
                        .flex_none()
                        .overflow_y_scroll()
                        .bg(sidebar_ground)
                        .into_any_element(),
                ),
            ),
        };
        Scaffold::new(SharedString::from(format!("{}-scaffold", self.id)))
            .fixed()
            .when_some(self.app_bar, |scaffold, bar| scaffold.app_bar(bar))
            .when_some(bottom, |scaffold, bar| scaffold.bottom_bar(bar))
            .child(
                div()
                    .flex()
                    .flex_row()
                    // The start edge is the right in right to left (GPUI does not mirror a flex row).
                    .when(rtl, |row| row.flex_row_reverse())
                    .flex_1()
                    .min_h_0()
                    .children(side)
                    .children(body),
            )
    }
}
