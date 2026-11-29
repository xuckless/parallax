# iOS accessibility: wiring parallax-ios into gpui_ios (Wave 17 batch 2 plan)

The sketch batch 2 builds from. Nothing here is code yet; [ios-a11y.md](ios-a11y.md) is what exists. The Flutter
cases to port as oracle rows: [ios-a11y-oracle.md](ios-a11y-oracle.md).

## Shape

GPUI's core already builds the AccessKit tree and calls three `PlatformWindow` hooks
([platform.rs](../upstream/gpui-pre/src/platform.rs): `a11y_init(A11yCallbacks)`, `a11y_tree_update(TreeUpdate)`,
`a11y_update_window_bounds()`). `gpui_ios` leaves them as no-ops. `gpui_macos` fills them with a
`SubclassingAdapter` and three small handler structs ([window.rs](../upstream/gpui-pre-macos/src/window.rs),
`A11yActivationHandler`, `A11yActionHandler`); iOS does the same, except that `gpui_ios` may not depend on
`parallax-ios` (patch rule 2), so the hook is a trait `gpui_ios` defines and `parallax-ios` implements.

**Patch to `gpui_ios`** (new file `a11y_host.rs`, small hooks in `window.rs`):

```rust
/// What gpui_ios needs from an accessibility backend; parallax-ios implements it. Main thread only.
pub trait A11yHost: 'static {
    /// One adapter per window, given the window's GPUIMetalView. None: no accessibility (logged).
    fn create(&self, view: NonNull<c_void>, callbacks: gpui::A11yCallbacks) -> Option<Box<dyn WindowA11y>>;
}
pub trait WindowA11y {
    fn tree_update(&self, update: accesskit::TreeUpdate);       // update_if_active, then raise
    fn is_accessibility_element(&self) -> bool;                 // GPUIMetalView isAccessibilityElement
    fn accessibility_elements(&self) -> *mut NSArray<NSObject>; // accessibilityElements (autoreleased)
    fn hit_test(&self, point: CGPoint) -> *mut NSObject;        // accessibilityHitTest:
    fn view_did_appear(&self);                                  // didMoveToWindow with a window
}
```

The host is handed to the iOS platform when it is built (a field, not a global), by the facade's iOS entry point.
`PlatformWindow::a11y_init` calls `create`; `a11y_tree_update` calls `tree_update` **after releasing the window
state's lock**: `QueuedEvents::raise` posts UIKit notifications, and UIKit may call straight back into
`accessibilityElements`. `GPUIMetalView` gains `isAccessibilityElement`, `accessibilityElements`,
`accessibilityHitTest:` and `didMoveToWindow`, forwarding when a `WindowA11y` exists and calling `super` otherwise.
`a11y_update_window_bounds` stays a no-op: frames are converted to screen space when VoiceOver asks
(`UIAccessibilityConvertFrameToScreenCoordinates`).

Why the low-level `Adapter`, not `SubclassingAdapter`: `gpui_ios` already defines `GPUIMetalView` with
`define_class!`, so four forwarding methods are the whole view change; no run-time class swap, no key-value
observing hazard (#839).

**In `parallax-ios`** (new `gpui.rs`, `cfg(target_os = "ios")`):

```rust
pub struct GpuiA11yHost;                    // impl gpui_ios::A11yHost
struct WindowAdapter(Adapter);              // impl gpui_ios::WindowA11y, each method forwards
struct Activation(Box<dyn Fn() -> Option<TreeUpdate> + Send>); // impl ActivationHandler
struct Actions(Box<dyn Fn(ActionRequest) + Send>);             // impl ActionHandler
struct Deactivation(Box<dyn Fn() + Send>);                     // impl DeactivationHandler
```

as `gpui_macos`'s handler structs. An `Error` from `Adapter::new` becomes `None` and a log line. `parallax-ios`
then depends on `gpui_ios` (fork crate) and `parallax-ios` becomes a dependency of the facade on iOS.

## Checks to keep in mind

- Units: AccessKit node bounds are GPUI's device pixels; `to_cg_rect` divides by the view's `contentScaleFactor`,
  which must equal GPUI's window scale factor.
- Activation re-enters GPUI: `request_initial_tree` runs inside UIKit's `accessibilityElements` query; the
  activation callback must not need a borrow GPUI holds at that moment.
- The unhandled `Click` fallback (core synthesizes a mouse click, `window.rs`) gives `accessibilityActivate` a
  sensible default for nodes without their own handler.

## Also batch 2

- Text fields: port Flutter's `TextInputSemanticsObject` (`SemanticsObject.mm`) on `UITextInteraction`'s input.
- Native views: `FlutterPlatformViewSemanticsContainer`'s rule: a placeholder node's element is the native `UIView`
  (a node id → view map on the adapter's context, read by `accessibilityElements` and hit testing).
- Dumps: `idb ui describe-all` on the simulator against the expected-tree tables; XCUITest
  `performAccessibilityAudit`. Dynamic Type into `Platform::text_scale_factor`.
