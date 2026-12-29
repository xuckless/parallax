// The wide rail (`TabBarLayout::WideRail`) is ported from androidx/androidx
// compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt @
// 5086ec67fb0ed9263046241f1efff502af9cf5ba (material3 1.5): `WideNavigationRailLayout`'s collapsed and expanded widths
// with the width animating between them, the header spacing and the expanded item's height and padding, from
// tokens/NavigationRail{Collapsed,Expanded,HorizontalItem,BaselineItem}Tokens.kt. Copyright 2024 The Android Open
// Source Project. Apache-2.0, see third_party/androidx/LICENSE. Dropped: the modal rail, the expanded width growing to
// the widest item, arrangements other than top (third_party/androidx/PORTED.md). Changed from Material 3: the
// selected pill slides between items on two edges (leading faster) instead of growing from its centre (owner choice,
// 2026-12-10).

//! A bottom tab bar (navigation bar) or navigation rail, and [`TabStacks`]: one navigator per tab, each keeping its
//! pages while another tab shows, re-selecting the shown tab popping it to its root. Behaviour after Flutter's
//! `CupertinoTabBar` and `CupertinoTabScaffold`, Material 3's `NavigationBar` and `NavigationRail`, and React
//! Navigation's bottom tabs (MIT, reference only: no code copied); keyboard per WAI-ARIA APG Tabs through roving.rs.
//! The wide rail is Material 3 Expressive's `WideNavigationRail`. See docs/widgets-navigation.md and
//! docs/widgets-wide-rail.md.

use std::rc::Rc;

use gpui::{
    Along, AnyElement, App, AppContext as _, Axis, Bounds, Context, Div, Edges, Entity,
    FocusHandle, Hsla, InteractiveElement, Interactivity, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Pixels, Render, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, accesskit, div, point,
    prelude::FluentBuilder as _, px,
};
use parallax_icons::{Icon, IconOverride};
use parallax_motion::{
    Lerp as _, Motion, Transition,
    chain::Look,
    navigator::{FocusScope, Navigator, Route, may_move_focus},
    span::{self, Span},
};

use crate::{
    ActiveTheme as _, ControlSize, Customize, Expansion, ListTokens, Material, MotionTokens,
    SizeTokens, State, StyleSheet, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    glass::{held_material, held_shadows, scroll_edge_material},
    glass_motion::{GlassSpring, draws_glass, glass_transition, in_flight, press_growth},
    ink::pressable,
    measure::measure,
    part_draw::{RingPlace, focus_ring, focus_visible, key_fill, key_visible},
    part_style::{Pointer, apply_part, focus_and_press},
    pointer::hover_by_touch,
    roving::{self, Arrows, Slot},
    scroll_link::{ScrollBehavior, ScrollLink, ScrollSource},
    tabs::Activation,
    theme_text::Typeset as _,
    theme_tokens::{ItemMark, MaterialExt as _, TabBarShape, TabBarTransitions},
    toggle_control::ThumbMotion,
};

/// The pill's lens landing: a tab bar's movements are its own (the owner's, 2026-12-29).
const LAND: GlassSpring = GlassSpring::new(37.5, 1.);

type PageOver = Box<dyn FnOnce(Edges<Pixels>, &mut Window, &mut App) -> AnyElement>;
pub(crate) type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A tab bar's pieces, for [`TabBar::part`] and [`TabBar::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TabBarPart {
    /// The bar, safe area included: background, top border (a rail's end border).
    Root,
    /// Each item: its hit area, layout of icon and label.
    Item,
    /// The box around an item's icon (the selected item's pill sits behind it).
    Icon,
    /// An item's label.
    Label,
    /// The badge over an item's icon.
    Badge,
    /// The pill behind the selected item's icon (on an expanded wide rail, behind its icon and label).
    Indicator,
    /// The box around a rail's header ([`TabBar::header`]).
    Header,
}

/// How a tab bar lays its items out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TabBarLayout {
    /// By the window's width, the default: at the bottom of a compact one, at the start side of a wider one. Only the neutral look's floating bar goes to the side, and only where
    /// something places it (a [`crate::Scaffold`], [`TabBar::over`]); any other is [`TabBarLayout::Bottom`]. In a
    /// window too low for the column the bar stays at the bottom.
    ByWidth,
    /// A bar along the bottom edge (Material's `NavigationBar`), whatever the width.
    Bottom,
    /// The neutral look's floating bar at the start side whatever the width; in a look whose bar
    /// is docked, [`TabBarLayout::Rail`].
    Side,
    /// A narrow column at the start edge, each icon over its label (Material's `NavigationRail`).
    Rail,
    /// Material 3 Expressive's `WideNavigationRail`: collapsed, a column like `Rail`; expanded, wider, each label
    /// beside its icon. A change animates the width.
    WideRail(Expansion),
}

impl TabBarLayout {
    /// Whether the items stand in a column at the start edge.
    fn is_rail(self) -> bool {
        match self {
            TabBarLayout::ByWidth | TabBarLayout::Bottom => false,
            TabBarLayout::Side | TabBarLayout::Rail | TabBarLayout::WideRail(_) => true,
        }
    }
}

/// How an item stands: its icon over its label (a bar, a rail, a collapsed wide rail) or beside it (an expanded wide
/// rail). Chosen once from the [`TabBarLayout`]; each piece of an item matches on it.
#[derive(Clone, Copy)]
enum ItemLayout {
    Stacked,
    Beside,
}

/// One destination of a [`TabBar`] or a [`crate::NavigationDrawer`]: what both rows share, so their semantics and
/// states never drift apart. A tab node with its name, description, selection and place in the set; one roving Tab
/// stop; a click that selects; ink by selection; the focus ring, the part's rows and the press ink.
pub(crate) struct Destination<'a, P> {
    pub(crate) id: SharedString,
    pub(crate) label: SharedString,
    pub(crate) description: Option<SharedString>,
    pub(crate) ix: usize,
    pub(crate) count: usize,
    pub(crate) selected: bool,
    pub(crate) disabled: bool,
    pub(crate) handle: FocusHandle,
    pub(crate) tab_stop: bool,
    pub(crate) on_select: Option<SelectHandler>,
    /// The row's and its focus ring's corner radius.
    pub(crate) corner: Pixels,
    pub(crate) parts: &'a StyleSheet<P>,
    pub(crate) part: P,
    /// The pressed and hovered looks under the part's rows (none on a disabled destination).
    pub(crate) press: Option<StyleRefinement>,
    pub(crate) hover: Option<StyleRefinement>,
}

impl<P: Copy + Eq> Destination<'_, P> {
    /// The row. `content` lays it out and adds its children, given the destination's states for its own parts; the
    /// focus ring, the part's rows and the ink go on top.
    pub(crate) fn render(
        self,
        window: &mut Window,
        cx: &mut App,
        content: impl FnOnce(Stateful<Div>, &[State]) -> Stateful<Div>,
    ) -> AnyElement {
        let Destination {
            id,
            label,
            description,
            ix,
            count,
            selected,
            disabled,
            handle,
            tab_stop,
            on_select,
            corner,
            parts,
            part,
            press,
            hover,
        } = self;
        let states = destination_states(selected, disabled);
        let colors = cx.theme().colors;
        let ink = match (disabled, selected) {
            (true, _) => colors.disabled_foreground,
            (false, true) => colors.foreground,
            (false, false) => colors.muted_foreground,
        };
        let shown = focus_visible(&handle, window);
        let keyed = hover
            .clone()
            .or_else(|| press.clone())
            .and_then(|hover| key_fill(cx.theme(), hover));
        let pointer: Vec<_> = focus_and_press(keyed, press)
            .into_iter()
            .chain(hover.map(|hover| (State::Hovered, Pointer::Hover, hover)))
            .collect();
        let focused = handle.is_focused(window);
        let row = div()
            .id(id.clone())
            .accessibility_id(id.clone())
            .role(Role::Tab)
            .aria_label(label)
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .aria_selected(selected)
            .aria_position_in_set(ix + 1)
            .aria_size_of_set(count)
            .relative()
            .text_color(ink)
            .rounded(corner)
            // A disabled destination keeps focus it already has, so the roving stop is not lost.
            .when(!disabled || focused, |this| {
                this.track_focus(&handle.tab_index(0).tab_stop(tab_stop))
            })
            .when(!disabled, |this| {
                this.when_some(on_select, |this, on_select| {
                    this.on_click(move |_, window, cx| on_select(ix, window, cx))
                })
            });
        content(row, &states)
            .map(|this| apply_part(parts, part, this, &states, &pointer, None))
            .map(|this| {
                pressable(
                    this,
                    gpui::ElementId::Name(format!("{id}-ink").into()),
                    None,
                    focused,
                    window,
                    cx,
                )
            })
            .map(|this| {
                focus_ring(
                    this,
                    gpui::ElementId::Name(format!("{id}-ring").into()),
                    shown,
                    RingPlace::Inside,
                    window,
                    cx,
                )
            })
            .a11y_disabled(disabled)
            .into_any_element()
    }
}

/// An expanded wide rail's sizes, from the theme's.
struct WideRail {
    /// An item's side padding.
    padding: Pixels,
    /// Between icon and label (`IconLabelSpace`).
    gap: Pixels,
    /// An item's height.
    item: Pixels,
    /// The column's side padding.
    side: Pixels,
    /// Between items.
    between: Pixels,
    /// Between a header and the first item.
    header: Pixels,
}

impl WideRail {
    /// The rows of a menu or a drawer: a control tall, two units apart.
    fn of(size: &SizeTokens, lists: &ListTokens) -> Self {
        let control = size.control(ControlSize::Medium);
        Self {
            padding: control.padding_x,
            gap: control.gap,
            item: control.height.max(size.min_touch_target),
            side: size.overlay_padding,
            between: size.overlay_offset,
            header: lists.section_gap,
        }
    }
}

/// The transitions a tab bar runs; defaults from `theme.motion`. Change them with [`TabBar::motion`]. Hiding on
/// scroll follows the scroll and runs no transition.
#[derive(Clone)]
#[non_exhaustive]
pub struct TabBarMotion {
    /// The pill's slide between items, for the edge it travels toward (`theme.motion.tab_bar`, else `indicator`). Material 3's
    /// active indicator grows in place; one pill sliding is the owner's choice (2026-12-10), after the generic tab
    /// bar's two-edge stretch.
    pub indicator: Transition,
    trailing: Trailing,
    /// The chosen item's icon thickening and its ink crossing over, and the last one's going back
    /// (`theme.motion.tab_bar`, else `glide`; [`ItemMark::Icon`]).
    pub mark: Transition,
    /// A wide rail's width between collapsed and expanded (`theme.motion.tab_bar`, else `indicator`; Compose's default spatial
    /// spring).
    pub rail: Transition,
    /// A floating bar's shape: shrinking and opening again, moving between the bottom and the side, its names coming
    /// (`theme.motion.tab_bar`, else `indicator`, or on glass that bends the page `theme.material.glass.motion.bar`).
    pub shape: Transition,
}

impl TabBarMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        let motion = TabBarTransitions::of(motion);
        Self {
            indicator: motion.indicator.clone(),
            trailing: Trailing::Derived,
            mark: motion.mark,
            rail: motion.indicator.clone(),
            shape: motion.indicator,
        }
    }

    /// A floating bar's shape: shrinking, opening, moving to the side and back.
    pub fn shape(mut self, transition: impl Into<Transition>) -> Self {
        self.shape = transition.into();
        self
    }

    /// A wide rail's collapse and expansion.
    pub fn rail(mut self, transition: impl Into<Transition>) -> Self {
        self.rail = transition.into();
        self
    }

    /// The chosen item's icon thickening and its ink crossing over.
    pub fn mark(mut self, transition: impl Into<Transition>) -> Self {
        self.mark = transition.into();
        self
    }

    /// The pill's slide between items (its trailing edge follows 15% slower unless [`TabBarMotion::trailing`] sets
    /// it).
    pub fn indicator(mut self, transition: impl Into<Transition>) -> Self {
        self.indicator = transition.into();
        self
    }

    /// The pill's trailing edge, which catches up; by default the indicator's transition made 15% slower (the
    /// owner's 260 ms and 300 ms).
    pub fn trailing(mut self, transition: impl Into<Transition>) -> Self {
        self.trailing = Trailing::Set(transition.into());
        self
    }
}

/// The pill's trailing edge: derived from the indicator's transition when it is applied, or the app's own.
#[derive(Clone)]
enum Trailing {
    Derived,
    Set(Transition),
}

/// A destination's states for its own parts' rows (and, for the selected one, the tab bar's pill).
fn destination_states(selected: bool, disabled: bool) -> Vec<State> {
    [
        selected.then_some(State::Selected),
        disabled.then_some(State::Disabled),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// One tab bar item: label (its accessible name), icon and badge slots.
pub struct TabBarItem {
    label: SharedString,
    icon: Option<AnyElement>,
    selected_icon: Option<AnyElement>,
    badge: Option<AnyElement>,
    dot: bool,
    badge_label: Option<SharedString>,
    disabled: bool,
}

impl TabBarItem {
    /// An enabled item with `label` and no icon.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            selected_icon: None,
            badge: None,
            dot: false,
            badge_label: None,
            disabled: false,
        }
    }

    /// The item's icon. One of the theme's set (`icon("house")`) takes the bar's icon size and, on the chosen item, a
    /// thicker stroke ([`ItemMark::Icon`]), unless it sets its own.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// The icon while the item is the chosen one: for pictures of your own, which cannot thicken by themselves. The two
    /// fade into each other in one place, so draw them the same size.
    pub fn selected_icon(mut self, icon: impl IntoElement) -> Self {
        self.selected_icon = Some(icon.into_any_element());
        self
    }

    /// A badge over the icon (a count, a dot): drawn in the theme's danger pill.
    pub fn badge(mut self, badge: impl IntoElement) -> Self {
        self.badge = Some(badge.into_any_element());
        self
    }

    /// A small dot over the icon: something new, uncounted.
    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }

    /// What screen readers add after the label for the badge ("3 unread").
    pub fn badge_label(mut self, label: impl Into<SharedString>) -> Self {
        self.badge_label = Some(label.into());
        self
    }

    /// Sets whether the item ignores input and is skipped by the arrow keys.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Where the pill is: nowhere until the items have been measured once, then its span along the bar's main axis (px
/// from the bar's start), heading to the selected item's.
enum Pill {
    Unplaced,
    Placed(Span),
}

/// What the pointer does to an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Touch {
    None,
    Hovered(usize),
    Pressed(usize),
}

/// One item's motions, each 0 to 1.
struct ItemMotion {
    /// It is the chosen one: icon stroke and ink.
    chosen: ThumbMotion,
    /// The pointer is on it: ink.
    hot: ThumbMotion,
    /// It is held down: the icon presses in.
    held: ThumbMotion,
}

/// An item's icon `chosen` (0 to 1) of the way to the chosen one's look: `mark`'s for an icon of the theme's set, at the
/// bar's icon size; its own second picture fading in, when it has one.
fn item_icon(
    icon: Option<AnyElement>,
    selected_icon: Option<AnyElement>,
    chosen: f32,
    mark: ItemMark,
    cx: &App,
) -> Option<AnyElement> {
    let theme = cx.theme();
    let (size, stroke) = (theme.size.nav.icon_size, theme.parts.icons.style.stroke);
    let own_marks = matches!(
        theme.size.nav.item_mark,
        ItemMark::Icon { .. } | ItemMark::Filled { .. }
    );
    let dress = |icon: Option<AnyElement>, chosen: f32| {
        let mut icon = icon?;
        if let (true, Some(own)) = (own_marks, icon.downcast_mut::<Icon>()) {
            let thicker = match mark {
                ItemMark::Icon { stroke } => f32::lerp(1., stroke, chosen),
                ItemMark::Filled { .. } | ItemMark::Pill => 1.,
            };
            own.or(IconOverride {
                size: Some(size),
                stroke: Some(stroke * thicker),
                ..IconOverride::default()
            });
            if let ItemMark::Filled { stroke } = mark {
                *own = std::mem::replace(own, parallax_icons::icon("")).chosen(chosen, stroke);
            }
        }
        Some(icon)
    };
    let Some(selected_icon) = selected_icon else {
        return dress(icon, chosen);
    };
    // Two pictures in one place, one fading into the other.
    let layer = |icon: Option<AnyElement>, opacity: f32| {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .opacity(opacity)
            .children(icon)
    };
    Some(
        div()
            .relative()
            .size(size)
            .child(layer(dress(icon, 0.), 1. - chosen))
            .child(layer(dress(Some(selected_icon), 0.), chosen))
            .into_any_element(),
    )
}

/// How far a held item's icon presses in.
const HELD_SCALE: f32 = 0.97;

/// Per-bar state kept across frames: the pill, the selection it slid for, the items' and the bar's measured bounds
/// (window space, from the last frame), the hide-on-scroll link, and how far content is under a bottom bar (0 to 1,
/// what G17's blur fade follows).
struct TabBarState {
    pill: Pill,
    /// How far the pill is up as a lens: while it slides.
    lift: ThumbMotion,
    shown: Option<usize>,
    items: Vec<ItemMotion>,
    touch: Touch,
    /// Each item's pill anchor: its icon box (stacked) or the whole item (beside).
    anchors: Vec<Option<Bounds<Pixels>>>,
    bar: Option<Bounds<Pixels>>,
    link: ScrollLink,
    under: Motion<f32>,
    under_target: f32,
    /// A wide rail's expansion, 0 (collapsed) to 1.
    spread: Motion<f32>,
    spread_target: f32,
}

/// A bottom tab bar, or with [`TabBar::rail`] a navigation rail at the start edge for wide windows.
///
/// - Items show an icon, a label and an optional badge; the selected one has a thicker icon and the full
///   ink, or in a theme with [`ItemMark::Pill`] a pill behind its icon.
/// - A click, tap, Enter or Space on an item calls [`TabBar::on_select`], also on the selected item (re-selecting:
///   [`TabStacks::select`] pops that tab to its root, as iOS and React Navigation do).
/// - Keyboard: a tab list, one Tab stop; Left and Right (Up and Down on a rail), Home and End move; with
///   [`Activation::Automatic`] (the default) moving selects.
/// - Pads itself by the window's bottom safe area (the rail: the start side's) and side insets; with
///   [`TabBar::hide_on_scroll`] it slides away as content scrolls forward and comes back on a scroll back.
///
/// Each item's node id is `<id>-item-<index>`; the list's is `<id>`.
pub struct TabBar {
    id: SharedString,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<TabBarPart>,
    motion: Option<Customize<TabBarMotion>>,
    items: Vec<TabBarItem>,
    selected: Option<usize>,
    activation: Activation,
    layout: TabBarLayout,
    material: Option<Material>,
    labels: Option<bool>,
    /// The page it lies over, when it places itself.
    over: Option<PageOver>,
    /// This frame's state, when something laid it over a page already.
    hosted: Option<Box<floating::Now>>,
    shrink: ScrollSource,
    header: Option<AnyElement>,
    hide: ScrollSource,
    under: ScrollSource,
    accessibility_label: Option<SharedString>,
    on_select: Option<SelectHandler>,
    safe_area: bool,
}

impl TabBar {
    /// An empty bottom bar with nothing selected.
    pub fn new(id: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            items: Vec::new(),
            selected: None,
            activation: Activation::Automatic,
            layout: TabBarLayout::ByWidth,
            material: None,
            labels: None,
            over: None,
            hosted: None,
            shrink: ScrollSource::None,
            header: None,
            hide: ScrollSource::None,
            under: ScrollSource::None,
            accessibility_label: None,
            on_select: None,
            safe_area: true,
        }
    }

    /// Adds an item.
    pub fn item(mut self, item: TabBarItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds items.
    pub fn items(mut self, items: impl IntoIterator<Item = TabBarItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Which item is selected.
    pub fn selected(mut self, selected: impl Into<Option<usize>>) -> Self {
        self.selected = selected.into();
        self
    }

    /// Whether moving focus with the arrows selects ([`Activation::Automatic`], the default) or Enter and Space do.
    pub fn activation(mut self, activation: Activation) -> Self {
        self.activation = activation;
        self
    }

    /// Lays the items out as a navigation rail: a column at the start edge (Material's `NavigationRail`); `false` is
    /// the bottom bar. The same as [`TabBar::layout`] with [`TabBarLayout::Rail`] or [`TabBarLayout::Bottom`].
    pub fn rail(mut self, rail: bool) -> Self {
        self.layout = match rail {
            true => TabBarLayout::Rail,
            false => TabBarLayout::Bottom,
        };
        self
    }

    /// A bottom bar, a rail or a wide rail.
    pub fn layout(mut self, layout: TabBarLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Content above a rail's items (a menu button, a FAB: `WideNavigationRail`'s header). A bottom bar ignores it.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// What this bar is made of, in place of `theme.material.tab_bar` (`theme.material.bar` for a docked one):
    /// [`Material::smoke`], any glass, a frosted pane or a plain colour. Its edge, its bounce and the icons' ink follow.
    pub fn material(mut self, material: Material) -> Self {
        self.material = Some(material);
        self
    }

    /// Whether a floating bar shows the items' names: under the icons at the bottom, beside them at the side. Off, but
    /// in a [`TabBarLayout::WideRail`] that is expanded. Without them a mouse gets them as tooltips; a screen reader
    /// reads them always. A docked bar always shows them.
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = Some(labels);
        self
    }

    /// Shrinks a floating bottom bar to a round one with the chosen icon alone as `handle`'s content scrolls forward; a
    /// scroll back, a tap on it or the keyboard's focus opens it. At the side the bar takes no height and stays.
    pub fn shrink_on_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.shrink = ScrollSource::Handle(handle.clone());
        self
    }

    /// The bar over a page, for a window without a [`crate::Scaffold`]: `page` builds it, given the room the bar takes
    /// at its edges (safe area included), to add inside its scroll. The box fills its parent.
    ///
    /// ```ignore
    /// bar.over(|room, _, _| {
    ///     div().id("page").size_full().overflow_y_scroll().pb(room.bottom).pl(room.left).pr(room.right).child(rows)
    /// })
    /// ```
    pub fn over<P: IntoElement>(
        mut self,
        page: impl FnOnce(Edges<Pixels>, &mut Window, &mut App) -> P + 'static,
    ) -> Self {
        self.over = Some(Box::new(|room, window, cx| {
            page(room, window, cx).into_any_element()
        }));
        self
    }

    /// Hides the bottom bar as `handle`'s content scrolls forward; any scroll back shows it again.
    pub fn hide_on_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.hide = ScrollSource::Handle(handle.clone());
        self.under = ScrollSource::Handle(handle.clone());
        self
    }

    /// The content scrolling under the bottom bar, without hiding the bar: while more of it is below, a glass bar's
    /// blur fades toward its top edge by `theme.material.glass.edge_fade` (G17, as [`crate::AppBar`]'s).
    pub fn scrolls_under(mut self, handle: &ScrollHandle) -> Self {
        self.under = ScrollSource::Handle(handle.clone());
        self
    }

    /// The bar's name screen readers read.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Handles an item's activation (its index), the selected one's too.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Whether the bar pads itself by the window's safe area (on by default). Turn it off for a bar that does not
    /// touch the window's edge, inside a frame that is already clear of it.
    pub fn safe_area(mut self, safe_area: bool) -> Self {
        self.safe_area = safe_area;
        self
    }
}

crate::state_style::stylable!(
    TabBar,
    TabBarPart,
    parts,
    "Refines `part` while in `state`: an item's `Selected`, `Pressed`, `FocusVisible` or `Disabled`.",
    TabBarMotion,
    motion,
    "Changes the transitions, starting from the theme's.",
);

impl Styled for TabBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl InteractiveElement for TabBar {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for TabBar {}

/// Its own element type, so a [`crate::Scaffold`] tells a tab bar from any other bar and lays it over the page.
impl IntoElement for TabBar {
    type Element = floating::TabBarElement;

    fn into_element(self) -> Self::Element {
        floating::TabBarElement::new(self)
    }
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match floating::shape(cx) {
            Some(shape) => floating::render(self, shape, window, cx).into_any_element(),
            None => self.docked(window, cx).into_any_element(),
        }
    }
}

impl TabBar {
    /// The room a bar at the bottom of `window` takes, the safe area included: what a toast or a button of your own
    /// stands clear of. A page needs none of this in a [`crate::Scaffold`] or [`TabBar::over`].
    pub fn bottom_room(window: &Window, cx: &App) -> Pixels {
        floating::bottom_room(window, cx).unwrap_or_else(|| {
            cx.theme().size.nav.tab_bar_height + window.insets().safe_area.bottom
        })
    }

    /// The bar of a look that docks it, and of one whose floating bar marks an item by a pill.
    fn docked(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if let Some(page) = self.over.take() {
            let rail = self.layout.is_rail();
            let page = div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(page(Edges::default(), window, cx));
            return div()
                .size_full()
                .flex()
                .map(
                    |this| match (rail, crate::LayoutDirection::global(cx).is_rtl()) {
                        (true, false) => this.child(self).child(page),
                        (true, true) => this.child(page).child(self),
                        (false, _) => this.flex_col().child(page).child(self),
                    },
                )
                .into_any_element();
        }
        let theme = cx.theme();
        let (colors, size, nav, radius) = (theme.colors, theme.size, theme.size.nav, theme.radius);
        let (caption, badge_role, bar, edge_fade) = (
            theme.text.caption,
            theme.text.caption_small,
            self.material.unwrap_or(theme.material.bar),
            theme.material.glass.edge_fade,
        );
        let wide = WideRail::of(&size, &theme.lists);
        // An expanded wide rail's labels (`NavigationRailHorizontalItemTokens.LabelTextFont`, label large).
        let wide_label = theme.text.control(ControlSize::Medium);
        let under_transition = theme.motion.bar.clone();
        let parts = &theme
            .styles
            .tab_bar
            .then(&StyleSheet::instance(TabBarPart::Root, &self.style))
            .then(&self.parts);
        let reduce_motion = theme.motion.reduce_motion;
        // The pill is glass while it slides, behind the items, not over them: its edge would cut the badge.
        let lens = theme.material.glass.lens.filter(|_| draws_glass(window));
        let lens_shadow = theme.shadow.sm.clone();
        let mut motion = TabBarMotion::from_theme(&theme.motion);
        let rest = Material::Solid(colors.secondary_active);
        let moving = lens.unwrap_or(rest);
        motion.indicator =
            glass_transition(moving, |glass| glass.bar, motion.indicator, window, cx);
        let press = glass_transition(
            moving,
            |glass| glass.press,
            TabBarTransitions::of(&theme.motion).press,
            window,
            cx,
        );
        let land = glass_transition(moving, |_| LAND, press.clone(), window, cx);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let scale = cx.text_scale_factor();
        let rtl = crate::LayoutDirection::global(cx).is_rtl();
        let safe = match self.safe_area {
            true => window.insets().safe_area,
            false => gpui::Edges::default(),
        };

        let count = self.items.len();
        let handles = roving::focus_handles(
            SharedString::from(format!("{}-items", self.id)),
            count,
            window,
            cx,
        );
        let disabled: Vec<bool> = self.items.iter().map(|item| item.disabled).collect();
        let slots: Vec<Slot> = (0..count)
            .map(|ix| Slot {
                disabled: disabled[ix],
                selected: self.selected == Some(ix),
                focused: handles[ix].is_focused(window),
            })
            .collect();
        let stop = roving::tab_stop(&slots);

        // The bar's full extent across its edge: a bottom bar's height with the bottom safe area, a rail's width
        // with the start side's.
        let start_inset = if rtl { safe.right } else { safe.left };
        let rail = self.layout.is_rail();
        // The axis the items run along, which the pill slides on.
        let axis = match rail {
            true => Axis::Vertical,
            false => Axis::Horizontal,
        };
        let pill_states = match self.selected {
            Some(ix) => destination_states(true, disabled.get(ix).copied().unwrap_or(false)),
            None => Vec::new(),
        };
        // A wide rail's expansion, which its width follows; each item's layout follows the target at once.
        let (spread_target, item_layout) = match self.layout {
            TabBarLayout::WideRail(expansion) => (
                expansion.progress(),
                match expansion {
                    Expansion::Expanded => ItemLayout::Beside,
                    Expansion::Collapsed => ItemLayout::Stacked,
                },
            ),
            TabBarLayout::ByWidth
            | TabBarLayout::Bottom
            | TabBarLayout::Side
            | TabBarLayout::Rail => (0., ItemLayout::Stacked),
        };
        // The chosen item told by its icon: the stroke's factor. Otherwise by a pill, as a wide rail's rows are.
        let thicker = match (nav.item_mark, item_layout) {
            (ItemMark::Icon { stroke } | ItemMark::Filled { stroke }, ItemLayout::Stacked) => {
                Some(stroke)
            }
            (ItemMark::Icon { .. } | ItemMark::Filled { .. }, ItemLayout::Beside)
            | (ItemMark::Pill, _) => None,
        };
        // (icon box width, its height, the label's text role) per item layout.
        let (icon_width, icon_height, label_role) = match (item_layout, thicker) {
            (ItemLayout::Stacked, None) => {
                (nav.item_indicator_width, nav.item_indicator_height, caption)
            }
            (ItemLayout::Stacked, Some(_)) => (nav.icon_size, nav.icon_size, caption),
            (ItemLayout::Beside, _) => (nav.icon_size, nav.icon_size, wide_label),
        };
        let floating = match (rail, nav.tab_bar_shape) {
            (
                false,
                TabBarShape::Floating {
                    margin,
                    item_width,
                    inset,
                },
            ) => Some((margin, item_width, inset)),
            (true, _) | (false, TabBarShape::Docked) => None,
        };
        let offset = self.hide.offset();
        let under_target = match self.under.remaining() > px(0.) {
            true => 1.,
            false => 0.,
        };
        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| TabBarState {
                pill: Pill::Unplaced,
                lift: ThumbMotion::stopping(0., reduce_motion),
                shown: self.selected,
                items: Vec::new(),
                touch: Touch::None,
                anchors: Vec::new(),
                bar: None,
                link: ScrollLink {
                    last: offset,
                    collapsed: px(0.),
                },
                under: Motion::new(under_target).with_reduce_motion(reduce_motion),
                under_target,
                spread: Motion::new(spread_target).with_reduce_motion(reduce_motion),
                spread_target,
            },
        );
        let spread = state.update(cx, |state, cx| {
            if state.spread_target != spread_target {
                state.spread_target = spread_target;
                state.spread.to(spread_target, motion.rail.clone());
            }
            state.spread.sample(window, cx)
        });
        let rail_width = match self.layout {
            TabBarLayout::WideRail(_) => {
                nav.wide_rail_width + (nav.wide_rail_expanded_width - nav.wide_rail_width) * spread
            }
            TabBarLayout::ByWidth
            | TabBarLayout::Bottom
            | TabBarLayout::Side
            | TabBarLayout::Rail => nav.rail_width,
        };
        let extent = match (rail, floating) {
            (true, _) => rail_width + start_inset,
            // Letters the OS text scale enlarges grow the bar.
            (false, None) => {
                let grown = caption.size * caption.line_height * (scale - 1.);
                nav.tab_bar_height + grown.max(Pixels::ZERO) + safe.bottom
            }
            // A floating bar keeps its own margin from the screen's edge, inside the home indicator's area.
            (false, Some((margin, ..))) => nav.tab_bar_height + margin,
        };
        let behavior = match (rail, &self.hide) {
            (false, ScrollSource::Handle(_) | ScrollSource::Offset(_)) => {
                ScrollBehavior::EnterAlways
            }
            _ => ScrollBehavior::Pinned,
        };
        let (pill, lift, hidden, under) = state.update(cx, |state, cx| {
            // The selected item's anchor in the bar, from the last frame's measure (absolute children count from
            // the bar's padding box, which is what the bar's measure reports).
            let selected_in_bar = self
                .selected
                .filter(|_| thicker.is_none())
                .and_then(|ix| state.anchors.get(ix).copied().flatten())
                .zip(state.bar)
                .map(|(anchor, bar)| Bounds::new(anchor.origin - bar.origin, anchor.size));
            let moved = state.shown != self.selected;
            state.shown = self.selected;
            if let Some(anchor) = selected_in_bar {
                let start = anchor.origin.along(axis);
                let want = (f32::from(start), f32::from(start + anchor.size.along(axis)));
                match &mut state.pill {
                    Pill::Unplaced => {
                        state.pill = Pill::Placed(Span::new(
                            [want.0, want.1]
                                .map(|edge| Motion::new(edge).with_reduce_motion(reduce_motion)),
                        ))
                    }
                    // Re-measured with the same selection (a resize, the rail changing layout): jump. A new
                    // selection: the edge it travels toward leads, the other catches up, and `to` keeps the
                    // velocity of a slide still running.
                    Pill::Placed(span) if span.target() != want => match moved {
                        true => {
                            let trailing = match &motion.trailing {
                                Trailing::Derived => span::trailing(&motion.indicator),
                                Trailing::Set(trailing) => trailing.clone(),
                            };
                            span.to(want, &motion.indicator, &trailing)
                        }
                        false => span.set(want),
                    },
                    Pill::Placed(_) => {}
                }
            }
            let (pill, travels) = match (&mut state.pill, selected_in_bar) {
                (Pill::Placed(span), Some(anchor)) => {
                    let (start, end) = span.sample(window, cx);
                    let to = span.target();
                    let travels = [start - to.0, end - to.1]
                        .iter()
                        .any(|off| in_flight(px(*off), px(to.1 - to.0)));
                    let pill = Bounds::new(
                        anchor.origin.apply_along(axis, |_| px(start)),
                        anchor.size.apply_along(axis, |_| px(end - start)),
                    );
                    (Some(pill), travels)
                }
                (Pill::Placed(_) | Pill::Unplaced, _) => (None, false),
            };
            let up = lens.is_some() && travels;
            let (to, by) = if up { (1., press) } else { (0., land) };
            let lift = state.lift.sample(to, Some(by), window, cx);
            // The pill swells about where it is as it turns into the lens.
            let pill = pill.map(|pill| {
                pill.dilate(press_growth(pill.size.width.max(pill.size.height)) * lift)
            });
            state.link = state.link.step(behavior, offset, extent);
            if state.under_target != under_target {
                state.under_target = under_target;
                state.under.to(under_target, under_transition.clone());
            }
            (
                pill,
                lift.clamp(0., 1.),
                state.link.collapsed,
                state.under.sample(window, cx),
            )
        });

        let on_select = self.on_select;
        let hover = TabBarTransitions::of(&cx.theme().motion).hover;
        // (chosen, pointed at, held) of each item, 0 to 1.
        let looks: Vec<(f32, f32, f32)> = state.update(cx, |state, cx| {
            let reduce = reduce_motion;
            let touch = state.touch;
            state.items.truncate(count);
            (0..count)
                .map(|ix| {
                    let on = |on: bool| f32::from(u8::from(on));
                    let chosen = on(self.selected == Some(ix));
                    let held = on(touch == Touch::Pressed(ix));
                    let hot = held.max(on(touch == Touch::Hovered(ix)));
                    if state.items.len() == ix {
                        state.items.push(ItemMotion {
                            chosen: ThumbMotion::stopping(chosen, reduce),
                            hot: ThumbMotion::stopping(hot, reduce),
                            held: ThumbMotion::stopping(held, reduce),
                        });
                    }
                    let item = &mut state.items[ix];
                    (
                        item.chosen
                            .sample(chosen, Some(motion.mark.clone()), window, cx),
                        item.hot.sample(hot, Some(hover.clone()), window, cx),
                        item.held.sample(held, Some(hover.clone()), window, cx),
                    )
                })
                .collect()
        });

        let items: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(ix, item)| {
                let selected = self.selected == Some(ix);
                let dot = item.dot && item.badge.is_none();
                let badge = item
                    .badge
                    .or_else(|| dot.then(|| gpui::Empty.into_any_element()));
                let badge_size = nav.badge_size * if dot { 0.5 } else { 1. };
                let (chosen, hot, held) = looks[ix];
                let shown = key_visible(&handles[ix], window, cx);
                let mark = match thicker {
                    Some(_) => nav.item_mark,
                    None => ItemMark::Pill,
                };
                let icon = item_icon(item.icon, item.selected_icon, chosen, mark, cx);
                let item_label = item.label.clone();
                Destination {
                    id: format!("{}-item-{ix}", self.id).into(),
                    label: item.label,
                    description: item.badge_label,
                    ix,
                    count,
                    selected,
                    disabled: item.disabled,
                    handle: handles[ix].clone(),
                    tab_stop: stop == Some(ix),
                    on_select: on_select.clone(),
                    // A wide rail's row is a pill, and so is the fill on it.
                    corner: match item_layout {
                        ItemLayout::Stacked => radius.md,
                        ItemLayout::Beside => radius.full,
                    },
                    parts,
                    part: TabBarPart::Item,
                    press: (!item.disabled).then(|| match thicker {
                        Some(_) => StyleRefinement::default(),
                        None => StyleRefinement::default().bg(colors.accent),
                    }),
                    hover: None,
                }
                .render(window, cx, |row, states| {
                    // What the one pill covers: the icon box (stacked), or behind the icon and its label the
                    // whole item (beside). Measured here for the next frame.
                    let anchor = {
                        let state = state.clone();
                        move || {
                            measure(move |bounds, _, cx| {
                                state.update(cx, |state, _| {
                                    state.anchors.resize(count, None);
                                    state.anchors.get_mut(ix).is_some_and(|anchor| {
                                        anchor.replace(bounds) != Some(bounds)
                                    })
                                })
                            })
                        }
                    };
                    let (icon_anchor, item_anchor) = match item_layout {
                        ItemLayout::Stacked => (Some(anchor()), None),
                        ItemLayout::Beside => (None, Some(anchor())),
                    };
                    // On the glyph's top end corner, as Flutter's `Badge` sits on a `NavigationBar` icon: anchored
                    // to the icon rather than the indicator box, which a look may make narrower than the icon
                    // (Doors 11's 3 px pipe) and so drew the badge over it.
                    let badge = badge.map(|badge| {
                        div()
                            // Beside its label it stands at the row's end, as a drawer's.
                            .map(|this| match item_layout {
                                ItemLayout::Stacked => this
                                    .absolute()
                                    .top(-size.overlay_offset)
                                    .left(nav.icon_size - size.overlay_offset),
                                ItemLayout::Beside => this.relative().flex_none(),
                            })
                            .min_w(badge_size)
                            .h(badge_size)
                            .when(!dot, |this| this.px(size.overlay_offset))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(radius.full)
                            .bg(colors.danger)
                            .text_color(colors.danger_foreground)
                            .typeset(badge_role, scale)
                            .child(badge)
                            .refine_style(&parts.resolve(TabBarPart::Badge, states))
                    });
                    // The item the keyboard is on: a soft fill round its icon, with even room on all sides.
                    let fill = (shown && thicker.is_some()).then(|| {
                        let (w, h) = (nav.item_indicator_width, nav.item_indicator_height);
                        div()
                            .debug_selector(|| "tab-bar-key-fill".into())
                            .absolute()
                            .left((icon_width - w) / 2.)
                            .top((icon_height - h) / 2.)
                            .w(w)
                            .h(h)
                            .rounded(radius.full)
                            .bg(colors.accent)
                    });
                    let icon = icon.map(|icon| match held > 0. {
                        true => Look::Scale {
                            scale: f32::lerp(1., HELD_SCALE, held),
                            alignment: point(0.5, 0.5),
                        }
                        .wrap(icon),
                        false => icon,
                    });
                    let (on_icon, at_end) = match item_layout {
                        ItemLayout::Stacked => (badge, None),
                        ItemLayout::Beside => (None, badge),
                    };
                    let icon = div()
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .w(icon_width)
                        .h(icon_height)
                        .children(fill)
                        .children(icon_anchor)
                        .child(
                            div()
                                .relative()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(nav.icon_size)
                                .children(icon)
                                .children(on_icon),
                        )
                        .refine_style(&parts.resolve(TabBarPart::Icon, states));
                    let label = div()
                        .typeset(label_role, scale)
                        .child(item_label)
                        .refine_style(&parts.resolve(TabBarPart::Label, states));
                    row.when(thicker.is_some() && !item.disabled, |this| {
                        let ink = f32::max(chosen, hot);
                        let over = state.clone();
                        let (down, up, out) = (state.clone(), state.clone(), state.clone());
                        let to = move |state: &Entity<TabBarState>, touch: Touch, cx: &mut App| {
                            state.update(cx, |state, cx| {
                                if state.touch != touch {
                                    state.touch = touch;
                                    cx.notify();
                                }
                            });
                        };
                        this.text_color(Hsla::lerp(colors.muted_foreground, colors.foreground, ink))
                            .on_hover(move |hovered, window, cx| match hovered {
                                true if !hover_by_touch(window) => {
                                    to(&over, Touch::Hovered(ix), cx)
                                }
                                false if over.read(cx).touch == Touch::Hovered(ix) => {
                                    to(&over, Touch::None, cx)
                                }
                                true | false => {}
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                to(&down, Touch::Pressed(ix), cx)
                            })
                            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                                let touch = match hover_by_touch(window) {
                                    true => Touch::None,
                                    false => Touch::Hovered(ix),
                                };
                                to(&up, touch, cx)
                            })
                            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                                if out.read(cx).touch == Touch::Pressed(ix) {
                                    to(&out, Touch::None, cx)
                                }
                            })
                    })
                    .flex()
                    .items_center()
                    .map(|this| match item_layout {
                        ItemLayout::Stacked => {
                            this.flex_col().justify_center().gap(size.overlay_offset)
                        }
                        ItemLayout::Beside => this
                            .justify_start()
                            .gap(wide.gap)
                            .h(wide.item)
                            .px(wide.padding),
                    })
                    .map(|this| match (rail, floating) {
                        (true, _) => this,
                        (false, None) => this.flex_1().flex_basis(Pixels::ZERO),
                        // As wide as the look measured, narrower (to the touch minimum below) when more items
                        // than fit share the screen.
                        (false, Some((_, item_width, _))) => {
                            this.flex_shrink(1.).w(item_width).h_full()
                        }
                    })
                    .min_w(size.min_touch_target)
                    .min_h(size.min_touch_target)
                    // A docked bar centres the item, which needs no padding of its own.
                    .py(match (thicker, rail) {
                        (Some(_), false) => Pixels::ZERO,
                        (Some(_), true) | (None, _) => size.overlay_offset,
                    })
                    .children(item_anchor)
                    .child(icon)
                    .child(label)
                    .children(at_end)
                })
            })
            .collect();

        let key_handler = {
            let (handles, activation, selected) = (handles.clone(), self.activation, self.selected);
            let arrows = match rail {
                true => Arrows::Vertical,
                false => Arrows::Horizontal,
            };
            let on_select = on_select.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let Some(target) =
                    roving::move_focus(event, arrows, &handles, &disabled, window, cx)
                else {
                    return;
                };
                if let (Activation::Automatic, true, Some(on_select)) =
                    (activation, selected != Some(target), &on_select)
                {
                    on_select(target, window, cx);
                }
            }
        };

        let header = self.header.filter(|_| rail).map(|header| {
            div()
                .pb(match item_layout {
                    ItemLayout::Beside => wide.header - wide.between,
                    ItemLayout::Stacked => (size.overlay_padding + wide.gap) * 2.,
                })
                .child(header)
                .refine_style(&parts.resolve(TabBarPart::Header, &[]))
        });
        let rail_side = match item_layout {
            ItemLayout::Beside => wide.side,
            ItemLayout::Stacked => Pixels::ZERO,
        };
        let pill = pill.map(|pill| {
            div()
                .debug_selector(|| "tab-bar-indicator".into())
                .absolute()
                .left(pill.origin.x)
                .top(pill.origin.y)
                .w(pill.size.width)
                .h(pill.size.height)
                .rounded(radius.full)
                .map(|this| match lens {
                    Some(lens) if lift > 0. => this
                        .material(held_material(rest, lens, lift))
                        .shadow(held_shadows(&lens_shadow, lift)),
                    _ => this.material(rest),
                })
                .refine_style(&parts.resolve(TabBarPart::Indicator, &pill_states))
        });
        // The bar's items in their full extent; the bar around them shrinks as it hides, clipping them.
        let inner = div()
            .relative()
            .flex()
            .flex_none()
            .border_color(colors.border)
            .map(|this| match (rail, floating) {
                // A rail: a column of items from the top, at the start edge, inside the start safe area.
                (true, _) => this
                    .flex_col()
                    .map(|this| match item_layout {
                        ItemLayout::Beside => this.items_start(),
                        ItemLayout::Stacked => this.items_center(),
                    })
                    .px(rail_side)
                    .gap(match item_layout {
                        ItemLayout::Beside => wide.between,
                        ItemLayout::Stacked => size.overlay_padding,
                    })
                    .size_full()
                    .pt(safe.top + size.overlay_padding)
                    .when(rtl, |this| {
                        this.pr(start_inset + rail_side).border_l(size.border_width)
                    })
                    .when(!rtl, |this| {
                        this.pl(start_inset + rail_side).border_r(size.border_width)
                    }),
                // A floating bar: a capsule around its items; the bar's material and Root row are the capsule's.
                (false, Some((_, _, inset))) => this
                    .flex_shrink(1.)
                    .min_w_0()
                    .when(rtl, |this| this.flex_row_reverse())
                    .items_center()
                    .h(nav.tab_bar_height)
                    .p(inset)
                    .rounded(radius.full)
                    .material(bar)
                    .refine_style(&parts.resolve(TabBarPart::Root, &[])),
                // A bottom bar: a row inside the bottom and side safe areas.
                (false, None) => this
                    .when(rtl, |this| this.flex_row_reverse())
                    .w_full()
                    .h(extent)
                    .pl(safe.left)
                    .pr(safe.right)
                    .map(|this| match thicker {
                        // An item is as tall as the bar, its icon and label in the middle: the top line's room is
                        // kept at the bottom too.
                        Some(_) => this.items_stretch().pb(safe.bottom + size.border_width),
                        None => this.items_start().pb(safe.bottom).pt(size.overlay_offset),
                    })
                    .border_t(size.border_width),
            })
            // The bar's measure, then the one pill, slid between items by its two edges.
            .child(measure({
                let state = state.clone();
                move |bounds, _, cx| {
                    state.update(cx, |state, _| state.bar.replace(bounds) != Some(bounds))
                }
            }))
            .children(pill)
            .children(header)
            .children(items);

        self.base
            .accessibility_id(self.id.clone())
            .role(Role::TabList)
            .aria_orientation(match rail {
                true => accesskit::Orientation::Vertical,
                false => accesskit::Orientation::Horizontal,
            })
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .flex()
            .flex_none()
            .overflow_hidden()
            .map(|this| match (rail, floating) {
                (true, _) => this.material(bar),
                (false, None) => this.material(scroll_edge_material(
                    bar,
                    extent - hidden,
                    false,
                    edge_fade,
                    under,
                )),
                // The margin at the sides too, so a bar of many items stops short of the screen's edges.
                (false, Some((margin, ..))) => this
                    .justify_center()
                    .pl(safe.left + margin)
                    .pr(safe.right + margin),
            })
            .on_key_down(key_handler)
            .map(|this| match rail {
                true => this.w(extent).h_full(),
                false => this.w_full().h(extent - hidden),
            })
            .child(inner)
            .when(floating.is_none(), |this| {
                this.refine_style(&parts.resolve(TabBarPart::Root, &[]))
            })
            .into_any_element()
    }
}

/// One navigator per tab, the selected one shown (React Navigation's bottom tabs, Flutter's `CupertinoTabScaffold`).
/// Only the shown tab's navigator is drawn: the others keep their navigators and page views (a page's own fields, its
/// `ScrollHandle`) but are not built or laid out, so ten hidden tabs cost nothing per frame. Element state a page
/// does not own (an untracked `ScrollView`'s offset) starts over when its tab shows again; keep what must survive in
/// the page's view. Only the shown navigator takes back presses and gestures. Each tab is a focus scope (`CupertinoTabScaffold`'s
/// `tabFocusNodes`): switching tabs while focus is in the shown tab (or nowhere) moves it to the new tab's last
/// focused element, or else its first focusable; focus on the tab bar stays there. Show it with a [`TabBar`] whose
/// `on_select` calls [`TabStacks::select`].
pub struct TabStacks {
    navigators: Vec<Entity<Navigator>>,
    /// One per navigator, same order.
    scopes: Vec<FocusScope>,
    selected: usize,
}

impl TabStacks {
    /// One tab per root route, the first shown.
    pub fn new(roots: impl IntoIterator<Item = Route>, cx: &mut Context<Self>) -> Self {
        let navigators: Vec<Entity<Navigator>> = roots
            .into_iter()
            .map(|root| cx.new(|cx| Navigator::new([root], cx)))
            .collect();
        for navigator in &navigators {
            cx.observe(navigator, |_, _, cx| cx.notify()).detach();
        }
        Self {
            scopes: navigators.iter().map(|_| FocusScope::new(cx)).collect(),
            navigators,
            selected: 0,
        }
    }

    /// The shown tab.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The navigators, one per tab.
    pub fn navigators(&self) -> &[Entity<Navigator>] {
        &self.navigators
    }

    /// Shows tab `ix`, moving focus into it as the type's docs say; when it already shows, pops its navigator to its
    /// root route (iOS, React Navigation). An index past the last tab is ignored.
    pub fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(navigator) = self.navigators.get(ix) else {
            return;
        };
        if ix == self.selected {
            navigator.update(cx, |navigator, cx| {
                let root = navigator.routes().first().map(|route| route.id);
                navigator.pop_until(|route| Some(route.id) == root, window, cx);
            });
        } else {
            let shown = &mut self.scopes[self.selected];
            let move_focus = may_move_focus(shown.handle(), window, cx);
            shown.leave(window, cx);
            self.selected = ix;
            if move_focus {
                self.scopes[ix].enter(window, cx);
            }
        }
        cx.notify();
    }
}

impl Render for TabStacks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown = self
            .navigators
            .get(self.selected)
            .zip(self.scopes.get(self.selected));
        div()
            .relative()
            .size_full()
            .children(shown.map(|(navigator, scope)| {
                div()
                    .size_full()
                    .track_focus(scope.handle())
                    .child(navigator.clone())
                    .children(scope.first_focusable())
            }))
    }
}

mod floating;

pub(crate) use floating::TabBarElement;

#[cfg(test)]
mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
