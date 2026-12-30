//! What `cargo parallax upgrade` prints: one row for each thing a line's migration guide (docs/migrations/0.N.md)
//! asks an app to change. A new line adds its rows here with its guide.

/// (the line that brought it, `major.minor`; the row). Oldest line first.
pub const MIGRATIONS: &[((u64, u64), &str)] = &[
    (
        (0, 4),
        "depend on `parallax` alone: remove other parallax-* widget, motion, platform and GPUI dependencies",
    ),
    (
        (0, 4),
        "`parallax::parallax_widgets` is `parallax::widgets` (likewise motion, platform, ext, android, web)",
    ),
    (
        (0, 4),
        "errors, themes and widget events are #[non_exhaustive]: build them from a preset, then set fields; a match takes a `_` arm",
    ),
    (
        (0, 4),
        "`.label(..)` of popovers, cards, lists, scroll views and menus is `.accessibility_label(..)`",
    ),
    (
        (0, 6),
        "widget font sizes moved to the type ramp: `ControlMetrics::font_size` and the nav and badge sizes are `theme.text` roles",
    ),
    (
        (0, 6),
        "`window.paint_drop_shadows` and `paint_inset_shadows` take a `CornerShape`; literals of PaintQuad, PaintBackdrop and WindowOptions have new fields",
    ),
    (
        (0, 7),
        "widgets fill their column's width: the elastic ones were 300 px (`.width(300.)` keeps it)",
    ),
    (
        (0, 7),
        "`App::open_window` returns a task: `.detach_and_log_err(cx)` or await it",
    ),
    (
        (0, 7),
        "AccessKit is 0.25: `Tree` is `TreeInfo`, the consumer's `Node` is `NodeRef`",
    ),
    (
        (0, 8),
        "literals of `Style` and of scene primitives have new transform fields; `Window::paint_transform()` is deprecated",
    ),
    (
        (0, 9),
        "a native view gives its pointer input to the page by default: set `NativeViewPointerInput::ViewOnly` for the old way; `forward_touches` is gone",
    ),
    (
        (0, 9),
        "`parallax-native-ui` is `parallax-system`, `parallax-presets` is `parallax-looks`: rename the dependency and its paths",
    ),
    (
        (0, 10),
        "wgpu is 31: code that names wgpu types follows it (a `TextureDescriptor` has `texture_binding_view_dimension`)",
    ),
    (
        (0, 10),
        "GPUI: `TouchEvent::time_stamp` is `timestamp`, `FontFeatures` has `new`, `timer` returns a `Timer`, `scoped` is gone",
    ),
    (
        (0, 10),
        "`android.target_sdk` defaults to 36; `CliError::WasmBindgen` is `ToolsMissing`",
    ),
    (
        (0, 11),
        "`parallax-inlay`: a `NativeObject::on_event` listener takes its object first, `|object, event, cx|`: capture nothing, use the argument",
    ),
    (
        (0, 11),
        "`ContentMask { bounds }` is `ContentMask::rect(bounds)`",
    ),
    (
        (0, 11),
        "a rounded element with `overflow_hidden` clips its children to its corners: drop it, or move the child out, to reach past them",
    ),
    (
        (0, 11),
        "`slider::elastic::Clock::now`, `ElasticFieldState::show` and `ElasticListState::show` take `cx`",
    ),
    (
        (0, 11),
        "`i18n::Text` has `LoadingFailed` and `Retry`, `InspectorMode` has `Open`: a full `match` needs their arms",
    ),
    (
        (0, 11),
        "neutral controls are smaller under a mouse (32 px): `Sizing::design` keeps the old sizes",
    ),
    (
        (0, 11),
        "a touch scroll no longer jumps by the touch slop: the content trails the finger by it",
    ),
    (
        (0, 11),
        "GPUI: the clipboard is `read_clipboard(ClipboardKind::Standard)` / `write_clipboard(..)`; `pixel_delta` also takes the viewport size; `ScrollDelta` has `Pages`",
    ),
    (
        (0, 11),
        "GPUI: screenshots are `BgraImage`; `ImageFormat` is a struct (`PNG`, `SVG`); `OwnedMenu` is `Menu`",
    ),
    (
        (0, 11),
        "GPUI tests: `add_window_view` returns an owned context, windows redraw only when told, `HeadlessAppContext` is `TestAppContext::builder()`",
    ),
    (
        (0, 11),
        "`parallax-tray-icon`: `Tray::set_menu` returns a `Result`: handle it, or `.ok()`",
    ),
    (
        (0, 11),
        "Web pens are touches with `PointerDevice::Pen`, not a mouse: a stroke drawn from mouse events listens with `on_touch`; an exhaustive `match` on `PlatformInput` gains `PenHover`",
    ),
    (
        (0, 12),
        "GPUI: a `PathPromptOptions` literal takes `starting_directory: None`",
    ),
    (
        (0, 12),
        "GPUI tests: `Window::draw` returns nothing: `window.draw(cx).clear(cx)` is `window.draw(cx)`",
    ),
    (
        (0, 12),
        "a tap or a pan no longer leaves `on_hover` at `true`",
    ),
];
