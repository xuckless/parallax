# Android predictive back

How Android 13+'s back reaches the app: the back button and the predictive back swipe (API 34+: the page follows the
finger, the page below peeks) become GPUI [`BackGestureEvent`](../upstream/gpui-pre/src/gestures.rs)s for the
navigator ([motion-navigator.md](motion-navigator.md#back)). Below API 33 back is a key ([android-keys.md](android-keys.md#back)).
Ported from Flutter 3.50.1's FlutterActivity; ledger rows in [PORTED.md](../third_party/flutter/PORTED.md).

## The path

1. **The app says whether it handles back.** The navigator calls `Window::set_framework_handles_back(handles_back)`
   on every render ([patch 0100](../patches/0100-framework-handles-back.patch); `handles_back`: it can pop, or the top
   route vetoes pops). The window passes changes to `PlatformWindow::set_framework_handles_back`, which
   [window.rs](../crates/android/src/window.rs) sends over JNI to the ported
   [`PlatformPlugin.setFrameworkHandlesBack`](../crates/android/java/io/github/xuckless/parallax/PlatformPlugin.java)
   → its delegate, [`ParallaxActivity`](../crates/android/java/io/github/xuckless/parallax/ParallaxActivity.java).
2. **Java, ported.** `setFrameworkHandlesBack` registers the Activity's `OnBackInvokedCallback` while the app handles
   back and unregisters it otherwise (and in `onDestroy`). Unregistered, the system handles back itself: on the first
   route it plays the back-to-home animation. On API 34+ the callback is an `OnBackAnimationCallback`, whose four steps
   send the `BackEvent`'s touch, progress and edge to `nativeBackGesture`; on API 33 it is a plain callback, whose one
   step is a commit with no start. The manifest opts in: `android:enableOnBackInvokedCallback="true"` in
   cargo-parallax's [template](../crates/cli/templates/android/AndroidManifest.xml). Opted in, Android 13+ sends the
   back key to the callback too, never to the view (an injected `KEYCODE_BACK` on API 34+ arrives as `onBackStarted`
   at touch (0, 0), then `onBackInvoked`).
3. **Rust.** [predictive_back.rs](../crates/android/src/predictive_back.rs): one `PredictiveBack` state enum and one
   `next(state, step) → (state, outcome)` table. A start is offered to GPUI as `Started`: an edge swipe at the
   finger (`source: EdgeSwipe`), a button (Flutter's `isButtonEvent`: no touch, or touch (0, 0) with no progress)
   at the window's left edge, mid-height (`source: Key`), as the back key is. Claimed, progress goes as
   `Progressed`, the commit as `Committed`, a cancel as `Cancelled`, all at the start position. Unclaimed, or a
   commit with no start nobody claims, pops the system navigator (`PlatformPlugin.popSystemNavigator`: the Activity
   finishes), Flutter's `SystemNavigator.pop` after an unhandled `popRoute`.
4. **The navigator** follows `1 - progress` on the top route, pops on commit and returns on cancel; a button
   commit is `maybe_pop` ([back.rs](../crates/motion/src/navigator/back.rs)). A system swipe that starts while
   Cupertino's own edge drag follows the same touches takes over that drag (Android takes the touches from the app).

GPUI hit-tests back gestures: the page stack must cover the window's left edge at mid-height (back buttons) and the
edges where swipes start. [examples/motion](examples-motion.md)'s Pages screen reaches the window's sides for this.

## Checking it

On an API 35 emulator (gesture navigation is the default; predictive back animations are on by default from Android
15, on Android 14 turn on Developer options → Predictive back animations), run `examples/motion`, open Pages and push:

- `adb shell input keyevent 4`: the page pops (logcat `motion: navigator DidPop`).
- `adb shell input swipe 2 1200 700 1200 600`: a back swipe from the left edge; the page follows the finger, then pops.
- `adb shell input motionevent DOWN 2 1200`, `MOVE`s out to x 380 and back to 3, `UP`: the swipe is cancelled and the
  page returns.
- On the first page: the system's back-to-home animation; the Activity leaves.

Per-step logs are `log::debug!` (`parallax: back …`) in `ActivityWindow::back_gesture`. Tests: `cargo test -p
parallax-android predictive_back` (a row per state and step), `scripts/java-test.sh` (`ParallaxActivityTest`,
`PlatformPluginTest`: Flutter's rows, [android-tests.md](android-tests.md)).

## Not yet

- Nested navigators each set the window's flag; the last rendered wins (Flutter combines them with `NavigationNotification`).
- The `BackEvent`'s swipe edge is not passed on: the navigator reads the edge from the start position.
