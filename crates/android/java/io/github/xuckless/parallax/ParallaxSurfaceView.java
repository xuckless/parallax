// Parallax's own view. Surface and inset handling read from Flutter's FlutterSurfaceView and
// FlutterView as reference. Ported: touchSlop() and guessBottomKeyboardInset() (with its use in
// onApplyWindowInsets before API 30) from
// engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause,
// see third_party/flutter/LICENSE. How it fits together: docs/android.md.
package io.github.xuckless.parallax;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.util.Log;
import android.util.SparseArray;
import android.view.Choreographer;
import android.view.Display;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.ViewStructure;
import android.view.WindowInsets;
import android.view.accessibility.AccessibilityManager;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.autofill.AutofillValue;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import java.nio.ByteBuffer;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The surface GPUI draws into. Forwards the surface lifecycle, vsync frames and system-bar insets
 * to Rust (parallax-android, crates/android/src/host.rs); everything runs on the main thread.
 *
 * <p>Touch and mouse: onTouchEvent and onGenericMotionEvent → the ported AndroidTouchProcessor →
 * nativeDispatchPointerDataPacket (see docs/android-touch.md, docs/android-mouse.md). Keys:
 * dispatchKeyEvent → the ported KeyboardManager → nativeDispatchKeyData (see docs/android-keys.md).
 * Text input: the ported TextInputPlugin, synced with GPUI over the natives below (see
 * docs/android-text-input.md). Accessibility: getAccessibilityNodeProvider and dispatchHoverEvent →
 * AccessKit's ported adapter in Rust, over the nativeA11y* natives (see docs/android-a11y.md).
 */
final class ParallaxSurfaceView extends SurfaceView
    implements SurfaceHolder.Callback,
        Choreographer.FrameCallback,
        KeyboardManager.ViewDelegate,
        AccessibilityManager.AccessibilityStateChangeListener,
        AccessibilityManager.TouchExplorationStateChangeListener {
  private static final String TAG = "ParallaxSurfaceView";

  // Bound by JNI_OnLoad (RegisterNatives, the `natives` table in host.rs). Sizes and insets in pixels.
  // Every call that sends the density also sends `touchSlop`, the device's touch slop in pixels, as
  // FlutterView.sendViewportMetricsToFlutter sends devicePixelRatio and physicalTouchSlop together.
  // The `activity` argument is the id nativeActivityCreated gave this view's Activity: Rust routes
  // each event to that Activity's own GPUI window, and drops events from a destroyed Activity
  // (late callbacks).
  // `languageTags`: the app's locales, BCP-47 tags joined by commas, preference order
  // (LocaleList.toLanguageTags()); the fonts take them when the first surface starts the app.
  private static native void nativeSurfaceCreated(
      int activity,
      Surface surface,
      float density,
      int touchSlop,
      float refreshRate,
      String languageTags);

  // The app's locales after a configuration change (system or per-app language), as above; the
  // per-language font order follows them. Named after Flutter's LocalizationPlugin.sendLocalesToFlutter.
  private static native void nativeLocalesChanged(int activity, String languageTags);

  // Configuration.fontScale, when the view is made and after every configuration change: GPUI's
  // text scale factor. As FlutterView.sendUserSettingsToFlutter's setTextScaleFactor.
  static native void nativeTextScaleFactor(float fontScale);

  // Light or dark, from the constructor and each configuration change (SystemColors.isDarkMode).
  private static native void nativeColorScheme(int activity, boolean dark);

  // The contrast level changed (SystemColors.watchContrast): not a configuration change, so GPUI's
  // appearance observers are told here and read the new level.
  private static native void nativeContrastChanged(int activity);

  // SystemColors.watchContrast's handle while attached; null before Android 14.
  private Object contrastWatch;

  private static native void nativeSurfaceChanged(
      int activity, int width, int height, float density, int touchSlop);

  private static native void nativeSurfaceDestroyed(int activity);

  // Every vsync: GPUI draws if anything changed.
  private static native void nativeFrame(int activity);

  // GPUI's pending calls to the platform, or null when there are none: a JSON object of Flutter
  // channel name → that channel's calls, each {"method", "args"} in Flutter's encoding, in order.
  // "flutter/textinput" goes to TextInputChannel.handleFrameworkCalls; "flutter/platform" holds
  // HapticFeedback.vibrate calls (args null for HapticFeedback.vibrate()) and SystemNavigator.pop
  // (the app closed this Activity's GPUI window). One pull for both.
  private static native String nativeFrameworkCalls(int activity);

  // Also after a density change: ParallaxActivity.onConfigurationChanged re-applies the insets, and
  // the surface keeps its pixel size, so no surfaceChanged follows.
  private static native void nativeInsets(
      int activity,
      float density,
      int touchSlop,
      int safeLeft,
      int safeTop,
      int safeRight,
      int safeBottom,
      int imeLeft,
      int imeTop,
      int imeRight,
      int imeBottom);

  // Flutter's pointer data packet (AndroidTouchProcessor): `position` bytes of a direct buffer,
  // read before the call returns. Named after FlutterJNI.nativeDispatchPointerDataPacket.
  // `nativeView`: the handle of the native view that has these touches too and competes with GPUI
  // for them, or -1. Returns whether GPUI has won one of them.
  static native boolean nativeDispatchPointerDataPacket(
      int activity, ByteBuffer buffer, int position, int nativeView);

  // ParallaxActivity.onCreate: a new Activity, with its own GPUI window; returns its id for every
  // later event. `platformPlugin`: the Activity's, which Rust keeps for the clipboard.
  // Declared here so one class holds every native JNI_OnLoad binds.
  static native int nativeActivityCreated(PlatformPlugin platformPlugin);

  // ParallaxActivity's lifecycle, focus and memory callbacks: its id, one of its EVENT_* codes and a
  // value (focus flag or trim level).
  static native void nativeActivityEvent(int activity, int event, int value);

  // ParallaxActivity's OnBackInvokedCallback: a step (ParallaxActivity.BACK_*) and the BackEvent's
  // touch, progress and swipe edge (NaN touches and zeros when the step has no event).
  static native void nativeBackGesture(
      int activity, int step, float touchX, float touchY, float progress, int swipeEdge);

  // Flutter's key data packet (KeyData.toBytes, the whole direct buffer), read before the call
  // returns, the event's isCanceled() (key data has no field for it: a cancelled back release
  // must not go back) and its getMetaState() (Gboard's select mode holds Shift only there). Returns whether GPUI handled it: the reply Flutter's framework sends
  // asynchronously.
  static native boolean nativeDispatchKeyData(
      int activity, ByteBuffer packet, boolean canceled, int metaState);

  // Text input (TextInputChannel): the editing state after an IME edit, in UTF-16 offsets, -1 for
  // none (Flutter's TextInputClient.updateEditingState); GPUI applies it synchronously.
  static native void nativeUpdateEditingState(
      int activity,
      String text,
      int selectionStart,
      int selectionEnd,
      int composingStart,
      int composingEnd);

  // The IME's editor action, by Flutter's name ("TextInputAction.done", ...).
  static native void nativePerformAction(int activity, String action);

  // GPUI's bounds of the UTF-16 range [start, end) in view pixels into `ltrb`; false if none.
  static native boolean nativeBoundsForRange(int activity, int start, int end, float[] ltrb);

  // AccessibilityInfoModule: Settings.Global's TRANSITION_ANIMATION_SCALE and ANIMATOR_DURATION_SCALE
  // as stored (null when never written); Rust decides whether motion is reduced.
  static native void nativeAccessibilitySettings(
      String transitionAnimationScale, String animatorDurationScale);

  // ParallaxActivity.onCreate, once this view exists: the NativeViews Rust places the Activity's
  // native views with (docs/native-view-android.md).
  static native void nativeViewCreated(int activity, NativeViews nativeViews);

  // A touch down or wheel turn at (x, y) in view pixels: the handle of the native view GPUI shows
  // topmost there (no GPUI element over it), else -1 (NativeViewTouchDispatcher).
  static native int nativeHitTestNativeView(int activity, float x, float y);

  // A native view took Android focus by itself (a tap on a page's text field): GPUI focuses its
  // handle, by which NativeViews.focus may be called back. Flutter's PlatformViewsChannel2.invokeViewFocused.
  static native void nativeFocusNativeView(int activity, int nativeView);

  // Accessibility (docs/android-a11y.md): the AccessibilityNodeProvider's calls, answered by
  // AccessKit's ported Android adapter (crates/android/src/a11y/). `host` is this view; the first
  // call after the window opened (or after accessibility went off) activates GPUI's tree.
  static native AccessibilityNodeInfo nativeA11yCreateNodeInfo(
      int activity, View host, int virtualViewId);

  static native AccessibilityNodeInfo nativeA11yFindFocus(int activity, View host, int focusType);

  // Whether the adapter took the action (performAction's return value).
  static native boolean nativeA11yPerformAction(
      int activity, View host, int virtualViewId, int action, Bundle arguments);

  // A hover event while touch exploration is on (MotionEvent's action, x and y in view pixels):
  // whether the adapter took it. AccessKit's Adapter.on_hover_event.
  // nativeA11yHover's answers: the adapter took the hover; it is over a stitched native View, which
  // this view leaves it to (its parent then offers it to the View below, in NativeViews' underlay);
  // the adapter did not take it.
  static final int HOVER_TAKEN = 0;
  static final int HOVER_NATIVE_VIEW = 1;
  static final int HOVER_NOT_TAKEN = 2;

  static native int nativeA11yHover(int activity, View host, int action, float x, float y);

  static native void nativeA11yTouchExplorationEnded(int activity, View host);

  // Android's accessibility went off: Rust drops its copy of the tree and GPUI stops building it.
  static native void nativeA11yDisabled(int activity);

  // GPUI's prompt answered (DialogModule): React Native's callback arguments, (action, which).
  // `token` is the one Rust gave showAlertForNative.
  static native void nativeDialogResult(int token, String action, int which);

  // A file prompt answered (FilePicker): its paths, or both null for a cancel, or an error message.
  static native void nativePathsResult(int token, String[] paths, String error);

  // Both tag what they send with `activity`, so they are built once it is set.
  private final AndroidTouchProcessor touchProcessor;

  private final KeyboardManager keyboardManager;

  private final TextInputChannel textInputChannel;

  private final TextInputPlugin textInputPlugin;

  // Plays GPUI's haptics on the Activity's decor view, as Flutter's embedding does.
  private final PlatformPlugin platformPlugin;

  /** The app's native views, under this view (docs/native-view-android.md). */
  final NativeViews nativeViews;

  private final NativeViewTouchDispatcher nativeViewTouches;

  private final AccessibilityManager accessibilityManager;

  // As AccessibilityBridge: one provider for the view's life, returned only while accessibility is
  // on (FlutterView.getAccessibilityNodeProvider).
  private final AccessibilityNodeProvider accessibilityNodeProvider =
      new AccessibilityNodeProvider() {
        @Override
        public AccessibilityNodeInfo createAccessibilityNodeInfo(int virtualViewId) {
          return nativeA11yCreateNodeInfo(activity, ParallaxSurfaceView.this, virtualViewId);
        }

        @Override
        public AccessibilityNodeInfo findFocus(int focusType) {
          return nativeA11yFindFocus(activity, ParallaxSurfaceView.this, focusType);
        }

        @Override
        public boolean performAction(int virtualViewId, int action, Bundle arguments) {
          return nativeA11yPerformAction(
              activity, ParallaxSurfaceView.this, virtualViewId, action, arguments);
        }
      };

  /** Whether a Choreographer callback is posted: between onResume and onPause. */
  private boolean framesRunning;

  /** The id nativeActivityCreated gave the Activity showing this view; tags every event it sends. */
  private final int activity;

  // `platformPlugin`: the Activity's, as Flutter's Activity delegate builds the PlatformPlugin (on
  // the Activity, whose decor view plays the haptics); a test without an Activity passes a mock.
  ParallaxSurfaceView(Context context, int activity, PlatformPlugin platformPlugin) {
    super(context);
    this.activity = activity;
    this.platformPlugin = platformPlugin;
    // As FlutterView: no platform views, so motion events are not tracked.
    touchProcessor = new AndroidTouchProcessor(activity, /* trackMotionEvents= */ false);
    // A key GPUI handles may edit the field: the IME's mirror takes GPUI's state before the IME's
    // next call (Gboard sends DEL as a key event, then may commit text before the next vsync). Both
    // hardware keys and the IME's sendKeyEvent come through here.
    keyboardManager =
        new KeyboardManager(this) {
          @Override
          public boolean handleEvent(KeyEvent keyEvent) {
            boolean handled = super.handleEvent(keyEvent);
            runFrameworkCalls();
            return handled;
          }
        };
    textInputChannel = new TextInputChannel(activity);
    textInputPlugin = new TextInputPlugin(this, textInputChannel);
    accessibilityManager = context.getSystemService(AccessibilityManager.class);
    nativeTextScaleFactor(getResources().getConfiguration().fontScale);
    nativeColorScheme(activity, SystemColors.isDarkMode(context));
    getHolder().addCallback(this);
    nativeViews = new NativeViews(activity, this, textInputPlugin);
    nativeViewTouches =
        new NativeViewTouchDispatcher(
            (x, y) -> nativeHitTestNativeView(activity, x, y),
            nativeViews,
            (event, nativeView) ->
                touchProcessor.onTouchEvent(
                    event, AndroidTouchProcessor.IDENTITY_TRANSFORM, nativeView));
    // No default focus highlight (API 26+): out of touch mode Android draws a translucent grey over
    // the focused view, which here is GPUI's whole frame (white read 224 of 255). GPUI draws its own
    // focus.
    setDefaultFocusHighlightEnabled(false);
    // As FlutterView: focusable, so key events (and later the IME) reach this view.
    setFocusable(true);
    setFocusableInTouchMode(true);
    // As FlutterView: the autofill service asks this view for its fields (TextInputPlugin's virtual
    // structure).
    setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_YES);
  }

  void startFrames() {
    if (!framesRunning) {
      framesRunning = true;
      Choreographer.getInstance().postFrameCallback(this);
    }
  }

  void stopFrames() {
    framesRunning = false;
    Choreographer.getInstance().removeFrameCallback(this);
  }

  @Override
  public void doFrame(long frameTimeNanos) {
    nativeFrame(activity);
    runFrameworkCalls();
    if (framesRunning) {
      Choreographer.getInstance().postFrameCallback(this);
    }
  }

  @Override
  public void surfaceCreated(SurfaceHolder holder) {
    nativeViews.surfaceCreated();
    Display display = getDisplay();
    float refreshRate = display == null ? 0f : display.getRefreshRate();
    // Per-app locales (API 33+) are in the Activity's configuration, not the system property.
    nativeSurfaceCreated(
        activity,
        holder.getSurface(),
        density(),
        touchSlop(),
        refreshRate,
        getResources().getConfiguration().getLocales().toLanguageTags());
  }

  // As FlutterView.onConfigurationChanged: send the locales on every configuration change (the
  // manifest's configChanges includes locale|layoutDirection, so the Activity is not recreated);
  // Rust ignores an unchanged list.
  @Override
  protected void onConfigurationChanged(Configuration newConfig) {
    super.onConfigurationChanged(newConfig);
    nativeLocalesChanged(activity, newConfig.getLocales().toLanguageTags());
    nativeTextScaleFactor(newConfig.fontScale);
    nativeColorScheme(activity, SystemColors.isDarkMode(getContext()));
    nativeViews.configurationChanged(newConfig);
  }

  @Override
  public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
    nativeSurfaceChanged(activity, width, height, density(), touchSlop());
  }

  @Override
  public void surfaceDestroyed(SurfaceHolder holder) {
    // Rust releases its ANativeWindow before this returns, as Android requires.
    nativeSurfaceDestroyed(activity);
  }

  @Override
  public boolean onTouchEvent(MotionEvent event) {
    // As FlutterView.onTouchEvent: deliver moves as they arrive, not batched to vsync.
    requestUnbufferedDispatch(event);
    // GPUI gets every touch here but those that are a native view's: it competes for some of them in
    // the dispatcher.
    if (nativeViewTouches.handleTouchEvent(event)) {
      return true;
    }
    return touchProcessor.onTouchEvent(event);
  }

  // As FlutterView.onGenericMotionEvent: mouse hover moves and wheel turns (the processor takes
  // pointer-class hover moves and scrolls, and leaves the rest to Android). Hover events reach here
  // because this view's onHoverEvent does not take them (it is not clickable), as in FlutterView
  // without accessibility, and dispatchHoverEvent passes on those the accessibility adapter did not
  // take.
  @Override
  public boolean onGenericMotionEvent(MotionEvent event) {
    if (nativeViewTouches.handleGenericMotionEvent(event)) {
      return true;
    }
    boolean handled = touchProcessor.onGenericMotionEvent(event, getContext());
    return handled || super.onGenericMotionEvent(event);
  }

  // The app's only view takes focus as soon as it is in the window: without it, key events stop at
  // the DecorView. (FlutterView relies on Android's initial focus, which this view did not get on
  // the API 35 emulator.)
  @Override
  protected void onAttachedToWindow() {
    super.onAttachedToWindow();
    requestFocus();
    accessibilityManager.addAccessibilityStateChangeListener(this);
    accessibilityManager.addTouchExplorationStateChangeListener(this);
    contrastWatch = SystemColors.watchContrast(getContext(), () -> nativeContrastChanged(activity));
  }

  // As AccessibilityBridge.release.
  @Override
  protected void onDetachedFromWindow() {
    accessibilityManager.removeAccessibilityStateChangeListener(this);
    accessibilityManager.removeTouchExplorationStateChangeListener(this);
    SystemColors.unwatchContrast(getContext(), contrastWatch);
    contrastWatch = null;
    super.onDetachedFromWindow();
  }

  // As AccessibilityBridge's accessibilityStateChangeListener: accessibility going off drops Rust's
  // tree (onAndroidAccessibilityDisabled); going on needs nothing, the provider's first call
  // activates it.
  @Override
  public void onAccessibilityStateChanged(boolean enabled) {
    if (!enabled) {
      nativeA11yDisabled(activity);
    }
  }

  // As AccessibilityBridge's touchExplorationStateChangeListener: touch exploration going off ends
  // the hover (onTouchExplorationExit), so the last hovered node gets its hover exit. Only on an
  // adapter a service already reads: this never activates one.
  @Override
  public void onTouchExplorationStateChanged(boolean enabled) {
    if (!enabled) {
      nativeA11yTouchExplorationEnded(activity, this);
    }
  }

  // As FlutterView.getAccessibilityNodeProvider: the provider only while accessibility is on, so
  // nothing asks Rust for a tree (and GPUI builds none) otherwise.
  @Override
  public AccessibilityNodeProvider getAccessibilityNodeProvider() {
    return accessibilityManager.isEnabled() ? accessibilityNodeProvider : null;
  }

  // As FlutterView.onHoverEvent → AccessibilityBridge.onAccessibilityHoverEvent: with touch
  // exploration on (TalkBack), hovers are a finger exploring and go to the adapter first. One over a
  // stitched native View is declined outright, never offered to GPUI's pointer path, so the parent
  // offers it to that View (Flutter's PlatformOverlayView, ignorePlatformViews). One the adapter
  // does not take, and every hover without touch exploration (a mouse), goes on to Android's
  // dispatch, which hands it to onGenericMotionEvent and GPUI's pointer path.
  @Override
  public boolean dispatchHoverEvent(MotionEvent event) {
    if (!accessibilityManager.isTouchExplorationEnabled()) {
      return super.dispatchHoverEvent(event);
    }
    switch (nativeA11yHover(activity, this, event.getAction(), event.getX(), event.getY())) {
      case HOVER_TAKEN:
        return true;
      case HOVER_NATIVE_VIEW:
        return false;
      default:
        return super.dispatchHoverEvent(event);
    }
  }

  // As FlutterView.dispatchKeyEvent: KeyboardManager answers every event it has not redispatched
  // itself; a redispatched one goes on to Android (back → the Activity, volume → the system).
  @Override
  public boolean dispatchKeyEvent(KeyEvent event) {
    KeyEvent.DispatcherState state = getKeyDispatcherState();
    if (state != null) {
      if (event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0) {
        // Tell Android to start tracking this event.
        state.startTracking(event, this);
      } else if (event.getAction() == KeyEvent.ACTION_UP) {
        // Stop tracking the event.
        state.handleUpEvent(event);
      }
    }
    return keyboardManager.handleEvent(event) || super.dispatchKeyEvent(event);
  }

  // As FlutterView: keys GPUI did not handle go to the IME (TextInputPlugin) before Android.
  @Override
  public boolean onTextInputKeyEvent(KeyEvent keyEvent) {
    return textInputPlugin.handleKeyEvent(keyEvent);
  }

  // As FlutterView.onCreateInputConnection.
  @Override
  public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
    return textInputPlugin.createInputConnection(this, keyboardManager, outAttrs);
  }

  // As FlutterView: the focused field, if it has an autofill hint, as a virtual child.
  @Override
  public void onProvideAutofillVirtualStructure(ViewStructure structure, int flags) {
    super.onProvideAutofillVirtualStructure(structure, flags);
    textInputPlugin.onProvideAutofillVirtualStructure(structure, flags);
  }

  // As FlutterView: values the user picked from the autofill service. The focused field's value
  // goes to GPUI as an IME edit would (TextInputPlugin.autofill → nativeUpdateEditingState).
  @Override
  public void autofill(SparseArray<AutofillValue> values) {
    textInputPlugin.autofill(values);
  }

  // GPUI's pending framework calls, run outside GPUI's draw and key dispatch, so the IME's
  // synchronous callbacks (restartInput → onCreateInputConnection) reach Rust with GPUI free. Every
  // vsync: a long press GPUI recognizes on a timer plays its haptic within a frame.
  private void runFrameworkCalls() {
    String calls = nativeFrameworkCalls(activity);
    if (calls == null) {
      return;
    }
    try {
      JSONObject channels = new JSONObject(calls);
      JSONArray textInput = channels.optJSONArray("flutter/textinput");
      if (textInput != null) {
        textInputChannel.handleFrameworkCalls(textInput);
      }
      JSONArray platform = channels.optJSONArray("flutter/platform");
      if (platform != null) {
        runPlatformCalls(platform);
      }
    } catch (JSONException exception) {
      Log.e(TAG, "unreadable framework calls: " + exception.getMessage());
    }
  }

  // The `flutter/platform` calls GPUI makes, played as PlatformChannel's handler plays
  // `HapticFeedback.vibrate` (an unknown call or haptic type is logged, as its result.error). The
  // app closing this Activity's window calls PlatformPlugin.popSystemNavigator from Rust directly.
  private void runPlatformCalls(JSONArray calls) throws JSONException {
    for (int i = 0; i < calls.length(); i++) {
      JSONObject call = calls.getJSONObject(i);
      String method = call.getString("method");
      switch (method) {
        case "HapticFeedback.vibrate":
          String feedbackType = call.isNull("args") ? null : call.getString("args");
          try {
            platformPlugin.vibrateHapticFeedback(
                PlatformChannel.HapticFeedbackType.fromValue(feedbackType));
          } catch (NoSuchFieldException exception) {
            Log.e(TAG, exception.getMessage());
          }
          break;
        default:
          Log.e(TAG, "unknown flutter/platform call " + method);
          break;
      }
    }
  }

  @Override
  public int getActivityId() {
    return activity;
  }

  @Override
  public void redispatch(KeyEvent keyEvent) {
    getRootView().dispatchKeyEvent(keyEvent);
  }

  @Override
  public WindowInsets onApplyWindowInsets(WindowInsets insets) {
    if (Build.VERSION.SDK_INT >= 30) {
      Insets safe =
          insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
      Insets ime = insets.getInsets(WindowInsets.Type.ime());
      nativeInsets(
          activity,
          density(),
          touchSlop(),
          safe.left, safe.top, safe.right, safe.bottom, ime.left, ime.top, ime.right, ime.bottom);
    } else {
      // API 28-29: system window insets cover the bars and the keyboard, which is not split out
      // before API 30 (it arrives only with the manifest's adjustResize). As FlutterView, a bottom
      // inset guessBottomKeyboardInset calls a keyboard is the ime inset, not the bars' padding;
      // the cutout is reported separately.
      DisplayCutout cutout = insets.getDisplayCutout();
      int keyboard = guessBottomKeyboardInset(insets);
      nativeInsets(
          activity,
          density(),
          touchSlop(),
          Math.max(insets.getSystemWindowInsetLeft(), cutout == null ? 0 : cutout.getSafeInsetLeft()),
          Math.max(insets.getSystemWindowInsetTop(), cutout == null ? 0 : cutout.getSafeInsetTop()),
          Math.max(
              insets.getSystemWindowInsetRight(), cutout == null ? 0 : cutout.getSafeInsetRight()),
          Math.max(
              keyboard == 0 ? insets.getSystemWindowInsetBottom() : 0,
              cutout == null ? 0 : cutout.getSafeInsetBottom()),
          0,
          0,
          0,
          keyboard);
    }
    return super.onApplyWindowInsets(insets);
  }

  // Uses inset heights and screen heights as a heuristic to determine if the insets should
  // be padded. When the on-screen keyboard is detected, we want to include the full inset
  // but when the inset is just the hidden nav bar, we want to provide a zero inset so the space
  // can be used.
  //
  // This method is replaced by Android API 30 (R/11) getInsets() method which can take the
  // android.view.WindowInsets.Type.ime() flag to find the keyboard inset.
  private int guessBottomKeyboardInset(WindowInsets insets) {
    int screenHeight = getRootView().getHeight();
    // Parallax change: the first insets arrive before the first layout, when the root view is 0
    // high, and Flutter's guess calls the navigation bar a keyboard; the display's height stands in.
    if (screenHeight == 0) {
      screenHeight = getResources().getDisplayMetrics().heightPixels;
    }
    // Magic number due to this being a heuristic. This should be replaced, but we have not
    // found a clean way to do it yet (Sept. 2018)
    final double keyboardHeightRatioHeuristic = 0.18;
    if (insets.getSystemWindowInsetBottom() < screenHeight * keyboardHeightRatioHeuristic) {
      // Is not a keyboard, so return zero as inset.
      return 0;
    } else {
      // Is a keyboard, so return the full inset.
      return insets.getSystemWindowInsetBottom();
    }
  }

  private float density() {
    return getResources().getDisplayMetrics().density;
  }

  // As FlutterView.sendViewportMetricsToFlutter's physicalTouchSlop. ViewConfiguration.get caches one
  // configuration per density, so this follows a density change.
  private int touchSlop() {
    return ViewConfiguration.get(getContext()).getScaledTouchSlop();
  }
}
