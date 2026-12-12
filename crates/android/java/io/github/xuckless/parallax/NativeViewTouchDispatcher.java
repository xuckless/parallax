// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/JSTouchDispatcher.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea), Kotlin to Java. Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
//
// Kept: handleTouchEvent's gesture tracking (the target is found on ACTION_DOWN and keeps every
// event until ACTION_UP or ACTION_CANCEL) and its log messages. The target is a native view's
// handle, found by GPUI's hit test, and each event goes to the view itself, offset into its
// coordinates (NativeViews.dispatchTouchEvent, Flutter's translateMotionEvent), not to JS.
// Parallax's own (not in RN): the view's touch mode (NativeViews.touches) decides at the down
// whether the gesture goes to it and whether GPUI gets it too; handleGenericMotionEvent sends wheel
// turns the same way. Who wins a touch the view shares with GPUI is decided by GPUI's core (patch
// 0186), not here: docs/native-view-android.md.
package io.github.xuckless.parallax;

import android.util.Log;
import android.view.MotionEvent;

/**
 * Forwards touch gestures that start on a native view which takes them (GPUI's hit test says the
 * view is topmost there, no GPUI element over it) to that Android View; GPUI gets the same events
 * too, none of them, or competes for them, as the view's touch mode says. ParallaxSurfaceView calls
 * {@link #handleTouchEvent} for every touch, before GPUI's own processor.
 */
final class NativeViewTouchDispatcher {
  private static final String TAG = "NativeViewTouch";

  /** GPUI's answer for a touch down: the handle of the native view topmost there, or -1. */
  interface HitTest {
    int nativeViewAt(float x, float y);
  }

  /** Gives GPUI an event that view `nativeView` has too. Returns whether GPUI has won a touch of it. */
  interface Contest {
    boolean dispatch(MotionEvent event, int nativeView);
  }

  private final HitTest hitTest;

  private final NativeViews nativeViews;

  private final Contest contest;

  /** Whose the current gesture is. */
  private enum Gesture {
    /** GPUI's: none is under way, it started on no view that takes touches, or GPUI won it. */
    GPUI,
    /** The view's and GPUI's, each on its own (TOUCHES_ON). */
    BOTH,
    /** The view's, while GPUI competes for it (TOUCHES_VIEW). */
    SHARED,
    /** The view's: it asked to keep a SHARED one, and GPUI has yet to hear so. */
    HELD,
    /** The view's alone, to its end. */
    VIEW,
  }

  private Gesture gesture = Gesture.GPUI;

  /** The native view a gesture that isn't GPUI's goes to (RN's targetTag). */
  private int targetTag = -1;

  NativeViewTouchDispatcher(HitTest hitTest, NativeViews nativeViews, Contest contest) {
    this.hitTest = hitTest;
    this.nativeViews = nativeViews;
    this.contest = contest;
    // A scroller inside the view (a month pager, a WebView's carousel) has taken the drag. It may say
    // so between events too, so GPUI hears it with the next one (compete).
    nativeViews.onViewTakesDrag(
        () -> {
          if (gesture == Gesture.SHARED) {
            gesture = Gesture.HELD;
          }
        });
  }

  /** Forwards `ev` to the gesture's view, if it has one. Returns false when GPUI still has to get it. */
  boolean handleTouchEvent(MotionEvent ev) {
    int action = ev.getActionMasked();
    if (action == MotionEvent.ACTION_DOWN) {
      if (gesture != Gesture.GPUI) {
        Log.e(TAG, "Got DOWN touch before receiving UP or CANCEL from last gesture");
      }

      // First event for this gesture. We use the hit test to find the native view that will handle
      // this gesture, if any.
      targetTag = hitTest.nativeViewAt(ev.getX(), ev.getY());
      gesture = started(nativeViews.touches(targetTag), ev);
    }
    if (gesture == Gesture.GPUI) {
      return false;
    }
    boolean toGpui = gesture == Gesture.BOTH;
    switch (action) {
      case MotionEvent.ACTION_DOWN:
      case MotionEvent.ACTION_MOVE:
      case MotionEvent.ACTION_POINTER_DOWN:
      case MotionEvent.ACTION_POINTER_UP:
        nativeViews.dispatchTouchEvent(targetTag, ev);
        compete(ev);
        break;
      case MotionEvent.ACTION_UP:
      case MotionEvent.ACTION_CANCEL:
        // End of the gesture: we expect no further event associated with it.
        nativeViews.dispatchTouchEvent(targetTag, ev);
        compete(ev);
        gesture = Gesture.GPUI;
        break;
      default:
        Log.w(TAG, "Warning : touch event was ignored. Action=" + action + " Target=" + targetTag);
    }
    return !toGpui;
  }

  private static Gesture started(int mode, MotionEvent ev) {
    switch (mode) {
      case NativeViews.TOUCHES_OFF:
        return Gesture.GPUI;
      case NativeViews.TOUCHES_ON:
        return Gesture.BOTH;
      case NativeViews.TOUCHES_EXCLUSIVE:
        return Gesture.VIEW;
      default:
        // TOUCHES_VIEW and its claims. GPUI competes for touches; a mouse would click behind the view.
        return ev.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE ? Gesture.VIEW : Gesture.SHARED;
    }
  }

  /**
   * GPUI's turn at an event of a shared gesture, after the view's: the innermost is asked first. The
   * loser's touches are cancelled, all of them: to a View they are one gesture.
   */
  private void compete(MotionEvent ev) {
    switch (gesture) {
      case SHARED:
        if (contest.dispatch(ev, targetTag)) {
          gesture = Gesture.GPUI;
          MotionEvent cancel = cancelled(ev);
          nativeViews.dispatchTouchEvent(targetTag, cancel);
          cancel.recycle();
        }
        break;
      case HELD:
        gesture = Gesture.VIEW;
        MotionEvent cancel = cancelled(ev);
        contest.dispatch(cancel, targetTag);
        cancel.recycle();
        break;
      case GPUI:
      case BOTH:
      case VIEW:
        break;
    }
  }

  private static MotionEvent cancelled(MotionEvent ev) {
    MotionEvent cancel = MotionEvent.obtain(ev);
    cancel.setAction(MotionEvent.ACTION_CANCEL);
    return cancel;
  }

  /**
   * A wheel turn over a native view goes where a touch there would: to it as well, to it alone, or
   * (TOUCHES_VIEW) to it alone along an axis it claims. Returns whether it is the view's alone.
   */
  boolean handleGenericMotionEvent(MotionEvent ev) {
    if (ev.getActionMasked() != MotionEvent.ACTION_SCROLL) {
      return false;
    }
    int hit = hitTest.nativeViewAt(ev.getX(), ev.getY());
    int mode = nativeViews.touches(hit);
    int axis =
        ev.getAxisValue(MotionEvent.AXIS_VSCROLL) != 0
            ? NativeViews.CLAIMS_VERTICAL
            : NativeViews.CLAIMS_HORIZONTAL;
    boolean unclaimed = mode >= NativeViews.TOUCHES_VIEW && (mode & axis) == 0;
    if (mode == NativeViews.TOUCHES_OFF || unclaimed) {
      return false;
    }
    nativeViews.dispatchGenericMotionEvent(hit, ev);
    return mode != NativeViews.TOUCHES_ON;
  }
}
