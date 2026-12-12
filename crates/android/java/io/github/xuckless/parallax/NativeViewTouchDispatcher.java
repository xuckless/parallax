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
// turns the same way.
//
// Who wins a drag on a view that keeps only some axes (winner, Gesture.VIEW_SO_FAR) is ported from
// flutter/flutter packages/flutter/lib/src/gestures/monodrag.dart @ 3.50.1
// (hasSufficientGlobalDistanceToAccept of the horizontal and vertical recognizers) with
// arena.dart's rule: the first member to accept wins and the others are rejected; the innermost is
// asked first. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// Dart to Java; here the members are the native view and GPUI, whose rejection is an
// ACTION_CANCEL and whose late acceptance is a replayed ACTION_DOWN. How it fits together:
// docs/native-view-android.md.
package io.github.xuckless.parallax;

import android.util.Log;
import android.view.MotionEvent;
import android.view.ViewConfiguration;
import java.util.function.Consumer;

/**
 * Forwards touch gestures that start on a native view the app asked to forward to (GPUI's hit
 * test says the view is topmost there, no GPUI element over it) to that Android View; GPUI gets
 * the same events too, none of them, or a drag the view has no use for, as the view's touch mode
 * says. ParallaxSurfaceView calls {@link
 * #handleTouchEvent} for every touch, before GPUI's own processor.
 */
final class NativeViewTouchDispatcher {
  private static final String TAG = "NativeViewTouch";

  /** GPUI's answer for a touch down: the handle of the native view topmost there, or -1. */
  interface HitTest {
    int nativeViewAt(float x, float y);
  }

  private final HitTest hitTest;

  private final NativeViews nativeViews;

  /** GPUI's own touch processor: a drag it takes over from a view starts with the down it missed. */
  private final Consumer<MotionEvent> gpui;

  /** Whose the current gesture is. */
  private enum Gesture {
    /** GPUI's: none is under way, it started on no view that takes touches, or a drag was GPUI's. */
    GPUI,
    /** The view's and GPUI's (TOUCHES_ON). */
    BOTH,
    /** The view's, until a drag along an axis it doesn't claim (TOUCHES_VIEW). */
    VIEW_SO_FAR,
    /** The view's alone, to its end: a TOUCHES_EXCLUSIVE view's, or won. */
    VIEW,
  }

  private Gesture gesture = Gesture.GPUI;

  /** The native view a gesture that isn't GPUI's goes to (RN's targetTag). */
  private int targetTag = -1;

  /** The down of a VIEW_SO_FAR gesture. */
  private MotionEvent down;

  NativeViewTouchDispatcher(
      HitTest hitTest, NativeViews nativeViews, Consumer<MotionEvent> gpui) {
    this.hitTest = hitTest;
    this.nativeViews = nativeViews;
    this.gpui = gpui;
    // A scroller inside the view (a month pager, a WebView's carousel) has taken the drag.
    nativeViews.onViewTakesDrag(this::viewAccepts);
  }

  /** Forwards `ev` to the gesture's view, if it has one. Returns whether the event is the view's alone. */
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
      if (down != null) {
        down.recycle();
      }
      down = MotionEvent.obtain(ev);
    }
    if (gesture == Gesture.GPUI) {
      return false;
    }
    switch (action) {
      case MotionEvent.ACTION_DOWN:
      case MotionEvent.ACTION_MOVE:
        // The view first: it is the innermost, and may accept by itself (viewAccepts).
        nativeViews.dispatchTouchEvent(targetTag, ev);
        if (gesture == Gesture.VIEW_SO_FAR) {
          gesture = winner(ev);
          if (gesture == Gesture.GPUI) {
            hand(ev);
          }
        }
        break;
      case MotionEvent.ACTION_POINTER_DOWN:
      case MotionEvent.ACTION_POINTER_UP:
        // Two fingers on a view are the view's: no scroll container around it follows them.
        viewAccepts();
        nativeViews.dispatchTouchEvent(targetTag, ev);
        break;
      case MotionEvent.ACTION_UP:
      case MotionEvent.ACTION_CANCEL:
        // End of the gesture: we expect no further event associated with it.
        nativeViews.dispatchTouchEvent(targetTag, ev);
        boolean alone = gesture != Gesture.BOTH;
        gesture = Gesture.GPUI;
        return alone;
      default:
        Log.w(TAG, "Warning : touch event was ignored. Action=" + action + " Target=" + targetTag);
    }
    return gesture == Gesture.VIEW || gesture == Gesture.VIEW_SO_FAR;
  }

  private void viewAccepts() {
    if (gesture == Gesture.VIEW_SO_FAR) {
      gesture = Gesture.VIEW;
    }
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
        // TOUCHES_VIEW and its claims. GPUI scrolls nothing by a mouse drag.
        return ev.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE
            ? Gesture.VIEW
            : Gesture.VIEW_SO_FAR;
    }
  }

  /** The arena at a move of a VIEW_SO_FAR gesture: the view accepts its axes, then GPUI the others. */
  private Gesture winner(MotionEvent ev) {
    int slop = ViewConfiguration.get(nativeViews.context()).getScaledTouchSlop();
    int claims = nativeViews.touches(targetTag);
    int accepted =
        (Math.abs(ev.getX() - down.getX()) > slop ? NativeViews.CLAIMS_HORIZONTAL : 0)
            | (Math.abs(ev.getY() - down.getY()) > slop ? NativeViews.CLAIMS_VERTICAL : 0);
    if ((accepted & claims) != 0) {
      return Gesture.VIEW;
    }
    return accepted == 0 ? Gesture.VIEW_SO_FAR : Gesture.GPUI;
  }

  /** GPUI won the drag at `ev`: the view's touch ends, and GPUI gets the down it missed (then `ev`, as any move of its). */
  private void hand(MotionEvent ev) {
    MotionEvent cancel = MotionEvent.obtain(ev);
    cancel.setAction(MotionEvent.ACTION_CANCEL);
    nativeViews.dispatchTouchEvent(targetTag, cancel);
    cancel.recycle();
    gpui.accept(down);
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
