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
import android.widget.FrameLayout;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

/**
 * The island {@code name} of the Parallax app, in a page of any Activity. Give it a size as any view
 * without one of its own. Parallax decides when an island's window opens, rests and closes
 * (crates/parallax/src/island.rs); this says where the view is and shows what it is told to.
 *
 * <p>{@link #close} it when the page is done with it: a view taken out of the page may come back. The
 * Activity's end closes it too.
 */
public final class ParallaxView extends FrameLayout
    implements PlatformPlugin.PlatformPluginDelegate {
  private static final String TAG = "ParallaxView";

  /** Who a finger on the island moves first. */
  public enum Touch {
    /** The page: a drag across the island scrolls the page it is in. */
    PAGE,
    /** The island: the page does not scroll for a touch that starts on it (a map, a list inside). */
    ISLAND
  }

  public enum Phase {
    /** No window, or none that has drawn: the poster shows. */
    WAITING,
    LIVE,
    /** The reason is in the log. The poster stays; scrolling away and back tries again. */
    FAILED
  }

  /** What an island tells its page. */
  public interface Listener {
    /** The island's message; {@code json} is text the two apps agree on. */
    default void onMessage(String name, String json) {}

    default void onPhase(Phase phase) {}
  }

  // Bound by nativeIslands (crates/parallax/src/island/android.rs). Where the view is, in dp.
  private static native int nativeOpen(ParallaxView view, String name, String args);

  private static native void nativeMoved(
      int island,
      float left, float top, float width, float height,
      float seenLeft, float seenTop, float seenWidth, float seenHeight);

  private static native void nativeSend(int island, String name, String json);

  private static native void nativeClose(int island);

  // The window's view is made: `activity` is its nativeActivityCreated id.
  private static native void nativeMounted(int island, int activity);

  // Defined by the app's `parallax::islands!`, and found by this name: binds the ones above.
  private static native void nativeIslands();

  // What told() is told; the `code`s of crates/parallax/src/island/android.rs. To add one: a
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
  private final ParallaxHostFragment host;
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
    ParallaxHostFragment.Stage stage = ParallaxHostFragment.Stage.CREATED;

    /** Whether the island is where it is worth a frame. */
    boolean draws = true;

    OnBackInvokedCallback back;

    Window() {
      PlatformPlugin platformPlugin = new PlatformPlugin(activity, ParallaxView.this);
      id = ParallaxSurfaceView.nativeActivityCreated(platformPlugin);
      view = new ParallaxTextureView(activity, id, platformPlugin);
      ParallaxSurfaceView.nativeViewCreated(id, view.delegate.nativeViews);
    }

    /** To the Activity's stage, one callback at a time, as Android would. */
    void follow(ParallaxHostFragment.Stage to) {
      while (stage != to) {
        boolean up = stage.compareTo(to) < 0;
        switch (stage) {
          case CREATED:
            event(ParallaxActivity.EVENT_START, 0);
            stage = ParallaxHostFragment.Stage.STARTED;
            break;
          case STARTED:
            event(up ? ParallaxActivity.EVENT_RESUME : ParallaxActivity.EVENT_STOP, 0);
            stage = up ? ParallaxHostFragment.Stage.RESUMED : ParallaxHostFragment.Stage.CREATED;
            break;
          case RESUMED:
            event(ParallaxActivity.EVENT_PAUSE, 0);
            stage = ParallaxHostFragment.Stage.STARTED;
            break;
        }
      }
      frames();
    }

    void frames() {
      if (draws && stage == ParallaxHostFragment.Stage.RESUMED) {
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

  private ParallaxHostFragment.Stage stage = ParallaxHostFragment.Stage.CREATED;
  private Listener listener = new Listener() {};
  private Touch touch = Touch.PAGE;
  private View poster;

  /** The page's insets as they last came, and what of them the island was told. */
  private WindowInsets insets;

  private WindowInsets overlap;

  public ParallaxView(Context context, String name, String args) {
    super(context);
    activity = activity(context);
    // Once per process; loading again does nothing.
    System.loadLibrary(ParallaxActivity.libName(context));
    nativeIslands();
    host = ParallaxHostFragment.of(activity);
    island = nativeOpen(this, name, args);
    if (island == 0) {
      handler.post(() -> listener.onPhase(Phase.FAILED));
    }
    host.add(this);
  }

  public ParallaxView(Context context, String name) {
    this(context, name, "");
  }

  public void setListener(Listener listener) {
    this.listener = listener;
  }

  public void setTouch(Touch touch) {
    this.touch = touch;
  }

  /** What shows until the island draws, over it. */
  public void setPoster(View poster) {
    if (this.poster != null) {
      removeView(this.poster);
    }
    this.poster = poster;
    if (poster != null) {
      addView(poster);
    }
  }

  /** Sends the island a message: {@code json} is text the two apps agree on. */
  public void send(String name, String json) {
    if (island != 0) {
      nativeSend(island, name, json);
    }
  }

  /** Ends the island. The view stays empty. */
  public void close() {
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
    throw new IllegalArgumentException("ParallaxView needs an Activity's context, not " + context);
  }

  // Called by Rust over JNI, from inside GPUI's updates: acted on in a turn of its own.
  void told(int code, String name, String json) {
    handler.post(() -> act(code, name, json));
  }

  private void act(int code, String name, String json) {
    switch (code) {
      case TOLD_MOUNT:
        mount();
        break;
      case TOLD_WAITING:
        unmount();
        showPoster(true);
        listener.onPhase(Phase.WAITING);
        break;
      case TOLD_LIVE:
        showPoster(false);
        listener.onPhase(Phase.LIVE);
        break;
      case TOLD_FAILED:
        Log.e(TAG, json);
        listener.onPhase(Phase.FAILED);
        break;
      case TOLD_MESSAGE:
        listener.onMessage(name, json);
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

  private void showPoster(boolean shown) {
    if (poster != null) {
      poster.setVisibility(shown ? VISIBLE : GONE);
    }
  }

  private void mount() {
    if (island == 0 || window != null) {
      return;
    }
    window = new Window();
    // Before its surface, which asks for the GPUI window.
    nativeMounted(island, window.id);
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
    closed.follow(ParallaxHostFragment.Stage.CREATED);
    closed.event(ParallaxActivity.EVENT_DESTROY, 0);
  }

  // ---- The Activity's, from ParallaxHostFragment. ----

  void follow(ParallaxHostFragment.Stage stage) {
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

  // PlatformPluginDelegate: an island never ends its host's Activity. The app closing its own window
  // leaves the view empty until it is scrolled away and back.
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
  public boolean onInterceptTouchEvent(MotionEvent event) {
    if (touch == Touch.ISLAND && event.getActionMasked() == MotionEvent.ACTION_DOWN) {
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
    report();
  }

  // Every scroll, animation and layout draws, whichever toolkit made it, and an idle page does not.
  private void report() {
    if (island == 0) {
      return;
    }
    Rect seen = seen();
    int[] at = new int[2];
    getLocationInWindow(at);
    float density = getResources().getDisplayMetrics().density;
    if (seen == null) {
      nativeMoved(island, 0, 0, 0, 0, 0, 0, 0, 0);
    } else {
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
    WindowInsets now = overlap();
    if (!now.equals(overlap)) {
      overlap = now;
      window.view.dispatchApplyWindowInsets(now);
    }
  }

  @SuppressWarnings("deprecation") // API 28 has only replaceSystemWindowInsets.
  private WindowInsets overlap() {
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
