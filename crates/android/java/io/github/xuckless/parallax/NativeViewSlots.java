// Parallax's own glue (not ported). How it fits together: docs/native-view-android-groups.md.
package io.github.xuckless.parallax;

import android.content.Context;
import android.view.FocusFinder;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import java.util.ArrayList;

/**
 * A parent of the app's native Views. A view is laid out again only for a new size: a move is a
 * translation, which costs no layout pass (Compose measures its content in each).
 */
class NativeViewSlots extends FrameLayout {
  /** A view won the current drag, and says so as every Android scroller does to its parents. */
  private final Runnable viewTakesDrag;

  /** Tab went past one of a view's ends. */
  interface FocusLeavesView {
    void leave(View view, boolean pastLastPart);
  }

  private final FocusLeavesView focusLeavesView;

  NativeViewSlots(Context context, Runnable viewTakesDrag, FocusLeavesView focusLeavesView) {
    super(context);
    this.viewTakesDrag = viewTakesDrag;
    this.focusLeavesView = focusLeavesView;
    // Insets are GPUI's: without this, a view that fits system windows could consume them before
    // GPUI's view, the next sibling, sees them (API 28-29 stop at the first consumer).
    setOnApplyWindowInsetsListener((view, insets) -> insets);
  }

  /** Takes `view` from where it is, without a size yet. Left, or a right-to-left locale starts it at the right. */
  void add(View view) {
    remove(view);
    addView(view, new FrameLayout.LayoutParams(0, 0, Gravity.LEFT | Gravity.TOP));
  }

  /** Shows `view` here, at `placement` in this parent's content. */
  void place(View view, NativeViews.Placement placement) {
    if (view.getParent() != this) {
      add(view);
    }
    ViewGroup.LayoutParams params = view.getLayoutParams();
    if (params.width != placement.width || params.height != placement.height) {
      params.width = placement.width;
      params.height = placement.height;
      view.setLayoutParams(params);
    }
    view.setTranslationX(placement.x);
    view.setTranslationY(placement.y);
    view.setClipBounds(placement.unclipped() ? null : placement.clip);
    // Children draw by Z: GPUI's paint order. Negative, so no elevation shadow.
    view.setZ(placement.layer);
    view.setVisibility(View.VISIBLE);
  }

  static void remove(View view) {
    if (view.getParent() != null) {
      ((ViewGroup) view.getParent()).removeView(view);
    }
  }

  /**
   * Where a focus key goes from `focused`, asked up the parents from it (a WebView past its last link,
   * ViewRootImpl for any other View). Focus stays in the view: the next one over is GPUI's to choose,
   * and every key but Tab stops at its edge. `focused` itself is "nowhere".
   */
  @Override
  public View focusSearch(View focused, int direction) {
    View view = focused;
    while (view.getParent() != this) {
      if (!(view.getParent() instanceof View)) {
        return super.focusSearch(focused, direction);
      }
      view = (View) view.getParent();
    }
    if (direction != FOCUS_FORWARD && direction != FOCUS_BACKWARD) {
      View next =
          view instanceof ViewGroup
              ? FocusFinder.getInstance().findNextFocus((ViewGroup) view, focused, direction)
              : null;
      return next == null ? focused : next;
    }
    // The order requestFocus(direction) enters the view in.
    ArrayList<View> parts = view.getFocusables(direction);
    boolean forward = direction == FOCUS_FORWARD;
    int next = parts.indexOf(focused) + (forward ? 1 : -1);
    if (next >= 0 && next < parts.size()) {
      return parts.get(next);
    }
    focusLeavesView.leave(view, forward);
    return focused;
  }

  @Override
  public void requestDisallowInterceptTouchEvent(boolean disallowIntercept) {
    super.requestDisallowInterceptTouchEvent(disallowIntercept);
    if (disallowIntercept) {
      viewTakesDrag.run();
    }
  }

  // The views are read only where GPUI's tree puts them (addChild(View) on their placeholder, in
  // reading order), never a second time as this layout's children.
  @Override
  public void addChildrenForAccessibility(ArrayList<View> outChildren) {}
}
