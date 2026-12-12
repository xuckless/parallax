// Ported from androidx/androidx viewpager/viewpager/src/main/java/androidx/viewpager/widget/ViewPager.java (canScroll)
// @ ce91ce1c3dd85c79c8d399471d0d5c9e7ecb6d9b. Copyright 2018 The Android Open Source Project. Apache-2.0, see
// third_party/androidx/LICENSE.
//
// Both axes instead of one, and the view itself is always checked.
package io.github.xuckless.parallax;

import android.view.View;
import android.view.ViewGroup;

/** Whether a native view's own scrollers can follow a scroll or a drag. */
final class NativeViewScrollers {
  // The edge it goes towards: gpui's ScrollTowards, as native_view.rs sends it. The opposite one is `towards ^ 1`.
  static final int TOP = 0;
  static final int BOTTOM = 1;
  static final int LEFT = 2;
  static final int RIGHT = 3;

  private NativeViewScrollers() {}

  /** Where a finger that moved by (dx, dy) scrolls to: ScrollTowards::of. */
  static int towards(float dx, float dy) {
    return Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? LEFT : RIGHT) : (dy > 0 ? TOP : BOTTOM);
  }

  /**
   * Tests scrollability within v and child views of v towards an edge.
   *
   * @param x X coordinate of the active touch point
   * @param y Y coordinate of the active touch point
   */
  static boolean canScroll(View v, int towards, int x, int y) {
    if (v instanceof ViewGroup) {
      final ViewGroup group = (ViewGroup) v;
      final int scrollX = v.getScrollX();
      final int scrollY = v.getScrollY();
      final int count = group.getChildCount();
      // Count backwards - let topmost views consume scroll distance first.
      for (int i = count - 1; i >= 0; i--) {
        // This will not work for transformed views in Honeycomb+
        final View child = group.getChildAt(i);
        if (x + scrollX >= child.getLeft()
            && x + scrollX < child.getRight()
            && y + scrollY >= child.getTop()
            && y + scrollY < child.getBottom()
            && canScroll(
                child, towards, x + scrollX - child.getLeft(), y + scrollY - child.getTop())) {
          return true;
        }
      }
    }
    int direction = towards == TOP || towards == LEFT ? -1 : 1;
    return towards == TOP || towards == BOTTOM
        ? v.canScrollVertically(direction)
        : v.canScrollHorizontally(direction);
  }
}
