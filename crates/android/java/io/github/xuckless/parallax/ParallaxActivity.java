// Parallax's own Activity. Lifecycle and edge-to-edge handling read from Flutter's FlutterActivity
// and FlutterView as reference. How it fits together: docs/android.md.
//
// The back section (marked below) is ported from flutter/flutter
// engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivity.java
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7): hasRegisteredBackCallback,
// registerOnBackInvokedCallback, unregisterOnBackInvokedCallback, onBackInvokedCallback,
// getOnBackInvokedCallback, createOnBackInvokedCallback, setFrameworkHandlesBack and the four
// back gesture methods. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE. Parallax changes: the gesture methods call
// ParallaxSurfaceView.nativeBackGesture with the BackEvent's fields (BackGestureChannel's
// backEventToJsonMap moves to Rust) instead of the delegate and its channel; API 33's callback is
// commitBackGesture (Flutter's onBackPressed, whose popRoute Rust reads as a commit with no start),
// so onBackPressed stays Activity's (below API 33 back arrives as a key, docs/android-keys.md);
// release() is onDestroy's unregister. Dropped: restoring frameworkHandlesBack from
// savedInstanceState (a recreated Activity opens a new window), stillAttachedForEvent, androidx
// annotations, io.flutter.Build.API_LEVELS (-> Build.VERSION_CODES). Ledger:
// third_party/flutter/PORTED.md. How it fits together: docs/android-predictive-back.md.
//
// The plugin listener section (marked below) is ported from flutter/flutter
// engine/src/flutter/shell/platform/android/io/flutter/plugin/common/PluginRegistry.java
// (ActivityResultListener) and
// engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/FlutterEngineConnectionRegistry.java
// (FlutterEngineActivityPluginBinding: addActivityResultListener, removeActivityResultListener,
// onActivityResult) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Parallax changes: the binding's
// methods live on the Activity itself (one Activity per window, no engine to attach to);
// OnDestroyListener stands in for ActivityAware.onDetachedFromActivity. Dropped: the other
// listener kinds (permissions, new intent, user leave hint, focus, save state), the binding's
// lifecycle reference, TraceSection. How plugins use it: docs/plugins.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.window.BackEvent;
import android.window.OnBackAnimationCallback;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.util.HashSet;
import java.util.Set;

/**
 * Hosts a Parallax app: loads the app's native library, then shows one {@link ParallaxSurfaceView}
 * drawn edge to edge. The library is named by {@code <meta-data android:name="parallax.lib_name">}
 * under {@code <application>} in the manifest.
 */
public class ParallaxActivity extends Activity implements PlatformPlugin.PlatformPluginDelegate {
  private static final String LIB_NAME_KEY = "parallax.lib_name";

  // Event codes for ParallaxSurfaceView.nativeActivityEvent; must match Callback::from_java in
  // crates/android/src/lifecycle.rs. To add a callback: a constant here, a row there.
  private static final int EVENT_START = 0;
  private static final int EVENT_RESUME = 1;
  private static final int EVENT_PAUSE = 2;
  private static final int EVENT_STOP = 3;
  private static final int EVENT_DESTROY = 4;
  private static final int EVENT_FOCUS = 5;
  private static final int EVENT_TRIM_MEMORY = 6;

  // Back callback steps for ParallaxSurfaceView.nativeBackGesture; must match BackCallback::from_java
  // in crates/android/src/predictive_back.rs. To add one: a constant here, a row there.
  private static final int BACK_STARTED = 0;
  private static final int BACK_PROGRESSED = 1;
  private static final int BACK_INVOKED = 2;
  private static final int BACK_CANCELLED = 3;

  private ParallaxSurfaceView view;
  private AccessibilityInfoModule accessibilityInfo;

  // GPUI's prompts, links and file prompts on Android; Rust reads these fields over JNI
  // (crates/android/src/services.rs). Made in onCreate, after the listener sets they join.
  DialogModule dialogModule;
  UrlLauncher urlLauncher;
  FilePicker filePicker;

  /**
   * This Activity's alert dialogs (React Native's DialogModule): plugins show theirs here too
   * (parallax-native-ui's action sheet), so one dialog is up at a time. Made in onCreate.
   */
  public DialogModule dialogModule() {
    return dialogModule;
  }

  // The launch intent's string extras that become command-line style arguments for the app
  // (`am start --es look liquid27 --es appearance dark`), in this order. Rust reads them through
  // launchArgs() (crates/android/src/lib.rs). The examples' options: look and appearance (all), page
  // (widgets), place, route, open and autoscroll (the demo). To add one: a name here.
  static final String[] LAUNCH_EXTRAS = {
    "look", "appearance", "page", "place", "route", "open", "autoscroll"
  };

  /** The launch extras present on {@code intent} as {@code --name value} pairs, in LAUNCH_EXTRAS order. */
  static String[] launchArgs(Intent intent) {
    java.util.List<String> args = new java.util.ArrayList<>();
    for (String name : LAUNCH_EXTRAS) {
      String value = intent == null ? null : intent.getStringExtra(name);
      if (value != null) {
        args.add("--" + name);
        args.add(value);
      }
    }
    return args.toArray(new String[0]);
  }

  /** What this Activity was launched with (see {@link #launchArgs(Intent)}); read by Rust over JNI. */
  public String[] launchArgs() {
    return launchArgs(getIntent());
  }

  /** This instance's id from nativeActivityCreated: Rust ignores events from a replaced Activity. */
  private int activity;

  @Override
  protected void onCreate(Bundle savedInstanceState) {
    super.onCreate(savedInstanceState);
    // The app's JNI_OnLoad (android_main!) runs here, on the main thread, and binds the natives.
    System.loadLibrary(libName());
    PlatformPlugin platformPlugin = new PlatformPlugin(this, this);
    activity = ParallaxSurfaceView.nativeActivityCreated(platformPlugin);
    accessibilityInfo = new AccessibilityInfoModule(getContentResolver());
    accessibilityInfo.initialize();
    requestWindowFeature(Window.FEATURE_NO_TITLE);
    drawEdgeToEdge(getWindow());
    dialogModule = new DialogModule(this);
    urlLauncher = new UrlLauncher(this);
    filePicker = new FilePicker(this);
    view = new ParallaxSurfaceView(this, activity, platformPlugin);
    ParallaxSurfaceView.nativeViewCreated(activity, view.nativeViews);
    // The app's native views sit under GPUI's view, which takes every touch (docs/native-view-android.md).
    FrameLayout content = new FrameLayout(this);
    content.addView(view.nativeViews.underlay);
    content.addView(view);
    setContentView(content);
  }

  @Override
  protected void onStart() {
    super.onStart();
    ParallaxSurfaceView.nativeActivityEvent(activity, EVENT_START, 0);
  }

  @Override
  protected void onResume() {
    super.onResume();
    ParallaxSurfaceView.nativeActivityEvent(activity, EVENT_RESUME, 0);
    accessibilityInfo.onHostResume();
    view.startFrames();
  }

  @Override
  protected void onPause() {
    view.stopFrames();
    accessibilityInfo.onHostPause();
    ParallaxSurfaceView.nativeActivityEvent(activity, EVENT_PAUSE, 0);
    super.onPause();
  }

  @Override
  protected void onStop() {
    ParallaxSurfaceView.nativeActivityEvent(activity, EVENT_STOP, 0);
    super.onStop();
  }

  // Closes this Activity's GPUI window. Not quit: the process and GPUI may outlive it, and a new
  // Activity opens a new window (docs/android-multi-window.md).
  @Override
  protected void onDestroy() {
    // Flutter's release(): a callback left registered would outlive the Activity.
    unregisterOnBackInvokedCallback();
    // Plugins let go first, while this Activity's window still exists (Flutter detaches its
    // plugins before the Activity goes).
    for (OnDestroyListener listener : new HashSet<>(onDestroyListeners)) {
      listener.onDestroy();
    }
    ParallaxSurfaceView.nativeActivityEvent(activity, EVENT_DESTROY, 0);
    super.onDestroy();
  }

  // ---- Plugin listeners: ported from Flutter's ActivityPluginBinding (see the header). ----

  /**
   * Delegate interface for handling activity results on behalf of the main {@link
   * android.app.Activity}.
   */
  public interface ActivityResultListener {
    /**
     * @param requestCode The integer request code originally supplied to {@code
     *     startActivityForResult()}, allowing you to identify who this result came from.
     * @param resultCode The integer result code returned by the child activity through its {@code
     *     setResult()}.
     * @param data An Intent, which can return result data to the caller (various data can be
     *     attached to Intent "extras").
     * @return true if the result has been handled.
     */
    boolean onActivityResult(int requestCode, int resultCode, Intent data);
  }

  /**
   * Called when this Activity is destroyed, before its GPUI window closes: dismiss what you
   * showed, answer what is pending, remove your listeners.
   */
  public interface OnDestroyListener {
    void onDestroy();
  }

  private final Set<ActivityResultListener> onActivityResultListeners = new HashSet<>();
  private final Set<OnDestroyListener> onDestroyListeners = new HashSet<>();

  /**
   * Adds a listener that is invoked whenever this Activity's {@code onActivityResult(...)} method
   * is invoked. Pick request codes your plugin alone uses.
   */
  public void addActivityResultListener(ActivityResultListener listener) {
    onActivityResultListeners.add(listener);
  }

  /** Removes a listener that was added in {@link #addActivityResultListener}. */
  public void removeActivityResultListener(ActivityResultListener listener) {
    onActivityResultListeners.remove(listener);
  }

  /** Adds a listener that is invoked when this Activity is destroyed. */
  public void addOnDestroyListener(OnDestroyListener listener) {
    onDestroyListeners.add(listener);
  }

  /** Removes a listener that was added in {@link #addOnDestroyListener}. */
  public void removeOnDestroyListener(OnDestroyListener listener) {
    onDestroyListeners.remove(listener);
  }

  /**
   * Invoked by the activity's {@code onActivityResult(...)}: every listener has its {@code
   * onActivityResult(...)} method invoked. A copy is walked, so a listener may remove itself.
   */
  @Override
  protected void onActivityResult(int requestCode, int resultCode, Intent data) {
    boolean didConsumeResult = false;
    for (ActivityResultListener listener : new HashSet<>(onActivityResultListeners)) {
      didConsumeResult = listener.onActivityResult(requestCode, resultCode, data) || didConsumeResult;
    }
    if (!didConsumeResult) {
      super.onActivityResult(requestCode, resultCode, data);
    }
  }

  // ---- End of the ported plugin listener section. ----

  // ---- Back: ported from FlutterActivity (see the header). ----

  // Visible for tests.
  boolean hasRegisteredBackCallback = false;

  /**
   * Registers the callback with OnBackInvokedDispatcher to capture back navigation gestures and
   * pass them to the framework.
   *
   * <p>This replaces the deprecated onBackPressed method override in order to support API 33's
   * predictive back navigation feature.
   *
   * <p>The callback must be unregistered in order to prevent unpredictable behavior once outside
   * the Flutter app.
   */
  public void registerOnBackInvokedCallback() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      getOnBackInvokedDispatcher()
          .registerOnBackInvokedCallback(
              OnBackInvokedDispatcher.PRIORITY_DEFAULT, onBackInvokedCallback);
      hasRegisteredBackCallback = true;
    }
  }

  /**
   * Unregisters the callback from OnBackInvokedDispatcher.
   *
   * <p>This should be called when the activity is no longer in use to prevent unpredictable
   * behavior such as being stuck and unable to press back.
   */
  public void unregisterOnBackInvokedCallback() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(onBackInvokedCallback);
      hasRegisteredBackCallback = false;
    }
  }

  private final OnBackInvokedCallback onBackInvokedCallback =
      Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ? null : createOnBackInvokedCallback();

  // Visible for tests.
  protected OnBackInvokedCallback getOnBackInvokedCallback() {
    return onBackInvokedCallback;
  }

  private OnBackInvokedCallback createOnBackInvokedCallback() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      return new OnBackAnimationCallback() {
        @Override
        public void onBackInvoked() {
          commitBackGesture();
        }

        @Override
        public void onBackCancelled() {
          cancelBackGesture();
        }

        @Override
        public void onBackProgressed(BackEvent backEvent) {
          updateBackGestureProgress(backEvent);
        }

        @Override
        public void onBackStarted(BackEvent backEvent) {
          startBackGesture(backEvent);
        }
      };
    }

    return this::commitBackGesture;
  }

  // Called by PlatformPlugin.setFrameworkHandlesBack (GPUI's PlatformWindow::set_framework_handles_back).
  // Parallax changes: no registering once the Activity is finishing or destroyed (onDestroy has
  // unregistered for good); and an unregister posts a cancel, since Android sends the rest of a
  // gesture in progress to the next callback, so ours would never hear it end (Rust ignores the
  // cancel when no gesture runs).
  @Override
  public void setFrameworkHandlesBack(boolean frameworkHandlesBack) {
    if (frameworkHandlesBack && !hasRegisteredBackCallback && !isFinishing() && !isDestroyed()) {
      registerOnBackInvokedCallback();
    } else if (!frameworkHandlesBack && hasRegisteredBackCallback) {
      unregisterOnBackInvokedCallback();
      // Posted: GPUI is drawing now and cannot take an event.
      mainHandler.post(this::cancelBackGesture);
    }
  }

  private final Handler mainHandler = new Handler(Looper.getMainLooper());

  // PlatformPluginDelegate: finishing is the default (PlatformPlugin.popSystemNavigator).
  @Override
  public boolean popSystemNavigator() {
    return false;
  }

  public void startBackGesture(BackEvent backEvent) {
    sendBackGesture(BACK_STARTED, backEvent);
  }

  public void updateBackGestureProgress(BackEvent backEvent) {
    sendBackGesture(BACK_PROGRESSED, backEvent);
  }

  public void commitBackGesture() {
    ParallaxSurfaceView.nativeBackGesture(activity, BACK_INVOKED, Float.NaN, Float.NaN, 0, 0);
  }

  public void cancelBackGesture() {
    ParallaxSurfaceView.nativeBackGesture(activity, BACK_CANCELLED, Float.NaN, Float.NaN, 0, 0);
  }

  // BackGestureChannel.backEventToJsonMap's fields; Rust reads NaN touches as none, as it does.
  private void sendBackGesture(int step, BackEvent backEvent) {
    ParallaxSurfaceView.nativeBackGesture(
        activity,
        step,
        backEvent.getTouchX(),
        backEvent.getTouchY(),
        backEvent.getProgress(),
        backEvent.getSwipeEdge());
  }

  // ---- End of the ported back section. ----

  @Override
  public void onWindowFocusChanged(boolean hasFocus) {
    super.onWindowFocusChanged(hasFocus);
    ParallaxSurfaceView.nativeActivityEvent(activity, EVENT_FOCUS, hasFocus ? 1 : 0);
  }

  @Override
  public void onTrimMemory(int level) {
    super.onTrimMemory(level);
    ParallaxSurfaceView.nativeActivityEvent(activity, EVENT_TRIM_MEMORY, level);
  }

  // The manifest declares configChanges, so rotation and density changes arrive here instead of
  // recreating the Activity. The surface reports the new size; insets are re-applied.
  @Override
  public void onConfigurationChanged(Configuration newConfig) {
    super.onConfigurationChanged(newConfig);
    view.requestApplyInsets();
  }

  private String libName() {
    try {
      Bundle metaData =
          getPackageManager()
              .getApplicationInfo(getPackageName(), PackageManager.GET_META_DATA)
              .metaData;
      String name = metaData == null ? null : metaData.getString(LIB_NAME_KEY);
      if (name == null) {
        throw new IllegalStateException(
            "AndroidManifest.xml <application> needs <meta-data android:name=\""
                + LIB_NAME_KEY
                + "\" android:value=\"<native library name>\"/>");
      }
      return name;
    } catch (PackageManager.NameNotFoundException e) {
      throw new IllegalStateException("cannot read this app's own manifest", e);
    }
  }

  // targetSdk 35 forces edge to edge on Android 15+; do the same on API 28-34 so every version draws
  // under the system bars and the view reports them as insets.
  private static void drawEdgeToEdge(Window window) {
    if (Build.VERSION.SDK_INT >= 30) {
      window.setDecorFitsSystemWindows(false);
    } else {
      window
          .getDecorView()
          .setSystemUiVisibility(
              View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                  | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                  | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
    }
    window.getAttributes().layoutInDisplayCutoutMode =
        WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
    window.setStatusBarColor(Color.TRANSPARENT);
    window.setNavigationBarColor(Color.TRANSPARENT);
  }
}
