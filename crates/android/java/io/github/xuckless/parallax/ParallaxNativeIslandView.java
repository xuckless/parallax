// Parallax's own glue (not ported). Read from Flutter's FlutterFragment and
// FlutterActivityAndFragmentDelegate (@ 3.50.1) as reference: a FlutterView in an Activity it does
// not own follows that Activity's lifecycle and never ends it. How it fits together:
// docs/native-islands-android.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.content.Context;
import android.content.ContextWrapper;
import android.graphics.Rect;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewParent;
import android.view.ViewTreeObserver;
import android.view.WindowInsets;
import android.view.WindowInsetsAnimation;
import android.widget.FrameLayout;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.util.List;

/**
 * The island {@code name} of the Parallax app, in a page of any Activity. Give it a size as any view
 * without one of its own. Parallax decides when an island's window opens, rests and closes
 * (crates/parallax/src/native_island.rs); this says where the view is and shows what it is told to.
 *
 * <p>{@link #closeIsland} when the page is done with it: a view taken out of the page may come back.
 * The Activity's end closes it too.
 */
public final class ParallaxNativeIslandView extends FrameLayout {
  private static final String TAG = "ParallaxNativeIsland";

  /**
   * Who gets the pointer (fingers, mouse, trackpad) over the island. The same three policies as
   * everywhere in Parallax; docs/native-islands.md says what Android does not settle yet.
   */
  public enum PointerInput {
    /** The page alone: the island only shows. */
    PAGE_ONLY,
    /** Both: taps and presses are the island's, and a drag the page can scroll with is the page's. */
    SHARED_WITH_PAGE,
    /** The island alone: a touch that starts on it never scrolls the page (a map, a list inside). */
    ISLAND_ONLY
  }

  /** What the island's place in the page shows. */
  public enum DisplayState {
    /** The placeholder: the island has no window, or none that has drawn. */
    PLACEHOLDER,
    ISLAND,
    /** The placeholder, for a reason that is in the log. Scrolling away and back tries again. */
    PLACEHOLDER_AFTER_FAILURE
  }

  /** What the page hears of its island. */
  public interface IslandListener {
    /** {@code payloadJson} is text the two apps agree on. */
    default void onMessageFromIsland(String name, String payloadJson) {}

    default void onDisplayStateChange(DisplayState state) {}
  }

  // Bound by nativeIslands (crates/parallax/src/native_island/android.rs). Where the view is, in dp.
  private static native int nativeOpen(ParallaxNativeIslandView view, String name, String args);

  private static native void nativeMoved(
      int island,
      float left, float top, float width, float height,
      float seenLeft, float seenTop, float seenWidth, float seenHeight);

  private static native void nativeSend(int island, String name, String json);

  private static native void nativeClose(int island);

  // The window's view is made, as `mount` asked: `activity` is its nativeActivityCreated id.
  private static native void nativeMounted(int island, int activity, int mount);

  // Defined by the app's `parallax::native_islands!`, and found by this name: binds the ones above.
  private static native void nativeIslands();

  // What told() is told; the `code`s of crates/parallax/src/native_island/android.rs. To add one: a
  // constant here, a row there.
  private static final int TOLD_WAITING = 0;
  private static final int TOLD_MOUNT = 1;
  private static final int TOLD_LIVE = 2;
  private static final int TOLD_FAILED = 3;
  private static final int TOLD_MESSAGE = 4;
  private static final int TOLD_DRAW = 5;
  private static final int TOLD_REST = 6;

  private final Handler handler = new Handler(Looper.getMainLooper());
  private final Activity activity;
  private final ParallaxActivityHostFragment host;
  private final ViewTreeObserver.OnPreDrawListener watch =
      () -> {
        report();
        return true;
      };

  /** Its window, while it has one. */
  private final class Window {
    final int id;
    final ParallaxTextureView view;

    /** How far Rust was told the Activity has come. */
    ParallaxActivityHostFragment.Stage stage = ParallaxActivityHostFragment.Stage.CREATED;

    /** Whether the island is where it is worth a frame. */
    boolean draws = true;

    OnBackInvokedCallback back;

    Window() {
      PlatformPlugin platformPlugin = new PlatformPlugin(activity, windowCalls);
      id = ParallaxSurfaceView.nativeActivityCreated(platformPlugin);
      view = new ParallaxTextureView(activity, id, platformPlugin);
      ParallaxSurfaceView.nativeViewCreated(id, view.delegate.nativeViews);
    }

    /** To the Activity's stage, one callback at a time, as Android would. */
    void follow(ParallaxActivityHostFragment.Stage to) {
      while (stage != to) {
        boolean up = stage.compareTo(to) < 0;
        switch (stage) {
          case CREATED:
            event(ParallaxActivity.EVENT_START, 0);
            stage = ParallaxActivityHostFragment.Stage.STARTED;
            break;
          case STARTED:
            event(up ? ParallaxActivity.EVENT_RESUME : ParallaxActivity.EVENT_STOP, 0);
            stage =
                up
                    ? ParallaxActivityHostFragment.Stage.RESUMED
                    : ParallaxActivityHostFragment.Stage.CREATED;
            break;
          case RESUMED:
            event(ParallaxActivity.EVENT_PAUSE, 0);
            stage = ParallaxActivityHostFragment.Stage.STARTED;
            break;
        }
      }
      frames();
    }

    void frames() {
      if (draws && stage == ParallaxActivityHostFragment.Stage.RESUMED) {
        view.delegate.startFrames();
      } else {
        view.delegate.stopFrames();
      }
    }

    void event(int event, int value) {
      ParallaxSurfaceView.nativeActivityEvent(id, event, value);
    }
  }

  private Window window;

  /** 0: none, or closed. */
  private int island;

  private ParallaxActivityHostFragment.Stage stage = ParallaxActivityHostFragment.Stage.CREATED;
  private IslandListener listener = new IslandListener() {};
  private PointerInput pointerInput = PointerInput.SHARED_WITH_PAGE;
  private View placeholder;
  private DisplayState displayState = DisplayState.PLACEHOLDER;

  /** The page's insets as they last came, and what of them the island was told. */
  private WindowInsets insets;

  private WindowInsets overlap;

  public ParallaxNativeIslandView(Context context, String name, String argumentsJson) {
    super(context);
    activity = activity(context);
    // Once per process; loading again does nothing.
    System.loadLibrary(ParallaxActivity.libName(context));
    nativeIslands();
    host = ParallaxActivityHostFragment.of(activity);
    island = nativeOpen(this, name, argumentsJson);
    if (island == 0) {
      handler.post(() -> show(DisplayState.PLACEHOLDER_AFTER_FAILURE));
    }
    host.add(this);
  }

  public ParallaxNativeIslandView(Context context, String name) {
    this(context, name, "");
  }

  public void setIslandListener(IslandListener listener) {
    this.listener = listener;
  }

  public void setPointerInput(PointerInput pointerInput) {
    this.pointerInput = pointerInput;
  }

  /** What shows until the island draws, over it. */
  public void setPlaceholder(View placeholder) {
    if (this.placeholder != null) {
      removeView(this.placeholder);
    }
    this.placeholder = placeholder;
    if (placeholder != null) {
      addView(placeholder);
      hideBehindIsland();
    }
  }

  /** {@code payloadJson} is text the two apps agree on. */
  public void sendMessageToIsland(String name, String payloadJson) {
    if (island != 0) {
      nativeSend(island, name, payloadJson);
    }
  }

  /** Ends the island. The view stays empty. */
  public void closeIsland() {
    if (island != 0) {
      nativeClose(island);
      island = 0;
    }
    host.remove(this);
    unmount();
  }

  private static Activity activity(Context context) {
    Context inner = context;
    while (inner instanceof ContextWrapper) {
      if (inner instanceof Activity) {
        return (Activity) inner;
      }
      inner = ((ContextWrapper) inner).getBaseContext();
    }
    throw new IllegalArgumentException(
        "ParallaxNativeIslandView needs an Activity's context, not " + context);
  }

  // Called by Rust over JNI, from inside GPUI's updates: acted on in a turn of its own. `mount` is
  // TOLD_MOUNT's, which nativeMounted gives back.
  void told(int code, int mount, String name, String json) {
    handler.post(() -> act(code, mount, name, json));
  }

  private void act(int code, int mount, String name, String json) {
    switch (code) {
      case TOLD_MOUNT:
        mount(mount);
        break;
      case TOLD_WAITING:
        unmount();
        show(DisplayState.PLACEHOLDER);
        break;
      case TOLD_LIVE:
        show(DisplayState.ISLAND);
        break;
      case TOLD_FAILED:
        Log.e(TAG, json);
        show(DisplayState.PLACEHOLDER_AFTER_FAILURE);
        break;
      case TOLD_MESSAGE:
        listener.onMessageFromIsland(name, json);
        break;
      case TOLD_DRAW:
      case TOLD_REST:
        if (window != null) {
          window.draws = code == TOLD_DRAW;
          window.frames();
        }
        break;
      default:
        Log.e(TAG, "unknown word from the island: " + code);
        break;
    }
  }

  private void show(DisplayState state) {
    displayState = state;
    hideBehindIsland();
    listener.onDisplayStateChange(state);
  }

  /** The placeholder is over the island, so it goes while the island shows. */
  private void hideBehindIsland() {
    if (placeholder != null) {
      placeholder.setVisibility(displayState == DisplayState.ISLAND ? GONE : VISIBLE);
    }
  }

  private void mount(int mount) {
    if (island == 0 || window != null) {
      return;
    }
    window = new Window();
    // Before its surface, which asks for the GPUI window.
    nativeMounted(island, window.id, mount);
    window.follow(stage);
    window.event(ParallaxActivity.EVENT_FOCUS, hasWindowFocus() ? 1 : 0);
    // The app's native views sit under GPUI's, which takes every touch, as ParallaxActivity has them.
    addView(window.view.delegate.nativeViews.underlay, 0);
    addView(window.view, 1);
    requestApplyInsets();
  }

  private void unmount() {
    if (window == null) {
      return;
    }
    Window closed = window;
    window = null;
    closed.view.delegate.stopFrames();
    setBackCallback(closed, false);
    // Their surface goes with them, before its window does.
    removeView(closed.view);
    removeView(closed.view.delegate.nativeViews.underlay);
    closed.follow(ParallaxActivityHostFragment.Stage.CREATED);
    closed.event(ParallaxActivity.EVENT_DESTROY, 0);
  }

  // ---- The Activity's, from ParallaxActivityHostFragment. ----

  void follow(ParallaxActivityHostFragment.Stage stage) {
    this.stage = stage;
    if (window != null) {
      window.follow(stage);
    }
  }

  void trimMemory(int level) {
    if (window != null) {
      window.event(ParallaxActivity.EVENT_TRIM_MEMORY, level);
    }
  }

  @Override
  public void onWindowFocusChanged(boolean hasWindowFocus) {
    super.onWindowFocusChanged(hasWindowFocus);
    if (window != null) {
      window.event(ParallaxActivity.EVENT_FOCUS, hasWindowFocus ? 1 : 0);
    }
  }

  private final PlatformPlugin.PlatformPluginDelegate windowCalls =
      new PlatformPlugin.PlatformPluginDelegate() {
        // An island never ends its host's Activity. The app closing its own window leaves the view
        // empty until it is scrolled away and back.
        @Override
        public boolean popSystemNavigator() {
          return true;
        }

        // Back goes to the island while it handles it (an open sheet), without Android's predictive
        // preview, which is the page's. Before API 33 back is a key, for the view with focus.
        @Override
        public void setFrameworkHandlesBack(boolean frameworkHandlesBack) {
          if (window != null) {
            setBackCallback(window, frameworkHandlesBack);
          }
        }
      };

  private void setBackCallback(Window window, boolean handles) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || handles == (window.back != null)) {
      return;
    }
    OnBackInvokedDispatcher dispatcher = activity.getOnBackInvokedDispatcher();
    if (handles) {
      window.back =
          () ->
              ParallaxSurfaceView.nativeBackGesture(
                  window.id, ParallaxActivity.BACK_INVOKED, Float.NaN, Float.NaN, 0, 0);
      dispatcher.registerOnBackInvokedCallback(
          OnBackInvokedDispatcher.PRIORITY_DEFAULT, window.back);
    } else {
      dispatcher.unregisterOnBackInvokedCallback(window.back);
      window.back = null;
    }
  }

  @Override
  public boolean dispatchTouchEvent(MotionEvent event) {
    return pointerInput != PointerInput.PAGE_ONLY && super.dispatchTouchEvent(event);
  }

  // Hover and the wheel.
  @Override
  public boolean dispatchGenericMotionEvent(MotionEvent event) {
    return pointerInput != PointerInput.PAGE_ONLY && super.dispatchGenericMotionEvent(event);
  }

  @Override
  public boolean onInterceptTouchEvent(MotionEvent event) {
    if (pointerInput == PointerInput.ISLAND_ONLY
        && event.getActionMasked() == MotionEvent.ACTION_DOWN) {
      getParent().requestDisallowInterceptTouchEvent(true);
    }
    return super.onInterceptTouchEvent(event);
  }

  // ---- Where the view is. ----

  @Override
  protected void onAttachedToWindow() {
    super.onAttachedToWindow();
    getViewTreeObserver().addOnPreDrawListener(watch);
  }

  @Override
  protected void onDetachedFromWindow() {
    getViewTreeObserver().removeOnPreDrawListener(watch);
    super.onDetachedFromWindow();
    // Not report(): until this returns the view still counts as attached and shown.
    reportOutOfSight();
  }

  // Every scroll, animation and layout draws, whichever toolkit made it, and an idle page does not.
  private void report() {
    Rect seen = seen();
    if (seen == null) {
      reportOutOfSight();
      return;
    }
    if (island == 0) {
      return;
    }
    int[] at = new int[2];
    getLocationInWindow(at);
    float density = getResources().getDisplayMetrics().density;
    nativeMoved(
        island,
        at[0] / density,
        at[1] / density,
        getWidth() / density,
        getHeight() / density,
        seen.left / density,
        seen.top / density,
        seen.width() / density,
        seen.height() / density);
    tellInsets();
  }

  private void reportOutOfSight() {
    if (island != 0) {
      nativeMoved(island, 0, 0, 0, 0, 0, 0, 0, 0);
    }
  }

  /**
   * The part of the window this view could show in, where its parents' clips leave it; null when it
   * shows nowhere. A Compose page is one view to this: its own clips are not known here.
   */
  private Rect seen() {
    if (!isAttachedToWindow() || !isShown()) {
      return null;
    }
    View root = getRootView();
    Rect seen = new Rect(0, 0, root.getWidth(), root.getHeight());
    int[] at = new int[2];
    for (ViewParent parent = getParent(); parent instanceof ViewGroup; parent = parent.getParent()) {
      ViewGroup group = (ViewGroup) parent;
      if (group.getClipChildren()) {
        group.getLocationInWindow(at);
        if (!seen.intersect(at[0], at[1], at[0] + group.getWidth(), at[1] + group.getHeight())) {
          return null;
        }
      }
    }
    return seen;
  }

  // ---- Insets: only what reaches into the island. ----

  @Override
  public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
    this.insets = insets;
    overlap = null;
    tellInsets();
    return insets;
  }

  // The island may have moved under a bar, or the keyboard, since the insets last came.
  private void tellInsets() {
    if (insets == null || window == null) {
      return;
    }
    WindowInsets now = overlap(insets);
    if (!now.equals(overlap)) {
      overlap = now;
      window.view.dispatchApplyWindowInsets(now);
    }
  }

  // Each frame of a keyboard animation comes this way, past dispatchApplyWindowInsets, with the whole window's.
  @Override
  public WindowInsets dispatchWindowInsetsAnimationProgress(
      WindowInsets insets, List<WindowInsetsAnimation> runningAnimations) {
    super.dispatchWindowInsetsAnimationProgress(overlap(insets), runningAnimations);
    return insets;
  }

  @SuppressWarnings("deprecation") // API 28 has only replaceSystemWindowInsets.
  private WindowInsets overlap(WindowInsets insets) {
    View root = getRootView();
    int[] at = new int[2];
    getLocationInWindow(at);
    int left = Math.max(0, at[0]);
    int top = Math.max(0, at[1]);
    int right = Math.max(0, root.getWidth() - at[0] - getWidth());
    int bottom = Math.max(0, root.getHeight() - at[1] - getHeight());
    if (Build.VERSION.SDK_INT >= 29) {
      return insets.inset(left, top, right, bottom);
    }
    return insets.replaceSystemWindowInsets(
        Math.max(0, insets.getSystemWindowInsetLeft() - left),
        Math.max(0, insets.getSystemWindowInsetTop() - top),
        Math.max(0, insets.getSystemWindowInsetRight() - right),
        Math.max(0, insets.getSystemWindowInsetBottom() - bottom));
  }
}
