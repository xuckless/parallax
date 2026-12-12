// Parallax's own glue (not ported). How it fits together: docs/native-view-android-groups.md.
package io.github.xuckless.parallax;

import android.content.Context;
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

  NativeViewSlots(Context context, Runnable viewTakesDrag) {
    super(context);
    this.viewTakesDrag = viewTakesDrag;
    // Insets are GPUI's: without this, a view that fits system windows could consume them before
    // GPUI's view, the next sibling, sees them (API 28-29 stop at the first consumer).
    setOnApplyWindowInsetsListener((view, insets) -> insets);
    // Keys and Back stay GPUI's: a forwarded tap must not move Android focus into a view (a
    // WebView takes it on touch). NativeViews.focus() lets it in while GPUI focuses the view's
    // handle.
    setDescendantFocusability(ViewGroup.FOCUS_BLOCK_DESCENDANTS);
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
