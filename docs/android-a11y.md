# Android accessibility

TalkBack, Switch Access and uiautomator read a Parallax app through AccessKit's Android adapter, ported into
[`crates/android/src/a11y/`](../crates/android/src/a11y/) from `accesskit_android` 0.7.5 with the 0.25 line's fixes
([ledger](../third_party/accesskit/PORTED.md)). GPUI builds the AccessKit tree
([upstream `window/a11y.rs`](../upstream/gpui-pre/src/window/a11y.rs)); the adapter turns it into virtual
`AccessibilityNodeInfo`s under `ParallaxSurfaceView`. Checks and TalkBack's state today:
[android-a11y-checks.md](android-a11y-checks.md). Rules: [AGENTS.md](../AGENTS.md); plan: [ROADMAP.md](../ROADMAP.md) Phase 6.

## How it fits together

- **Java** ([ParallaxSurfaceView.java](../crates/android/java/io/github/xuckless/parallax/ParallaxSurfaceView.java)),
  read from Flutter's `FlutterView` and `AccessibilityBridge`: `getAccessibilityNodeProvider` returns one provider
  while `AccessibilityManager.isEnabled()` (null otherwise, so nothing asks GPUI for a tree); its three calls are
  `nativeA11yCreateNodeInfo`, `nativeA11yFindFocus`, `nativeA11yPerformAction`. The view listens for accessibility
  going off (`nativeA11yDisabled`) and touch exploration going off (a hover exit), while attached.
- **Hover.** With touch exploration on (TalkBack), a finger arrives as hover events: `dispatchHoverEvent` hands them
  to the adapter's `on_hover_event` (`nativeA11yHover`) before anything else. A hover the adapter does not take, and
  every hover while touch exploration is off (a mouse), goes on to Android's dispatch and
  [GPUI's pointer path](android-mouse.md), as before.
- **Rust state** ([a11y/mod.rs](../crates/android/src/a11y/mod.rs)): one `A11y` value per window. `Unbound` until GPUI
  calls `PlatformWindow::a11y_init` (never, when the app force-disables accessibility); `Inactive` with GPUI's
  callbacks; `Active` once a service asks for a node: AccessKit's adapter (its copy of the tree) and the view to
  raise events on. Accessibility going off drops back to `Inactive` and tells GPUI, which stops building the tree.
- **Frames.** GPUI sends its whole tree each frame while active (`a11y_tree_update`); the adapter diffs it and queues
  Android events (content changed, focus, text, selection, scroll, range, live regions), raised on the view after the
  adapter's borrow ends: raising may call the provider again. A frame that changed nothing raises nothing.
- **Actions.** `performAction` maps to AccessKit actions (click, focus, scroll, increment/decrement, set value, text
  selection), which GPUI runs on its next turn (an unhandled click becomes a synthesized mouse click, upstream).
  Accessibility focus stays in the adapter.
- **Bounds.** Each node info adds the view's `getLocationOnScreen` to GPUI's window-pixel bounds when asked, so
  `a11y_update_window_bounds` has nothing to do.
- **JNI** ([a11y/natives.rs](../crates/android/src/a11y/natives.rs)): a failed JNI call logs
  `parallax: accessibility: …`, clears the Java exception and answers null or false. The ported code returns the
  crate's `Error` where AccessKit unwrapped.

## Native views

[`NativeViews::a11y_view`](../crates/android/src/native_view.rs) is the seam for [native views](native-view-android.md):
a node it maps to an attached View is added to its parent's node info as that real View (`addChild(View)`), so TalkBack
reads the View's own tree (a WebView, a map) in reading order. It maps nothing yet: GPUI's tree has no node for a
native view until the core placeholder node lands (Wave 17 batch 2), which then fills the map here.

## Text scale

`Platform::text_scale_factor` is Android's font scale: `Configuration.fontScale`, sent when the view is made and on
each configuration change (`nativeTextScaleFactor`), as Flutter's `FlutterView.sendUserSettingsToFlutter` sends
`textScaleFactor`. `on_text_scale_factor_change` hears each change. GPUI only reports it; the app scales its text
(`App::text_scale_factor`). Android 14's non-linear scaling is not ported (GPUI has one linear factor).

## Changing it

- A new AccessKit fix: port it as its own commit, add it to the file's header line and its ledger row.
- A role's Android widget class: `NodeWrapper::class_name`'s table ([a11y/node.rs](../crates/android/src/a11y/node.rs)).
- Host tests ([a11y/tests.rs](../crates/android/src/a11y/tests.rs)) drive the adapter with `TreeUpdate`s (events,
  actions, hovers, the window state machine): add a row per case. JNI is checked on the emulator.
- Never route hovers to the adapter while touch exploration is off: the first one would activate GPUI's tree for a
  mouse.
