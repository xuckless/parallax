//! Paraphrase Labs: every Parallax piece the rest of the app does not reach, each on an experiment card.
//!
//! The page is two tables: `SECTIONS` (the groups, in order) and `CARDS` (a title, one line on what it shows, and
//! the section it sits in). `Labs::demo` draws each card's live demo; the values the demos change live on `Labs`,
//! and the widgets that keep their own state (`Pickers`) are made on first render, as Settings does.
//!
//! A chip row on top shows one section or all of them; `Labs::section` opens on one (for a deep link).

mod native;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use parallax::ext::text_selection::TextSelection;
use parallax::gpui::{
    Anchor, AnyElement, AppContext as _, Axis, BackdropMaterial, Background, Context, Entity,
    FontWeight, Image, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render,
    Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px,
};
use parallax::gpui::{
    Bounds, MouseButton, MouseDownEvent, Pixels, PointerDevice, PointerSource, Task, TouchEvent,
    TouchPhase, canvas, point, relative, size, svg,
};
use parallax::icons::{Icon, MORPHS, icon};
use parallax::motion::chain::{Builder, Effects, Presence};
use parallax::motion::motion::Repeat;
use parallax::motion::navigator::{Navigator, Route as Page, RouteContext};
use parallax::motion::{AnimateExt as _, Chain as _, ImplicitExt as _, Spring};
use parallax::motion::{AnimationController, Hero, HeroController, MaterialRectArcTween};
use parallax::platform::behaviour::{
    LongPressSelects, MagnifierKind, TextSelectionControls, current_behaviour,
};
use parallax::prelude::AnimateListExt as _;
use parallax::widgets::button::elastic::Phase;
use parallax::widgets::button_group::elastic::Mode;
use parallax::widgets::jiff::civil;
use parallax::widgets::slider::elastic::{ElasticBase, ElasticMetrics, ElasticTuning};
use parallax::widgets::split_button::elastic::{ElasticSplitButton, SplitModel, SplitState};
use parallax::widgets::switch::elastic::{SwitchBase, SwitchMetrics, SwitchTuning};
use parallax::widgets::text_field::TextField;
use parallax::widgets::{
    Align, AppBar, Avatar, AvatarSize, Card, FlexibleTitle, ListRow, Positioner, ScrollBehavior,
    VirtualList, VirtualListState,
};
use parallax::widgets::{
    Banner, BottomAppBar, Button, ButtonGroup, ButtonGroupSelection, ButtonVariant, Calendar,
    CalendarState, Checkbox, CheckboxState, Cluster, ColorPicker, ColorPickerState, DateField,
    DateFieldState, DatePicker, DatePickerState, Dialog, Divider, DropdownMenu, FloatingToolbar,
    GlassGroup, HStack, HourCycle, LevelBar, LevelMode, MenuBuilder as _, MenuItem, Modals,
    NavigationDrawer, NavigationDrawerItem, OverlayPresentation, Placement, Popover, ProgressBar,
    Radio, RadioGroup, ScrollView, Scrollbars, SegmentItem, SegmentedControl, Skeleton,
    SkeletonGroup, SkeletonShape, Space, Spacer, SpinButton, SpinButtonState, Spinner, SpinnerLook,
    SplitButton, Status, Text, TimeDial, TimeDialState, TimeField, TimeFieldState, Toast, Toasts,
    Tooltip, VStack, ZoomView, generic,
};
use parallax_style::aliases::{BOUNCE, Loop, PING, SpinExt as _};
use parallax_style::aliases::{EASE_OUT, REST, TailwindAnimateExt as _};
use parallax_style::choreo::{
    KeyframesExt as _, StaggerChildrenExt as _, StaggerFrom, keyframes, stagger,
};
use parallax_style::layout_id::LayoutIdExt as _;
use parallax_style::scroll::scroll_value;

use crate::art::{Art, Style};
use crate::state::Paraphrase;
use crate::theme::{self, ACCENTS, Palette};

/// A group of cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Hackable,
    Elastic,
    Visual,
    Feedback,
    Inputs,
    Layout,
    Recipes,
    Access,
}

/// The sections in page order: (section, deep-link name, title, one line, narrowest card column in px). To add one:
/// a variant and a row.
const SECTIONS: [(Section, &str, &str, &str, f32); 8] = [
    (
        Section::Hackable,
        "hackable",
        "Hackable widgets",
        "Change a base number and every size and spring re-derives.",
        320.,
    ),
    (
        Section::Elastic,
        "elastic",
        "Elastic family",
        "The generic widgets: value in, closure out, one brand look.",
        320.,
    ),
    (
        Section::Visual,
        "visual",
        "Light and glass",
        "Backdrop glass, icon morphs, native views and HDR light.",
        320.,
    ),
    (
        Section::Feedback,
        "feedback",
        "Display and feedback",
        "Dials, levels, banners, overlays, loaders and toasts.",
        320.,
    ),
    (
        Section::Inputs,
        "inputs",
        "Inputs and pickers",
        "Dates, times, colours, choices and a pinch to zoom.",
        320.,
    ),
    (
        Section::Layout,
        "layout",
        "Layout and bars",
        "Stacks, clusters, bottom bars, toolbars and a drawer.",
        320.,
    ),
    (
        Section::Recipes,
        "recipes",
        "Motion recipes",
        "parallax-style: stagger, keyframes, layout ids, presence, scroll.",
        320.,
    ),
    (
        Section::Access,
        "access",
        "Accessibility",
        "What a screen reader hears for each control.",
        320.,
    ),
];

impl Section {
    /// The section a deep link names (`labs:<name>`).
    pub fn named(name: &str) -> Option<Section> {
        SECTIONS.iter().find(|row| row.1 == name).map(|row| row.0)
    }
}

/// One experiment card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Demo {
    Knobs,
    Retuned,
    ElasticChoices,
    ElasticNumbers,
    ElasticButtons,
    Glass,
    Morph,
    NativeView,
    Hdr,
    Dial,
    Levels,
    Banners,
    Overlays,
    Modals,
    Scrollbar,
    Loading,
    Toasts,
    Presentations,
    Calendar,
    Dates,
    Colour,
    Choices,
    Buttons,
    Zoom,
    Stacks,
    Bars,
    Drawer,
    Stagger,
    Keyframes,
    LayoutId,
    Presence,
    ScrollTimeline,
    Shake,
    Roles,
    Pointer,
    Selection,
    AppBars,
    Virtual,
    Cards,
    Positioner,
    Controller,
    Loops,
    Hero,
}

/// The cards: (demo, section, title, what it shows). Order within a section is display order. To add one: a
/// `Demo` variant, a row, and its arm in `Labs::demo`.
const CARDS: [(Demo, Section, &str, &str); 43] = [
    (
        Demo::Knobs,
        Section::Hackable,
        "The base numbers",
        "Touch target, grid unit, stretch and settle: everything else is derived from these.",
    ),
    (
        Demo::Retuned,
        Section::Hackable,
        "Switch and slider, retuned",
        "ElasticSwitch and ElasticSlider with the metrics and tuning derived from the knobs.",
    ),
    (
        Demo::ElasticChoices,
        Section::Elastic,
        "Checkbox, radio, segmented",
        "ElasticCheckbox (with the mixed dash), ElasticRadioGroup and ElasticSegmented.",
    ),
    (
        Demo::ElasticNumbers,
        Section::Elastic,
        "Spin and split",
        "ElasticSpinButton steps a count; ElasticSplitButton keeps its main press and menu apart.",
    ),
    (
        Demo::ElasticButtons,
        Section::Elastic,
        "Buttons and groups",
        "ElasticButton's work phases and ElasticButtonGroup in its three modes.",
    ),
    (
        Demo::Glass,
        Section::Visual,
        "Glass and GlassGroup",
        "Panes refract the art behind them; in a group, nearby panes melt into one.",
    ),
    (
        Demo::Morph,
        Section::Visual,
        "Icon morphs",
        "Each pair shares a skeleton, so the strokes travel instead of cross-fading. Tap one.",
    ),
    (
        Demo::NativeView,
        Section::Visual,
        "A native view",
        "An OS view drawn through a hole in GPUI's frame, at zero copy.",
    ),
    (
        Demo::Hdr,
        Section::Visual,
        "HDR brightness",
        "Fills brighter than white, up to the display's headroom.",
    ),
    (
        Demo::Dial,
        Section::Feedback,
        "TimeDial",
        "Drag the hand; hours, then minutes.",
    ),
    (
        Demo::Levels,
        Section::Feedback,
        "LevelBar and ProgressBar",
        "Continuous and discrete levels, a determinate and an endless bar.",
    ),
    (
        Demo::Banners,
        Section::Feedback,
        "Banners",
        "A banner slides in over the content and out again.",
    ),
    (
        Demo::Overlays,
        Section::Feedback,
        "Tooltip, popover, menu",
        "Hover or long-press for the tooltip; the popover and dropdown open in place.",
    ),
    (
        Demo::Modals,
        Section::Feedback,
        "Modals",
        "A dialog, an alert and sheets from two edges.",
    ),
    (
        Demo::Scrollbar,
        Section::Feedback,
        "Scrollbar",
        "A ScrollView with overlay scrollbars that show while it moves.",
    ),
    (
        Demo::Loading,
        Section::Feedback,
        "Skeletons and spinners",
        "A skeleton post, the three spinner looks (Morph is the morphing indicator).",
    ),
    (
        Demo::Toasts,
        Section::Feedback,
        "Toasts",
        "ToastConfig puts them bottom centre, three at most; each status has its colour.",
    ),
    (
        Demo::Presentations,
        Section::Inputs,
        "One select, three presentations",
        "In place as a popover, as a sheet, and as the OS's own menu.",
    ),
    (
        Demo::Calendar,
        Section::Inputs,
        "Calendar",
        "A month grid with keyboard navigation.",
    ),
    (
        Demo::Dates,
        Section::Inputs,
        "Date and time fields",
        "DatePicker, DateField and a 12-hour TimeField, typed segment by segment.",
    ),
    (
        Demo::Colour,
        Section::Inputs,
        "ColorPicker",
        "Paraphrase's accent swatches and a free picker.",
    ),
    (
        Demo::Choices,
        Section::Inputs,
        "Radio, checkbox, combobox",
        "The themed controls, on the same values as the elastic ones above.",
    ),
    (
        Demo::Buttons,
        Section::Inputs,
        "Spin, split, group, segmented",
        "SpinButton, SplitButton, ButtonGroup and SegmentedControl in the current look.",
    ),
    (
        Demo::Zoom,
        Section::Inputs,
        "ZoomView",
        "Pinch, Ctrl + wheel or double tap to zoom; drag to pan when zoomed.",
    ),
    (
        Demo::Stacks,
        Section::Layout,
        "Stack, Spacer, Divider, Cluster",
        "A row pushed apart by a Spacer, a Divider, and chips that wrap.",
    ),
    (
        Demo::Bars,
        Section::Layout,
        "BottomAppBar and FloatingToolbar",
        "Actions with a floating action button, docked and floating.",
    ),
    (
        Demo::Drawer,
        Section::Layout,
        "NavigationDrawer",
        "A standalone drawer with a headline, badges and a divider.",
    ),
    (
        Demo::Stagger,
        Section::Recipes,
        "Stagger",
        "A grid rising in from the centre, 40 ms apart.",
    ),
    (
        Demo::Keyframes,
        Section::Recipes,
        "Keyframes",
        "A heartbeat: scale keyframes at 0, 25, 50, 75 and 100 percent.",
    ),
    (
        Demo::LayoutId,
        Section::Recipes,
        "Layout id",
        "One pill, three homes: it morphs to the option you pick.",
    ),
    (
        Demo::Presence,
        Section::Recipes,
        "Presence",
        "Rows enter and leave with their own effects.",
    ),
    (
        Demo::ScrollTimeline,
        Section::Recipes,
        "Scroll timeline",
        "The bar and the title follow the scroll, no frames of their own.",
    ),
    (
        Demo::Shake,
        Section::Recipes,
        "Shake",
        "A wrong code shakes the field.",
    ),
    (
        Demo::Roles,
        Section::Access,
        "Labels and roles",
        "Custom elements announce a role and a label, like the built-in widgets.",
    ),
    (
        Demo::Pointer,
        Section::Inputs,
        "Pointer source",
        "Which device the last press came from, and whether GPUI made it from a touch. The right pad takes raw touches.",
    ),
    (
        Demo::Selection,
        Section::Inputs,
        "Text selection",
        "Long-press, drag the handles, double tap: the rules come from this platform's row of the behaviour table.",
    ),
    (
        Demo::AppBars,
        Section::Layout,
        "App bar on scroll",
        "A flexible title that shrinks into the bar, in each of the three scroll behaviours.",
    ),
    (
        Demo::Virtual,
        Section::Layout,
        "VirtualList, 10,000 rows",
        "Only the rows on screen are built; arrows, Home and End move the highlight.",
    ),
    (
        Demo::Cards,
        Section::Layout,
        "Card",
        "Media, header, content and footer, with the surface tier handed to its controls.",
    ),
    (
        Demo::Positioner,
        Section::Feedback,
        "Positioner",
        "Tap anywhere in the box: the tag sits above the dot and flips below at the top edge.",
    ),
    (
        Demo::Controller,
        Section::Recipes,
        "AnimationController",
        "Flutter's controller: play, loop back and forth, or scrub its value by hand.",
    ),
    (
        Demo::Loops,
        Section::Recipes,
        "Spin and loops",
        "Tailwind's animate-spin forever; one bounce or ping per tap, played as keyframe rows.",
    ),
    (
        Demo::Hero,
        Section::Recipes,
        "Hero flight",
        "A small navigator of its own: tap a picture and it flies to the next page; tap it to fly back.",
    ),
];

/// A knob on the hackable widgets' base: (label, min, max, step, read, write). To add one: a row.
type Knob = (
    &'static str,
    f32,
    f32,
    f32,
    fn(&Hack) -> f32,
    fn(&mut Hack, f32),
);
const KNOBS: [Knob; 4] = [
    (
        "Touch target",
        32.,
        64.,
        2.,
        |h| h.target,
        |h, v| h.target = v,
    ),
    ("Grid unit", 2., 6., 2., |h| h.u, |h, v| h.u = v),
    (
        "Stretch",
        0.,
        0.4,
        0.02,
        |h| h.stretch_max,
        |h, v| h.stretch_max = v,
    ),
    (
        "Settle (s)",
        0.1,
        0.8,
        0.05,
        |h| h.settle_time,
        |h, v| h.settle_time = v,
    ),
];

/// The base numbers both hackable widgets share here.
#[derive(Clone, Copy)]
struct Hack {
    target: f32,
    u: f32,
    stretch_max: f32,
    settle_time: f32,
}

/// The glyphs a button group shows. To add one: a row.
const GROUP: [&str; 3] = ["Bold", "Italic", "Underline"];
/// The button group's modes, each shown on the same mask. To add one: a row.
const MODES: [(Mode, &str); 3] = [
    (Mode::Single, "Single"),
    (Mode::Multiple, "Multiple"),
    (Mode::Action, "Action"),
];
const RADIOS: [&str; 3] = ["Everyone", "Followers", "Mentioned"];
const SEGMENTS: [&str; 3] = ["Day", "Week", "Month"];
const COMBO: [&str; 6] = [
    "Lisbon",
    "London",
    "Los Angeles",
    "Lagos",
    "Lima",
    "Ljubljana",
];
const SELECT: [&str; 4] = ["For you", "Following", "Lists", "Spaces"];
const PILLS: [&str; 3] = ["Posts", "Replies", "Media"];
const CHIPS: [&str; 7] = [
    "Rust",
    "GPUI",
    "Motion",
    "Glass",
    "Accessibility",
    "Android",
    "Web",
];

/// Each select shows the same choices in another presentation. To add one: a row.
const PRESENTATIONS: [(&str, OverlayPresentation); 3] = [
    ("In place", OverlayPresentation::Popover),
    ("Sheet", OverlayPresentation::Sheet),
    ("OS menu", OverlayPresentation::Native),
];

/// HDR ramp steps: brightness over SDR white. To add one: a value.
const RAMP: [f32; 5] = [0.5, 1., 2., 4., 8.];

/// The native view each target draws (examples/native-view); the first true row is this build's.
const NATIVE: [(bool, &str); 6] = [
    (
        cfg!(target_os = "android"),
        "a SurfaceView or WebView in the Activity",
    ),
    (
        cfg!(target_os = "ios"),
        "a UIView beside GPUI's Metal layer",
    ),
    (
        cfg!(target_os = "macos"),
        "an NSView beside GPUI's Metal layer",
    ),
    (
        cfg!(target_os = "windows"),
        "a DirectComposition visual (a swap chain or WebView2)",
    ),
    (
        cfg!(target_family = "wasm"),
        "a DOM element (an iframe or canvas) over the canvas",
    ),
    (
        cfg!(target_os = "linux"),
        "a Wayland subsurface with its own buffers",
    ),
];

/// The toast buttons: (label, status, message). To add one: a row.
const TOASTS: [(&str, Status, &str); 4] = [
    ("Saved", Status::Success, "Draft saved"),
    ("Info", Status::Info, "3 new posts"),
    ("Warning", Status::Warning, "You're posting a lot"),
    ("Error", Status::Danger, "Couldn't send"),
];

/// The modal kinds a button opens.
#[derive(Clone, Copy)]
enum Modal {
    Dialog,
    Alert,
    Bottom,
    Side,
}
/// (label, kind). To add one: a variant, a row and its arm in the modal card.
const MODALS: [(&str, Modal); 4] = [
    ("Dialog", Modal::Dialog),
    ("Alert", Modal::Alert),
    ("Bottom sheet", Modal::Bottom),
    ("Side sheet", Modal::Side),
];

/// Drawer rows: (label, icon, badge). To add one: a row.
const DRAWER: [(&str, &str, Option<&str>); 4] = [
    ("Inbox", "inbox", Some("24")),
    ("Sent", "send", None),
    ("Archive", "archive", None),
    ("Trash", "trash-2", Some("3")),
];

/// Accessibility rows: (glyph, role, label). To add one: a row.
const ROLES: [(&str, Role, &str); 4] = [
    ("heart", Role::Button, "Like, 1,204 likes"),
    ("bookmark", Role::CheckBox, "Bookmark, not saved"),
    ("link", Role::Link, "paraphrase.app/labs"),
    ("image", Role::Image, "A mesh of teal and violet light"),
];

/// Pointer devices by name and glyph. To add one: a row.
const DEVICES: [(PointerDevice, &str, &str); 3] = [
    (PointerDevice::Mouse, "Mouse", "mouse"),
    (PointerDevice::Touch, "Touch", "hand"),
    (PointerDevice::Pen, "Pen", "pen-tool"),
];

/// The app bar's scroll behaviours, one segment each. To add one: a row.
const BAR_BEHAVIOURS: [(ScrollBehavior, &str); 3] = [
    (ScrollBehavior::Pinned, "Pinned"),
    (ScrollBehavior::EnterAlways, "Floating"),
    (ScrollBehavior::ExitUntilCollapsed, "Collapse"),
];

/// The controller's buttons: (label, glyph, what it does). To add one: a row.
type Control = fn(&mut AnimationController) -> Result<(), parallax::motion::Error>;
const CONTROLS: [(&str, &str, Control); 3] = [
    ("Play", "play", |c| c.toggle(None)),
    ("Loop", "repeat", |c| {
        c.repeat(Repeat {
            reverse: true,
            ..Repeat::default()
        })
    }),
    ("Stop", "square", |c| {
        c.stop();
        Ok(())
    }),
];

/// Tailwind's loops, each played once per tap as keyframe rows: (label, glyph, loop, echo: the loop plays on a copy
/// over a still glyph, as Tailwind uses ping, since it ends faded out). To add one: a row.
const LOOPS: [(&str, &str, &Loop, bool); 2] = [
    ("Bounce", "arrow-down", &BOUNCE, false),
    ("Ping", "radio", &PING, true),
];

/// Lucide's "loader-circle" as SVG data: Tailwind's animate-spin turns an `svg()` element.
const LOADER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.5" stroke-linecap="round"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>"#;

/// What a long press does, in words. To add one: a row.
const LONG_PRESS: [(LongPressSelects, &str); 2] = [
    (LongPressSelects::Word, "Long press selects the word"),
    (
        LongPressSelects::AppleCaretWhenFocused,
        "Long press moves the caret once focused, as iOS",
    ),
];
/// The magnifier, in words. To add one: a row.
const MAGNIFIERS: [(MagnifierKind, &str); 2] = [
    (
        MagnifierKind::Material,
        "a Material magnifier follows the handle",
    ),
    (MagnifierKind::None, "no magnifier"),
];
/// The selection card's text.
const SELECTABLE: &str = "Parallax ports Flutter's text selection to every target. Long-press a word, drag the \
                          handles, double tap, or Shift+click with a mouse.";

/// The hero card's pictures: (style, seed). To add one: a row.
const HEROES: [(Style, u64); 3] = [(Style::Orbits, 3), (Style::Waves, 5), (Style::Bauhaus, 9)];

/// The native view card's view: made on the card's first draw (it needs the window).
enum NativeSlot {
    Unmade,
    Shown {
        native: native::Native,
        /// GPUI frames painted so far, counted by the card.
        frames: Rc<Cell<u64>>,
        /// The last second's GPUI frames and the view's own (where it counts them).
        rates: (u64, Option<u64>),
        /// Reads the counters once a second.
        _tick: Task<()>,
    },
    /// No native view here: why.
    Missing(String),
}

/// Picture `i` as a hero: the same tag on the grid and on its page, so it flies between them.
fn picture(route: &RouteContext, i: usize, image: Arc<Image>) -> Hero {
    Hero::new(route, ("labs-hero", i), move |_, _| {
        img(image.clone())
            .size_full()
            .rounded(px(12.))
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    })
}

/// The widgets that keep their own state, made on first render (they need the window).
struct Pickers {
    dial: Entity<TimeDialState>,
    time: Entity<TimeFieldState>,
    date: Entity<DateFieldState>,
    publish: Entity<DatePickerState>,
    calendar: Entity<CalendarState>,
    colour: Entity<ColorPickerState>,
    spin: Entity<SpinButtonState>,
    split: Entity<SplitState>,
    rows: Entity<VirtualListState>,
    controller: Entity<AnimationController>,
    heroes: Entity<Navigator>,
    selection: Entity<TextField>,
}

pub struct Labs {
    pub app: Entity<Paraphrase>,
    /// The section shown alone, or all.
    only: Option<Section>,
    hack: Hack,
    on: bool,
    level: f32,
    check: bool,
    mixed: bool,
    radio: Option<usize>,
    segment: usize,
    count: i32,
    group: u8,
    /// The Action-mode group's last press, an index into `GROUP`.
    pressed_action: Option<usize>,
    phase: Phase,
    /// Bit i: `MORPHS[i]` shows its second icon.
    morphed: u8,
    melted: bool,
    banner: bool,
    picks: [Option<usize>; 3],
    city: Option<usize>,
    zoom: f32,
    drawer: usize,
    replays: usize,
    beats: usize,
    pill: usize,
    rows: Vec<usize>,
    shakes: usize,
    timeline: ScrollHandle,
    art: [Arc<Image>; 2],
    pickers: Option<Pickers>,
    /// The pointer pads: where the last press came from, and the last raw touch.
    pressed: Option<PointerSource>,
    touched: Option<(TouchPhase, PointerDevice)>,
    /// The app bar card's behaviour (a row of `BAR_BEHAVIOURS`) and its list's scroll.
    bar: usize,
    bar_scroll: ScrollHandle,
    /// The Positioner box's window bounds, measured as it paints, and the dot as a fraction of the box.
    pad: Rc<Cell<Bounds<Pixels>>>,
    dot: (f32, f32),
    /// Taps per `LOOPS` row: each replays its loop once.
    loops: [usize; 2],
    pro: bool,
    native: NativeSlot,
}

impl Labs {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        Self::section(app, None, cx)
    }

    /// Labs showing only `only` (all with `None`).
    pub fn section(app: Entity<Paraphrase>, only: Option<Section>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        let base = SwitchBase::DEFAULT;
        Labs {
            app,
            only,
            hack: Hack {
                target: base.target,
                u: base.u,
                stretch_max: base.stretch_max,
                settle_time: base.settle_time,
            },
            on: true,
            level: 62.,
            check: true,
            mixed: false,
            radio: Some(1),
            segment: 1,
            count: 2,
            group: 0b001,
            pressed_action: None,
            phase: Phase::Idle,
            morphed: 0,
            melted: false,
            banner: true,
            picks: [Some(0), Some(1), Some(2)],
            city: None,
            zoom: 1.,
            drawer: 0,
            replays: 0,
            beats: 0,
            pill: 0,
            rows: vec![0, 1, 2],
            shakes: 0,
            timeline: ScrollHandle::new(),
            art: [
                Art::new(Style::Mesh, 7, 16. / 9.).image,
                Art::new(Style::Landscape, 11, 16. / 9.).image,
            ],
            pickers: None,
            pressed: None,
            touched: None,
            bar: 2,
            bar_scroll: ScrollHandle::new(),
            pad: Rc::default(),
            dot: (0.5, 0.6),
            loops: [0; 2],
            pro: true,
            native: NativeSlot::Unmade,
        }
    }

    fn pickers(&mut self, window: &mut Window, cx: &mut Context<Self>) -> &Pickers {
        self.pickers.get_or_insert_with(|| {
            let accent = Palette::of(cx).accent;
            let dial = cx.new(|cx| TimeDialState::new(civil::time(9, 41, 0, 0), cx));
            let time = cx.new(|cx| TimeFieldState::new(window, cx).hour_cycle(HourCycle::H12, cx));
            let date = cx.new(|cx| DateFieldState::new(window, cx));
            let publish = cx.new(|cx| DatePickerState::new(window, cx));
            let calendar = cx.new(|cx| CalendarState::new(window, cx));
            let colour =
                cx.new(|cx| ColorPickerState::new("labs-colour", cx).default_value(accent));
            let spin = cx.new(|cx| {
                SpinButtonState::new(2., "Guests", window, cx)
                    .range(0., 12.)
                    .steps(1., 4.)
            });
            let split = cx.new(|cx| SplitState::new(|now| SplitModel::new(false, now), cx));
            // The readout under the split button follows its state.
            cx.observe(&split, |_, _, cx| cx.notify()).detach();
            let rows = cx.new(|cx| VirtualListState::new([10_000], cx));
            let controller = cx.new(|_| {
                AnimationController::new().with_duration(Duration::from_millis(1200))
            });
            // The card samples the controller as it draws: each change draws the card again.
            cx.observe(&controller, |_, _, cx| cx.notify()).detach();
            let pictures: Rc<[Arc<Image>]> = HEROES
                .iter()
                .map(|(style, seed)| Art::new(*style, *seed, 1.).image)
                .collect();
            let grid = Page::new(move |route, _, cx| {
                let palette = Palette::of(cx);
                let tiles = pictures.iter().enumerate().map(|(i, image)| {
                    let (navigator, image) = (route.navigator.clone(), image.clone());
                    let opened = image.clone();
                    div()
                        .id(("labs-hero-open", i))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("Open picture {}", i + 1)))
                        .flex_1()
                        .min_w_0()
                        .h(px(104.))
                        .cursor_pointer()
                        .child(picture(route, i, image).size_full())
                        .on_click(move |_, window, cx| {
                            let image = opened.clone();
                            let page = Page::new(move |route, _, cx| {
                                let palette = Palette::of(cx);
                                let navigator = route.navigator.clone();
                                div()
                                    .size_full()
                                    .p(px(12.))
                                    .bg(palette.ground)
                                    .flex()
                                    .gap(px(14.))
                                    .child(
                                        div()
                                            .id(("labs-hero-close", i))
                                            .role(Role::Button)
                                            .aria_label("Back to the pictures")
                                            .w(px(148.))
                                            .h_full()
                                            .cursor_pointer()
                                            .on_click(move |_, window, cx| {
                                                // The navigator lives as long as Labs, which draws this page.
                                                let _ = navigator
                                                    .update(cx, |nav, cx| nav.maybe_pop(window, cx));
                                            })
                                            .child(picture(route, i, image.clone()).size_full()),
                                    )
                                    .child(
                                        VStack::new(Space::Tight)
                                            .flex_1()
                                            .child(
                                                Text::body(format!("Picture {}", i + 1))
                                                    .font_weight(FontWeight::BOLD),
                                            )
                                            .child(Text::caption(
                                                "It flew here on Material's arc. Tap it to fly back.",
                                            )),
                                    )
                                    .into_any_element()
                            })
                            .name(format!("picture {}", i + 1));
                            let _ = navigator.update(cx, |nav, cx| nav.push::<()>(page, window, cx));
                        })
                });
                div()
                    .size_full()
                    .p(px(12.))
                    .bg(palette.ground)
                    .flex()
                    .gap(px(10.))
                    .children(tiles)
                    .into_any_element()
            })
            .name("pictures");
            let heroes = cx.new(|cx| {
                let mut heroes = Navigator::new([grid], cx);
                heroes.set_hero_controller(
                    HeroController::new().create_rect_tween(MaterialRectArcTween::new),
                    cx,
                );
                heroes
            });
            let selection = cx.new(|cx| {
                TextField::new("labs-selection", cx)
                    .multi_line(3, Some(5), None)
            });
            selection.update(cx, |field, cx| field.set_text(SELECTABLE, window, cx));
            Pickers {
                dial,
                time,
                date,
                publish,
                calendar,
                colour,
                spin,
                split,
                rows,
                controller,
                heroes,
                selection,
            }
        })
    }

    /// The live demo on card `demo`.
    fn demo(&mut self, demo: Demo, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let this = cx.entity().downgrade();
        match demo {
            Demo::Knobs => VStack::new(Space::Related)
                .children(KNOBS.iter().enumerate().map(
                    |(i, (label, min, max, step, read, write))| {
                        let write = *write;
                        generic::Slider::new(("labs-knob", i), read(&self.hack))
                            .label(*label)
                            .range(*min, *max)
                            .step(*step)
                            .on_change(cx.listener(move |this, v: &f32, _, cx| {
                                write(&mut this.hack, *v);
                                cx.notify();
                            }))
                    },
                ))
                .into_any_element(),
            Demo::Retuned => {
                let h = self.hack;
                let sm = SwitchMetrics::derive(SwitchBase {
                    target: h.target,
                    u: h.u,
                    stretch_max: h.stretch_max,
                    settle_time: h.settle_time,
                    ..SwitchBase::DEFAULT
                });
                let em = ElasticMetrics::derive(ElasticBase {
                    target: h.target,
                    u: h.u,
                    stretch_max: h.stretch_max,
                    settle_time: h.settle_time,
                    ..ElasticBase::DEFAULT
                });
                VStack::new(Space::Group)
                    .child(
                        generic::Switch::new("labs-retuned-switch", self.on)
                            .label("Wi-Fi")
                            .metrics(sm)
                            .tuning(SwitchTuning::derive(&sm))
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                this.on = *on;
                                cx.notify();
                            })),
                    )
                    .child(
                        generic::Slider::new("labs-retuned-slider", self.level)
                            .label("Volume")
                            .metrics(em)
                            .tuning(ElasticTuning::derive(&em))
                            .on_change(cx.listener(|this, v: &f32, _, cx| {
                                this.level = *v;
                                cx.notify();
                            })),
                    )
                    .child(Text::caption(format!(
                        "Track {:.0} × {:.0} px, ring {:.0} px. Drag fast to see the stretch.",
                        sm.track_w, sm.track_h, sm.ring_w
                    )))
                    .into_any_element()
            }
            Demo::ElasticChoices => VStack::new(Space::Group)
                .child(
                    HStack::new(Space::Group)
                        .child(
                            generic::Checkbox::new("labs-e-check", self.check)
                                .label("Show replies")
                                .on_change(cx.listener(|this, v: &bool, _, cx| {
                                    this.check = *v;
                                    cx.notify();
                                })),
                        )
                        .child(
                            generic::Checkbox::new("labs-e-mixed", self.mixed)
                                .mixed(!self.mixed)
                                .label("Some")
                                .on_change(cx.listener(|this, v: &bool, _, cx| {
                                    this.mixed = *v;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    generic::RadioGroup::new("labs-e-radio", self.radio, RADIOS).on_change(
                        cx.listener(|this, i: &usize, _, cx| {
                            this.radio = Some(*i);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    generic::Segmented::new("labs-e-seg", self.segment, SEGMENTS).on_change(
                        cx.listener(|this, i: &usize, _, cx| {
                            this.segment = *i;
                            cx.notify();
                        }),
                    ),
                )
                .into_any_element(),
            Demo::ElasticNumbers => {
                let split = self.pickers(window, cx).split.clone();
                let state = split.read(cx).value();
                VStack::new(Space::Group)
                    .child(
                        generic::SpinButton::new("labs-e-spin", self.count, "Guests")
                            .range(0, 12, 1)
                            .on_change(cx.listener(|this, v: &i32, _, cx| {
                                this.count = *v;
                                cx.notify();
                            })),
                    )
                    .child(ElasticSplitButton::new(&split, "Post"))
                    .child(Text::caption(format!(
                        "Posted {} times · menu {}",
                        state.activations,
                        if state.open { "open" } else { "closed" }
                    )))
                    .into_any_element()
            }
            Demo::ElasticButtons => VStack::new(Space::Group)
                .child(
                    generic::Button::new("labs-e-button", "Post")
                        .phase(self.phase)
                        .phase_labels("Posting…", "Posted")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.phase = Phase::Loading;
                            cx.notify();
                            // Pretend the network: loading for a beat, done for another, then idle again.
                            cx.spawn(async move |this, cx| {
                                for phase in [Phase::Done, Phase::Idle] {
                                    cx.background_executor()
                                        .timer(Duration::from_millis(1200))
                                        .await;
                                    let set = this.update(cx, |this, cx| {
                                        this.phase = phase;
                                        cx.notify();
                                    });
                                    if set.is_err() {
                                        return;
                                    }
                                }
                            })
                            .detach();
                        })),
                )
                .children(MODES.iter().enumerate().map(|(i, (mode, name))| {
                    // Action buttons hold no state: each press reports its own bit, so the group shows none lit
                    // and the caption names the last press.
                    let (mask, caption) = match mode {
                        Mode::Action => (
                            0,
                            match self.pressed_action {
                                Some(at) => format!("{name} · pressed {}", GROUP[at]),
                                None => name.to_string(),
                            },
                        ),
                        Mode::Single | Mode::Multiple => (self.group, name.to_string()),
                    };
                    let mode = *mode;
                    VStack::new(Space::Tight)
                        .child(Text::caption(caption))
                        .child(
                            generic::ButtonGroup::new(("labs-e-group", i), mode, mask, GROUP)
                                .on_change(cx.listener(move |this, mask: &u8, _, cx| {
                                    match mode {
                                        Mode::Action => {
                                            this.pressed_action =
                                                Some(mask.trailing_zeros() as usize)
                                                    .filter(|at| *at < GROUP.len())
                                        }
                                        Mode::Single | Mode::Multiple => this.group = *mask,
                                    }
                                    cx.notify();
                                })),
                        )
                }))
                .into_any_element(),
            Demo::Glass => {
                let gap = window.animated(
                    "labs-glass-gap",
                    if self.melted { 0f32 } else { 28. },
                    Spring::GENTLE,
                    cx,
                );
                let pane = |glyph: &'static str| {
                    div()
                        .size(px(68.))
                        .rounded(px(22.))
                        .backdrop(BackdropMaterial::clear())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(glyph).size(px(26.)).color(palette.scrim))
                };
                VStack::new(Space::Related)
                    .child(
                        div()
                            .relative()
                            .h(px(200.))
                            .rounded(px(14.))
                            .overflow_hidden()
                            .child(
                                img(self.art[0].clone())
                                    .absolute()
                                    .inset_0()
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(16.))
                                    .child(
                                        GlassGroup::new()
                                            .merge(px(14.))
                                            .flex()
                                            .gap(px(gap))
                                            .child(pane("sun"))
                                            .child(pane("moon"))
                                            .child(pane("sparkles")),
                                    )
                                    .child(
                                        div()
                                            .px(px(14.))
                                            .py(px(6.))
                                            .rounded_full()
                                            .backdrop(BackdropMaterial::frosted(14.))
                                            .child(
                                                Text::caption("Frosted").text_color(palette.scrim),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        generic::Switch::new("labs-melt", self.melted)
                            .label("Melt together")
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                this.melted = *on;
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
            Demo::Morph => Cluster::new(Space::Related)
                .children(MORPHS.iter().enumerate().map(|(i, pair)| {
                    let on = self.morphed & (1 << i) != 0;
                    let t = window.animated(
                        ("labs-morph", i),
                        if on { 1f32 } else { 0. },
                        Spring::SNAPPY,
                        cx,
                    );
                    let label = format!("{} to {}", pair.a, pair.b);
                    div()
                        .id(("labs-morph-tile", i))
                        .role(Role::Button)
                        .aria_label(SharedString::from(label))
                        .size(px(60.))
                        .rounded(px(16.))
                        .bg(palette.raised)
                        .hover(|s| s.bg(palette.raised_hover))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            Icon::morph(pair.a, pair.b, t)
                                .size(px(28.))
                                .color(palette.text),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.morphed ^= 1 << i;
                            cx.notify();
                        }))
                }))
                .into_any_element(),
            Demo::NativeView => {
                if matches!(self.native, NativeSlot::Unmade) {
                    self.native = match native::make(window, cx) {
                        Ok(native) => {
                            let frames: Rc<Cell<u64>> = Rc::default();
                            let mut last = (0, native.frames());
                            // Once a second: the last second's frames, GPUI's and the view's. The readout's own
                            // redraw is the one GPUI frame a second while only the view moves.
                            let tick = cx.spawn(async move |this, cx| {
                                loop {
                                    cx.background_executor().timer(Duration::from_secs(1)).await;
                                    let read = this.update(cx, |labs, cx| {
                                        if let NativeSlot::Shown {
                                            native,
                                            frames,
                                            rates,
                                            ..
                                        } = &mut labs.native
                                        {
                                            let now = (frames.get(), native.frames());
                                            *rates = (
                                                now.0 - last.0,
                                                now.1.zip(last.1).map(|(now, then)| now - then),
                                            );
                                            last = now;
                                            cx.notify();
                                        }
                                    });
                                    if read.is_err() {
                                        return;
                                    }
                                }
                            });
                            NativeSlot::Shown {
                                native,
                                frames,
                                rates: (0, None),
                                _tick: tick,
                            }
                        }
                        Err(why) => NativeSlot::Missing(why),
                    };
                }
                let here = NATIVE
                    .iter()
                    .find(|row| row.0)
                    .map_or("no native view on this target", |row| row.1);
                match &self.native {
                    NativeSlot::Shown {
                        native,
                        frames,
                        rates,
                        ..
                    } => {
                        let frames = frames.clone();
                        // Counts every frame GPUI paints with the card on screen.
                        let counter =
                            canvas(|_, _, _| {}, move |_, _, _, _| frames.set(frames.get() + 1))
                                .absolute()
                                .size_0();
                        let view_rate = rates
                            .1
                            .map_or("draws on its own".into(), |n| format!("{n} frames/s"));
                        VStack::new(Space::Related)
                            .child(
                                div()
                                    .relative()
                                    .h(px(170.))
                                    .overflow_hidden()
                                    .bg(palette.raised)
                                    .child(native.view().clone())
                                    // GPUI over the hole: whatever paints after the view covers it.
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(10.))
                                            .left(px(10.))
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded_full()
                                            .bg(palette.scrim)
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(icon("layers").size(px(14.)).color(palette.on_media))
                                            .child(Text::caption("GPUI on top").text_color(palette.on_media)),
                                    )
                                    .child(counter),
                            )
                            .children(native.extra(window, cx))
                            .child(
                                HStack::new(Space::Related)
                                    .child(
                                        Text::body(match rates.0 {
                                            1 => "GPUI 1 frame/s".to_string(),
                                            n => format!("GPUI {n} frames/s"),
                                        })
                                            .font_weight(FontWeight::SEMIBOLD),
                                    )
                                    .child(Text::muted(format!("view {view_rate}"))),
                            )
                            .child(Text::caption(format!(
                                "On this build: {here}. While only the view moves GPUI draws just this line, once a \
                                 second (the spinners and loops on other cards draw too: pick this section alone)."
                            )))
                            .into_any_element()
                    }
                    NativeSlot::Missing(_) | NativeSlot::Unmade => {
                        let why = match &self.native {
                            NativeSlot::Missing(why) => why.clone(),
                            NativeSlot::Shown { .. } | NativeSlot::Unmade => String::new(),
                        };
                        div()
                            .h(px(150.))
                            .rounded(px(14.))
                            .border_2()
                            .border_dashed()
                            .border_color(palette.hairline)
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(8.))
                            .px(px(16.))
                            .child(icon("app-window").size(px(28.)).color(palette.muted))
                            .child(
                                Text::body("No native view here").font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(div().text_center().child(Text::caption(why)))
                            .into_any_element()
                    }
                }
            }
            Demo::Hdr => {
                let headroom = window.hdr_headroom();
                VStack::new(Space::Related)
                    .child(
                        HStack::new(Space::Tight).children(RAMP.iter().map(|b| {
                            VStack::new(Space::Tight)
                                .flex_1()
                                .child(
                                    div()
                                        .h(px(64.))
                                        .rounded(px(12.))
                                        .border_1()
                                        .border_color(palette.hairline)
                                        .bg(Background::from(palette.gold).brightness(*b)),
                                )
                                .child(div().text_center().child(Text::caption(format!("×{b}"))))
                        })),
                    )
                    .child(Text::caption(format!(
                        "This window shows up to {headroom:.1}× SDR white; brighter steps clamp there."
                    )))
                    .into_any_element()
            }
            Demo::Dial => {
                let dial = self.pickers(window, cx).dial.clone();
                div()
                    .flex()
                    .justify_center()
                    .child(TimeDial::new("labs-dial", &dial).accessibility_id("labs-dial"))
                    .into_any_element()
            }
            Demo::Levels => VStack::new(Space::Group)
                .child(
                    LevelBar::new("labs-level")
                        .range(0., 100.)
                        .value(self.level)
                        .value_text(format!("{:.0} percent", self.level))
                        .accessibility_label("Signal"),
                )
                .child(
                    LevelBar::new("labs-level-discrete")
                        .mode(LevelMode::Discrete)
                        .range(0., 5.)
                        .value((self.level / 20.).round())
                        .accessibility_label("Strength"),
                )
                .child(
                    ProgressBar::new("labs-progress")
                        .range(0., 100.)
                        .value(Some(self.level))
                        .accessibility_label("Upload"),
                )
                .child(
                    ProgressBar::new("labs-progress-endless")
                        .value(None)
                        .accessibility_label("Syncing"),
                )
                .child(Text::caption("The Volume slider above drives these."))
                .into_any_element(),
            Demo::Banners => VStack::new(Space::Related)
                .child(
                    div()
                        .relative()
                        .min_h(px(96.))
                        .rounded(px(14.))
                        .overflow_hidden()
                        .bg(palette.raised)
                        .child(
                            Banner::new("labs-banner")
                                .title("You're offline. Posts will send when you reconnect.")
                                .button_label("Retry")
                                .on_button(|_, window, cx| {
                                    crate::state::toast("Still offline", window, cx)
                                })
                                .revealed(self.banner),
                        ),
                )
                .child(
                    generic::Switch::new("labs-banner-on", self.banner)
                        .label("Show banner")
                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                            this.banner = *on;
                            cx.notify();
                        })),
                )
                .into_any_element(),
            Demo::Overlays => Cluster::new(Space::Related)
                .child(
                    Tooltip::new("labs-tip", "Saves a copy only you can see")
                        .placement(Placement::Top)
                        .trigger(
                            Button::new("labs-tip-trigger")
                                .label("Tooltip")
                                .variant(ButtonVariant::Outline),
                        ),
                )
                .child(
                    Popover::new("labs-popover")
                        .accessibility_label("About Labs")
                        .trigger(
                            Button::new("labs-pop-trigger")
                                .label("Popover")
                                .variant(ButtonVariant::Outline),
                        )
                        .content(|_, _, _| {
                            div()
                                .p(px(16.))
                                .w(px(240.))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(Text::body("Paraphrase Labs").font_weight(FontWeight::BOLD))
                                .child(Text::muted(
                                    "Experiments may change or vanish between releases.",
                                ))
                        }),
                )
                .child(
                    DropdownMenu::new("labs-menu")
                        .accessibility_label("Post options")
                        .trigger(
                            Button::new("labs-menu-trigger")
                                .label("Menu")
                                .variant(ButtonVariant::Outline),
                        )
                        .items([
                            MenuItem::new("Pin to profile").shortcut("P"),
                            MenuItem::checkbox("Show replies", self.check),
                            MenuItem::separator(),
                            MenuItem::submenu("Who can reply", RADIOS.map(MenuItem::new)),
                            MenuItem::separator(),
                            MenuItem::new("Delete").danger(),
                        ]),
                )
                .into_any_element(),
            Demo::Modals => Cluster::new(Space::Related)
                .children(MODALS.iter().map(|(label, kind)| {
                    let kind = *kind;
                    Button::new(SharedString::from(format!("labs-modal-{label}")))
                        .label(*label)
                        .variant(ButtonVariant::Secondary)
                        .on_click(move |_, window, cx| {
                            let opened =
                                Modals::open(window, cx, move |dialog: Dialog, _, _| match kind {
                                    Modal::Dialog => dialog
                                        .title("Turn on Labs?")
                                        .description(
                                            "Experiments may change or vanish between releases.",
                                        )
                                        .width(px(400.)),
                                    Modal::Alert => dialog
                                        .alert()
                                        .title("Delete post?")
                                        .description("This can't be undone.")
                                        .on_ok(|_, _| true),
                                    Modal::Bottom => dialog
                                        .sheet(Placement::Bottom)
                                        .title("Share")
                                        .content(|_, _, _| {
                                            div().p(px(16.)).child(Text::muted(
                                                "Copy link, send in a message, or share elsewhere.",
                                            ))
                                        }),
                                    Modal::Side => dialog
                                        .sheet(Placement::Right)
                                        .title("Filters")
                                        .width(px(320.))
                                        .content(|_, _, _| {
                                            div().p(px(16.)).child(Text::muted(
                                                "Side sheets suit wide windows.",
                                            ))
                                        }),
                                });
                            if let Err(error) = opened {
                                log::error!("paraphrase: cannot open the modal: {error}");
                            }
                        })
                }))
                .into_any_element(),
            Demo::Scrollbar => ScrollView::new("labs-scrollbar")
                .scrollbar(Scrollbars::default())
                .accessibility_label("Trends")
                .h(px(180.))
                .rounded(px(12.))
                .bg(palette.raised)
                .child(div().flex().flex_col().children((1..=24).map(|n| {
                    div()
                        .px(px(14.))
                        .py(px(8.))
                        .flex()
                        .justify_between()
                        .child(Text::body(format!("#{n} trending")))
                        .child(Text::caption(format!("{}K posts", 40 - n)))
                })))
                .into_any_element(),
            Demo::Loading => VStack::new(Space::Group)
                .child(
                    SkeletonGroup::new("labs-skeleton")
                        .accessibility_label("Loading a post")
                        .flex()
                        .gap(px(12.))
                        .child(
                            Skeleton::new("labs-sk-avatar")
                                .shape(SkeletonShape::Circle)
                                .size(px(40.)),
                        )
                        .child(
                            Skeleton::new("labs-sk-text")
                                .shape(SkeletonShape::Text { lines: 3 })
                                .flex_1(),
                        ),
                )
                .child(
                    HStack::new(Space::Group).items_center().children(
                        [
                            SpinnerLook::Circular,
                            SpinnerLook::Spokes,
                            SpinnerLook::Morph,
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, look)| {
                            Spinner::new(("labs-spinner", i))
                                .look(look)
                                .accessibility_label("Loading")
                        }),
                    ),
                )
                .into_any_element(),
            Demo::Toasts => Cluster::new(Space::Related)
                .children(TOASTS.iter().map(|(label, status, text)| {
                    let (status, text) = (*status, *text);
                    Button::new(SharedString::from(format!("labs-toast-{label}")))
                        .label(*label)
                        .variant(ButtonVariant::Secondary)
                        .on_click(move |_, window, cx| {
                            let shown = Toasts::configure(window, cx, |c| {
                                c.placement(Anchor::BottomCenter).max_visible(3)
                            })
                            .and_then(|_| {
                                Toasts::show(
                                    window,
                                    cx,
                                    Toast::new(text).status(status).action("Undo", |_, _| {}),
                                )
                            });
                            if let Err(error) = shown {
                                log::error!("paraphrase: cannot show a toast: {error}");
                            }
                        })
                }))
                .into_any_element(),
            Demo::Presentations => VStack::new(Space::Related)
                .children(
                    PRESENTATIONS
                        .iter()
                        .enumerate()
                        .map(|(i, (label, presentation))| {
                            generic::Select::new(("labs-select", i), self.picks[i], SELECT)
                                .label(*label)
                                .presentation(*presentation)
                                .on_change(cx.listener(move |this, v: &Option<usize>, _, cx| {
                                    this.picks[i] = *v;
                                    cx.notify();
                                }))
                        }),
                )
                .into_any_element(),
            Demo::Calendar => {
                let calendar = self.pickers(window, cx).calendar.clone();
                Calendar::new("labs-calendar", &calendar).into_any_element()
            }
            Demo::Dates => {
                let p = self.pickers(window, cx);
                let (time, date, publish) = (p.time.clone(), p.date.clone(), p.publish.clone());
                VStack::new(Space::Group)
                    .child(
                        DatePicker::new("labs-date", &publish)
                            .label("Publish on")
                            .placeholder("Pick a day"),
                    )
                    .child(DateField::new("labs-date-field", &date).label("Birthday"))
                    .child(TimeField::new("labs-time-field", &time).label("Quiet hours from"))
                    .into_any_element()
            }
            Demo::Colour => {
                let colour = self.pickers(window, cx).colour.clone();
                ColorPicker::new(&colour)
                    .swatches(ACCENTS.iter().map(|(_, c)| theme::accent(*c)))
                    .accessibility_label("Highlight colour")
                    .into_any_element()
            }
            Demo::Choices => VStack::new(Space::Group)
                .child(
                    RadioGroup::new("labs-radio")
                        .accessibility_label("Who can reply")
                        .selected_index(self.radio)
                        .radios(RADIOS.iter().map(|label| Radio::new(*label).child(*label)))
                        .on_change({
                            let this = this.clone();
                            move |i, _, _, cx| {
                                this.update(cx, |this, cx| {
                                    this.radio = Some(i);
                                    cx.notify();
                                })
                                .ok();
                            }
                        }),
                )
                .child(
                    Checkbox::new("labs-checkbox")
                        .checked(self.check)
                        .child("Show replies")
                        .on_change({
                            let this = this.clone();
                            move |state, _, _, cx| {
                                let on = state == CheckboxState::Checked;
                                this.update(cx, |this, cx| {
                                    this.check = on;
                                    cx.notify();
                                })
                                .ok();
                            }
                        }),
                )
                .child(
                    generic::Combobox::new("labs-combo", self.city, COMBO)
                        .label("City")
                        .placeholder("Type to filter")
                        .on_change(cx.listener(|this, v: &Option<usize>, _, cx| {
                            this.city = *v;
                            cx.notify();
                        })),
                )
                .into_any_element(),
            Demo::Buttons => {
                let p = self.pickers(window, cx);
                let spin = p.spin.clone();
                let mask = self.group;
                VStack::new(Space::Group)
                    .child(SpinButton::new("labs-spin", &spin).accessibility_label("Guests"))
                    .child(
                        SplitButton::new("labs-split")
                            .label("Post")
                            .dropdown_label("More ways to post")
                            .items([MenuItem::new("Schedule"), MenuItem::new("Save draft")])
                            .on_click(|_, window, cx| crate::state::toast("Posted", window, cx)),
                    )
                    .child(
                        ButtonGroup::new("Text style")
                            .items(GROUP.iter().map(|label| SegmentItem::new(*label)))
                            .selection(ButtonGroupSelection::Multiple(
                                (0..GROUP.len()).filter(|i| mask & (1 << i) != 0).collect(),
                            ))
                            .on_select({
                                let this = this.clone();
                                move |i, _, cx| {
                                    this.update(cx, |this, cx| {
                                        this.group ^= 1 << i;
                                        cx.notify();
                                    })
                                    .ok();
                                }
                            }),
                    )
                    .child(
                        SegmentedControl::new("Range")
                            .segments(SEGMENTS.iter().map(|label| SegmentItem::new(*label)))
                            .selected(self.segment)
                            .on_change(move |i, _, cx| {
                                this.update(cx, |this, cx| {
                                    this.segment = i;
                                    cx.notify();
                                })
                                .ok();
                            }),
                    )
                    .into_any_element()
            }
            Demo::Zoom => VStack::new(Space::Related)
                .child(
                    div().h(px(200.)).rounded(px(14.)).overflow_hidden().child(
                        ZoomView::new(
                            "labs-zoom",
                            img(self.art[1].clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .max_scale(4.)
                        .accessibility_label("Landscape, zoomable")
                        .on_change(cx.listener(|this, scale: &f32, _, cx| {
                            this.zoom = *scale;
                            cx.notify();
                        }))
                        .size_full(),
                    ),
                )
                .child(Text::caption(format!("{:.1}×", self.zoom)))
                .into_any_element(),
            Demo::Stacks => VStack::new(Space::Related)
                .child(
                    HStack::new(Space::Related)
                        .items_center()
                        .child(div().size(px(36.)).rounded_full().bg(palette.accent))
                        .child(
                            VStack::new(Space::Tight)
                                .child(Text::body("Paraphrase").font_weight(FontWeight::BOLD))
                                .child(Text::caption("@paraphrase")),
                        )
                        .child(Spacer::new())
                        .child(
                            Button::new("labs-follow")
                                .label("Follow")
                                .variant(ButtonVariant::Primary),
                        ),
                )
                .child(Divider::horizontal().color(palette.hairline))
                .child(
                    Cluster::new(Space::Tight).children(CHIPS.iter().map(|chip| {
                        div()
                            .px(px(12.))
                            .py(px(5.))
                            .rounded_full()
                            .border_1()
                            .border_color(palette.hairline)
                            .child(Text::caption(*chip))
                    })),
                )
                .into_any_element(),
            Demo::Bars => {
                let glyph = |id: &'static str, glyph: &'static str| {
                    Button::new(id)
                        .icon(icon(glyph))
                        .variant(ButtonVariant::Ghost)
                };
                VStack::new(Space::Group)
                    .child(
                        div()
                            .rounded(px(14.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(palette.hairline)
                            .child(
                                BottomAppBar::new("labs-bottom-bar")
                                    .label("Compose actions")
                                    .safe_area(false)
                                    .action(glyph("labs-bab-image", "image"))
                                    .action(glyph("labs-bab-mic", "mic"))
                                    .action(glyph("labs-bab-poll", "list"))
                                    .fab(
                                        Button::new("labs-bab-fab")
                                            .icon(icon("plus"))
                                            .variant(ButtonVariant::Fab),
                                    ),
                            ),
                    )
                    .child(
                        div().flex().justify_center().child(
                            FloatingToolbar::new("Formatting")
                                .axis(Axis::Horizontal)
                                .buttons([
                                    glyph("labs-ft-bold", "bold"),
                                    glyph("labs-ft-italic", "italic"),
                                    glyph("labs-ft-link", "link"),
                                ])
                                .fab(
                                    Button::new("labs-ft-fab")
                                        .icon(icon("send"))
                                        .variant(ButtonVariant::Fab),
                                ),
                        ),
                    )
                    .into_any_element()
            }
            Demo::Drawer => NavigationDrawer::new("Mail")
                .headline("Mail")
                .items(DRAWER.iter().map(|(label, glyph, badge)| {
                    let item = NavigationDrawerItem::new(*label).icon(icon(*glyph));
                    match badge {
                        Some(badge) => item.badge(*badge),
                        None => item,
                    }
                }))
                .divider()
                .item(NavigationDrawerItem::new("Settings").icon(icon("settings")))
                .selected(self.drawer)
                .on_select(move |i, _, cx| {
                    this.update(cx, |this, cx| {
                        this.drawer = i;
                        cx.notify();
                    })
                    .ok();
                })
                .w_full()
                .into_any_element(),
            Demo::Stagger => VStack::new(Space::Related)
                .child(
                    div().flex().flex_wrap().gap(px(8.)).children(
                        (0..12)
                            .map(|i| {
                                div()
                                    .size(px(36.))
                                    .rounded(px(10.))
                                    .bg(palette.accent.opacity(0.35 + 0.05 * i as f32))
                            })
                            .animate_list(("labs-stagger", self.replays), Duration::ZERO)
                            .fade_in()
                            .slide_y(0.5, 0.)
                            .curve(EASE_OUT)
                            .stagger_children(
                                stagger(Duration::from_millis(40)).from(StaggerFrom::Center),
                            ),
                    ),
                )
                .child(
                    Button::new("labs-stagger-replay")
                        .label("Replay")
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.replays += 1;
                            cx.notify();
                        })),
                )
                .into_any_element(),
            Demo::Keyframes => {
                let heart = icon("heart").size(px(44.)).color(palette.like);
                let heart = match self.beats {
                    0 => heart.into_any_element(),
                    n => heart
                        .animate(("labs-beat", n))
                        .scale_keyframes(keyframes([
                            (0., 1.),
                            (0.25, 1.35),
                            (0.5, 0.9),
                            (0.75, 1.12),
                            (1., 1.),
                        ]))
                        .duration(Duration::from_millis(700))
                        .into_any_element(),
                };
                HStack::new(Space::Group)
                    .items_center()
                    .child(
                        div()
                            .size(px(64.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(heart),
                    )
                    .child(
                        Button::new("labs-beat-button")
                            .label("Beat")
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.beats += 1;
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
            Demo::LayoutId => HStack::new(Space::Tight)
                .p(px(4.))
                .rounded_full()
                .bg(palette.raised)
                .children(PILLS.iter().enumerate().map(|(i, label)| {
                    let on = self.pill == i;
                    div()
                        .id(("labs-pill", i))
                        .role(Role::Tab)
                        .aria_label(*label)
                        .relative()
                        .flex_1()
                        .py(px(8.))
                        .flex()
                        .justify_center()
                        .cursor_pointer()
                        .when(on, |tab| {
                            tab.child(
                                div()
                                    .layout_id("labs-pill")
                                    .absolute()
                                    .inset_0()
                                    .rounded_full()
                                    .bg(palette.accent),
                            )
                        })
                        .child(
                            div().relative().child(
                                Text::body(*label)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if on { palette.on_accent } else { palette.text }),
                            ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pill = i;
                            cx.notify();
                        }))
                }))
                .into_any_element(),
            Demo::Presence => {
                let rows: Vec<(parallax::gpui::ElementId, Builder)> = self
                    .rows
                    .iter()
                    .map(|n| {
                        let n = *n;
                        let build: Builder = Rc::new(move |_, cx| {
                            let palette = Palette::of(cx);
                            div()
                                .mb(px(6.))
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(px(10.))
                                .bg(palette.raised)
                                .child(Text::body(format!("Draft {}", n + 1)))
                                .into_any_element()
                        });
                        (("labs-row", n).into(), build)
                    })
                    .collect();
                VStack::new(Space::Related)
                    .child(
                        Presence::new("labs-presence", div().flex().flex_col().min_h(px(132.)))
                            .entering(
                                Effects::new()
                                    .animate_in(REST.fade(0).zoom(92))
                                    .curve(EASE_OUT),
                            )
                            .exiting(Effects::new().animate_out(REST.fade(0)))
                            .children(rows),
                    )
                    .child(
                        HStack::new(Space::Related)
                            .child(
                                Button::new("labs-row-add")
                                    .label("Add")
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let next = this.rows.iter().max().map_or(0, |n| n + 1);
                                        if this.rows.len() < 4 {
                                            this.rows.push(next);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("labs-row-remove")
                                    .label("Remove")
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.rows.is_empty() {
                                            this.rows.remove(0);
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element()
            }
            Demo::ScrollTimeline => {
                let progress = scroll_value(&self.timeline, [0., 400.], [0f32, 1.]);
                VStack::new(Space::Tight)
                    .child(
                        div().h(px(4.)).rounded_full().bg(palette.hairline).child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(palette.accent)
                                .w(parallax::gpui::relative(progress)),
                        ),
                    )
                    .child(
                        div()
                            .pt(px(8.))
                            .opacity(1. - progress * 0.7)
                            .child(Text::body("Scroll the list").font_weight(FontWeight::BOLD)),
                    )
                    .child(
                        div()
                            .id("labs-timeline")
                            .h(px(150.))
                            .overflow_y_scroll()
                            .track_scroll(&self.timeline)
                            .children((1..=20).map(|n| {
                                div()
                                    .py(px(6.))
                                    .child(Text::muted(format!("Line {n} of the story")))
                            })),
                    )
                    .into_any_element()
            }
            Demo::Shake => {
                let field = generic::TextField::new("labs-code", "")
                    .placeholder("6-digit code")
                    .label("Confirmation code");
                let field = match self.shakes {
                    0 => field.into_any_element(),
                    n => field
                        .animate(("labs-shake", n))
                        .shake_x(None, px(8.))
                        .duration(Duration::from_millis(420))
                        .into_any_element(),
                };
                VStack::new(Space::Related)
                    .child(field)
                    .child(
                        Button::new("labs-shake-button")
                            .label("Verify")
                            .variant(ButtonVariant::Primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.shakes += 1;
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
            Demo::Roles => VStack::new(Space::Tight)
                .children(ROLES.iter().enumerate().map(|(i, (glyph, role, label))| {
                    HStack::new(Space::Related)
                        .items_center()
                        .py(px(6.))
                        .child(
                            div()
                                .id(("labs-role", i))
                                .role(*role)
                                .aria_label(*label)
                                .size(px(40.))
                                .rounded_full()
                                .bg(palette.raised)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(*glyph).size(px(20.)).color(palette.text)),
                        )
                        .child(
                            VStack::new(Space::Tight)
                                .flex_1()
                                .min_w_0()
                                .child(Text::body(format!("\u{201c}{label}\u{201d}")))
                                .child(Text::caption(format!("{role:?}"))),
                        )
                }))
                .into_any_element(),
            Demo::Pointer => {
                let device = |d: PointerDevice| {
                    DEVICES
                        .iter()
                        .find(|row| row.0 == d)
                        .map_or(("Pointer", "pointer"), |row| (row.1, row.2))
                };
                let (press_glyph, press_title, press_detail) = match self.pressed {
                    None => (
                        "mouse-pointer-click",
                        "Press here",
                        "Click, tap or use a pen",
                    ),
                    Some(source) => {
                        let (name, glyph) = device(source.device);
                        let how = match source.synthesized {
                            true => "GPUI made this click from a touch",
                            false => "Straight from the device",
                        };
                        (glyph, name, how)
                    }
                };
                let (touch_glyph, touch_title) = match self.touched {
                    None => ("hand", "Touch here".to_string()),
                    Some((phase, d)) => {
                        let (name, glyph) = device(d);
                        (glyph, format!("{name} {phase:?}"))
                    }
                };
                let pad = |id: &'static str, label: &'static str| {
                    div()
                        .id(id)
                        .role(Role::Button)
                        .aria_label(label)
                        .flex_1()
                        .min_w_0()
                        .h(px(136.))
                        .p(px(10.))
                        .rounded(px(14.))
                        .border_1()
                        .border_color(palette.hairline)
                        .bg(palette.raised)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(6.))
                        .cursor_pointer()
                };
                HStack::new(Space::Related)
                    .child(
                        pad("labs-pointer-press", "Press pad")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                                    this.pressed = window.pointer_source();
                                    cx.notify();
                                }),
                            )
                            .child(icon(press_glyph).size(px(28.)).color(palette.accent))
                            .child(Text::body(press_title).font_weight(FontWeight::BOLD))
                            .child(div().text_center().child(Text::caption(press_detail))),
                    )
                    .child(
                        // Listening to touches opts this pad out of GPUI's touch-to-mouse clicks.
                        pad("labs-pointer-touch", "Touch pad")
                            .on_touch(cx.listener(|this, event: &TouchEvent, _, cx| {
                                this.touched = Some((event.phase, event.device));
                                cx.notify();
                            }))
                            .child(icon(touch_glyph).size(px(28.)).color(palette.accent))
                            .child(Text::body(touch_title).font_weight(FontWeight::BOLD))
                            .child(
                                div()
                                    .text_center()
                                    .child(Text::caption("Raw touches; a mouse never lands here")),
                            ),
                    )
                    .into_any_element()
            }
            Demo::Selection => {
                let field = self.pickers(window, cx).selection.clone();
                let behaviour = current_behaviour().ok();
                let engine = behaviour
                    .as_ref()
                    .and_then(TextSelection::for_behaviour)
                    .is_some();
                let rules: Vec<String> = match behaviour.map(|b| b.text_selection) {
                    Some(TextSelectionControls::Flutter(rules)) => vec![
                        LONG_PRESS
                            .iter()
                            .find(|row| row.0 == rules.long_press)
                            .map_or("Long press selects", |row| row.1)
                            .to_string(),
                        format!(
                            "Handles {:.0} px, {}",
                            f32::from(rules.handle_size),
                            MAGNIFIERS
                                .iter()
                                .find(|row| row.0 == rules.magnifier)
                                .map_or("a magnifier", |row| row.1)
                        ),
                    ],
                    Some(TextSelectionControls::Native) => {
                        vec!["The OS's own selection: handles, loupe and menu are UIKit's".into()]
                    }
                    None => vec!["No row for this target: the field's own defaults".into()],
                };
                VStack::new(Space::Related)
                    .child(field)
                    .child(
                        Text::body(match engine {
                            true => "parallax-ext's selection engine draws this field's handles and toolbar",
                            false => "This field hands selection to the OS",
                        })
                        .font_weight(FontWeight::SEMIBOLD),
                    )
                    .children(rules.into_iter().map(Text::caption))
                    .into_any_element()
            }
            Demo::AppBars => {
                let store = self.app.read(cx).store.clone();
                let rows = (0..24).map(|n| {
                    let space = &store.spaces[n % store.spaces.len()];
                    div()
                        .px(px(16.))
                        .py(px(12.))
                        .border_b_1()
                        .border_color(palette.hairline)
                        .child(Text::body(space.title).truncate())
                });
                VStack::new(Space::Related)
                    .child({
                        let this = this.clone();
                        SegmentedControl::new("labs-bar-mode")
                            .accessibility_label("App bar behaviour")
                            .segments(BAR_BEHAVIOURS.iter().map(|row| SegmentItem::new(row.1)))
                            .selected(Some(self.bar))
                            .on_change(move |ix, _, cx| {
                                this.update(cx, |labs, cx| {
                                    labs.bar = ix;
                                    cx.notify();
                                })
                                .ok();
                            })
                    })
                    .child(
                        div()
                            .h(px(260.))
                            .rounded(px(14.))
                            .border_1()
                            .border_color(palette.hairline)
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(
                                AppBar::new("labs-bar")
                                    .title("Spaces")
                                    .flexible_title(FlexibleTitle::DEFAULT)
                                    .scroll_behavior(BAR_BEHAVIOURS[self.bar].0)
                                    .scroll(&self.bar_scroll)
                                    .safe_area(false),
                            )
                            .child(
                                div()
                                    .id("labs-bar-list")
                                    .flex_1()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.bar_scroll)
                                    .children(rows),
                            ),
                    )
                    .into_any_element()
            }
            Demo::Virtual => {
                let rows = self.pickers(window, cx).rows.clone();
                let store = self.app.read(cx).store.clone();
                div()
                    .h(px(280.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(palette.hairline)
                    .overflow_hidden()
                    .child(
                        VirtualList::new("labs-virtual", &rows)
                            .size_full()
                            .accessibility_label("Ten thousand people")
                            .scrollbar(Scrollbars::default())
                            .row(move |at, _, _| {
                                let user = store.user(at.row % store.users.len());
                                ListRow::new(("labs-virtual-row", at.row))
                                    .leading(
                                        Avatar::new()
                                            .src(user.avatar.image.clone())
                                            .size(AvatarSize::Custom(px(32.))),
                                    )
                                    .title(format!("{} · {}", at.row + 1, user.name))
                                    .subtitle(format!("@{}", user.handle))
                            }),
                    )
                    .into_any_element()
            }
            Demo::Cards => {
                let (pro, this) = (self.pro, this.clone());
                Card::new("labs-card")
                    .accessibility_label("Paraphrase Pro")
                    // Cover paints past the image's box, so the box clips it.
                    .media(
                        div().h(px(120.)).overflow_hidden().child(
                            img(self.art[1].clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                    )
                    .header(
                        VStack::new(Space::Tight)
                            .child(Text::body("Paraphrase Pro").font_weight(FontWeight::BOLD))
                            .child(Text::caption("Edit posts, longer videos, a quieter Home.")),
                    )
                    .content(move |tier, _, _| {
                        generic::Switch::new("labs-card-ads", pro)
                            .label("Hide ads on Home")
                            .tier(tier)
                            .on_change(move |on: &bool, _, cx| {
                                let on = *on;
                                this.update(cx, |labs, cx| {
                                    labs.pro = on;
                                    cx.notify();
                                })
                                .ok();
                            })
                    })
                    .footer(
                        Button::new("labs-card-go")
                            .label("Subscribe")
                            .variant(ButtonVariant::Primary)
                            .on_click(|_, window, cx| {
                                crate::state::toast("Paraphrase Pro is on the way", window, cx)
                            }),
                    )
                    .into_any_element()
            }
            Demo::Positioner => {
                let pad = self.pad.clone();
                let bounds = pad.get();
                let (fx, fy) = self.dot;
                let dot = bounds.origin + point(bounds.size.width * fx, bounds.size.height * fy);
                let target = Bounds::centered_at(dot, size(px(14.), px(14.)));
                div()
                    .id("labs-positioner")
                    .role(Role::Button)
                    .aria_label("Move the dot")
                    .relative()
                    .h(px(200.))
                    .rounded(px(14.))
                    .bg(palette.raised)
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, _, cx| {
                            let b = this.pad.get();
                            let at = event.position - b.origin;
                            this.dot = (
                                (at.x / b.size.width.max(px(1.))).clamp(0.04, 0.96),
                                (at.y / b.size.height.max(px(1.))).clamp(0.04, 0.96),
                            );
                            cx.notify();
                        }),
                    )
                    // Measures the box in window coordinates; a change draws once more with the new bounds.
                    .child(
                        canvas(
                            move |b, window, _| {
                                if pad.get() != b {
                                    pad.set(b);
                                    window.refresh();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative(fx))
                            .top(relative(fy))
                            .ml(px(-7.))
                            .mt(px(-7.))
                            .size(px(14.))
                            .rounded_full()
                            .bg(palette.accent),
                    )
                    .child(
                        Positioner::side(target)
                            .placement(Placement::Top)
                            .align(Align::Center)
                            .offset(px(8.))
                            .boundary(bounds)
                            .margin(px(6.))
                            .child(
                                div()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(8.))
                                    .bg(palette.text)
                                    .child(Text::caption("Here").text_color(palette.ground)),
                            ),
                    )
                    .into_any_element()
            }
            Demo::Controller => {
                let controller = self.pickers(window, cx).controller.clone();
                let value = controller.update(cx, |c, cx| c.sample(window, cx)) as f32;
                let status = controller.read(cx).status();
                let pair = MORPHS[0];
                let buttons = CONTROLS.iter().enumerate().map(|(i, (label, glyph, run))| {
                    let (controller, run) = (controller.clone(), *run);
                    Button::new(("labs-control", i))
                        .label(*label)
                        .icon(icon(*glyph).size(px(16.)))
                        .variant(ButtonVariant::Secondary)
                        .on_click(move |_, _, cx| {
                            controller.update(cx, |c, cx| {
                                if let Err(error) = run(c) {
                                    log::warn!("paraphrase: labs controller: {error}");
                                }
                                cx.notify();
                            })
                        })
                });
                let scrub = controller.clone();
                VStack::new(Space::Related)
                    .child(
                        div()
                            .relative()
                            .h(px(56.))
                            .mx(px(22.))
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .top(px(27.))
                                    .h(px(2.))
                                    .bg(palette.hairline),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(6.))
                                    .left(relative(value))
                                    .ml(px(-22.))
                                    .size(px(44.))
                                    .rounded_full()
                                    .bg(palette.accent.opacity(0.4 + 0.6 * value))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        Icon::morph(pair.a, pair.b, value)
                                            .size(px(22.))
                                            .color(palette.on_accent),
                                    ),
                            ),
                    )
                    .child(
                        generic::Slider::new("labs-scrub", value * 100.)
                            .label("Value")
                            .range(0., 100.)
                            .on_change(move |v: &f32, _, cx| {
                                let v = f64::from(*v) / 100.;
                                scrub.update(cx, |c, cx| {
                                    c.stop();
                                    c.set_value(v);
                                    cx.notify();
                                })
                            }),
                    )
                    .child(Cluster::new(Space::Related).children(buttons))
                    .child(Text::caption(format!("{value:.2} · {status:?}")))
                    .into_any_element()
            }
            Demo::Loops => {
                HStack::new(Space::Group)
                    .child(
                        VStack::new(Space::Tight)
                            .items_center()
                            .child(
                                div()
                                    .id("labs-spin")
                                    .role(Role::ProgressIndicator)
                                    .aria_label("Loading")
                                    .size(px(64.))
                                    .rounded(px(16.))
                                    .bg(palette.raised)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .data(LOADER.as_bytes())
                                            .size(px(28.))
                                            .text_color(palette.accent)
                                            .animate_spin("labs-spin-turn"),
                                    ),
                            )
                            .child(Text::caption("Spin")),
                    )
                    .children(LOOPS.iter().enumerate().map(
                        |(i, (label, glyph, animation, echo))| {
                            let played = self.loops[i];
                            VStack::new(Space::Tight)
                                .items_center()
                                .child(
                                    div()
                                        .id(("labs-loop", i))
                                        .role(Role::Button)
                                        .aria_label(SharedString::from(format!("{label} once")))
                                        .size(px(64.))
                                        .rounded(px(16.))
                                        .bg(palette.raised)
                                        .hover(|s| s.bg(palette.raised_hover))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            div()
                                                .relative()
                                                .size(px(26.))
                                                .when(*echo, |this| {
                                                    this.child(
                                                        icon(*glyph)
                                                            .size(px(26.))
                                                            .color(palette.text),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .absolute()
                                                        .inset_0()
                                                        .child(icon(*glyph).size(px(26.)).color(
                                                            match echo {
                                                                true => palette.accent,
                                                                false => palette.text,
                                                            },
                                                        ))
                                                        .animate((
                                                            "labs-loop-play",
                                                            played * LOOPS.len() + i,
                                                        ))
                                                        .loop_rows(animation),
                                                ),
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.loops[i] += 1;
                                            cx.notify();
                                        })),
                                )
                                .child(Text::caption(*label))
                        },
                    ))
                    .into_any_element()
            }
            Demo::Hero => {
                let heroes = self.pickers(window, cx).heroes.clone();
                div()
                    .h(px(128.))
                    .rounded(px(14.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(palette.hairline)
                    .child(heroes)
                    .into_any_element()
            }
        }
    }
}

impl Render for Labs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let only = self.only;
        let header = super::header(
            &self.app,
            cx.entity_id(),
            "Paraphrase Labs",
            Some("Experiments built on Parallax".into()),
            None,
            window,
            cx,
        );
        // "All" then one chip per section.
        let chips = std::iter::once((None, "All"))
            .chain(SECTIONS.iter().map(|row| (Some(row.0), row.2)))
            .enumerate()
            .map(|(i, (section, title))| {
                Button::new(("labs-chip", i))
                    .label(title)
                    .flex_none()
                    .variant(if section == only {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Chip
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.only = section;
                        cx.notify();
                    }))
            })
            .collect::<Vec<_>>();
        let mut body = div()
            .w_full()
            .max_w(px(1080.))
            .mx_auto()
            .px(px(16.))
            .pb(px(64.))
            .flex()
            .flex_col();
        for (section, _, title, blurb, column) in SECTIONS
            .iter()
            .filter(|row| only.is_none_or(|s| s == row.0))
        {
            let cards = CARDS
                .iter()
                .filter(|card| card.1 == *section)
                .map(|(demo, _, title, about)| {
                    let live = self.demo(*demo, window, cx);
                    div()
                        .p(px(16.))
                        .rounded(px(16.))
                        .border_1()
                        .border_color(palette.hairline)
                        .bg(palette.ground)
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(Text::body(*title).font_weight(FontWeight::BOLD))
                                .child(Text::caption(*about)),
                        )
                        .child(live)
                })
                .collect::<Vec<_>>();
            body = body
                .child(
                    div()
                        .pt(px(28.))
                        .pb(px(12.))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            Text::body(*title)
                                .text_size(px(20.))
                                .font_weight(FontWeight::EXTRA_BOLD),
                        )
                        .child(Text::muted(*blurb)),
                )
                .child(
                    parallax::widgets::AutoGrid::min_col(
                        SharedString::from(format!("labs-grid-{title}")),
                        px(*column),
                    )
                    .gap(Space::Group)
                    .children(cards),
                );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(header)
            .child(
                div()
                    .id("labs-chips")
                    .flex_none()
                    .w_full()
                    .overflow_x_scroll()
                    .border_b_1()
                    .border_color(palette.hairline)
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .px(px(16.))
                            .py(px(10.))
                            .children(chips),
                    ),
            )
            .child(ScrollView::new("labs").flex_1().child(body))
    }
}
