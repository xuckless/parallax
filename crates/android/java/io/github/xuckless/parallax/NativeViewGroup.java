// Parallax's own glue (not ported). The frame sync follows Flutter's
// engine/src/flutter/shell/platform/android/io/flutter/plugin/platform/PlatformViewsController2.java
// @ 3.50.1 as reference: what moves with the app's frame goes into that frame's transaction, what
// moves with a View hierarchy's own drawing goes to its root with applyTransactionOnDraw
// (onEndFrame). How it fits together: docs/native-view-android-groups.md.
package io.github.xuckless.parallax;

import android.annotation.TargetApi;
import android.content.res.Configuration;
import android.graphics.Rect;
import android.graphics.Region;
import android.view.AttachedSurfaceControl;
import android.view.SurfaceControl;
import android.view.SurfaceControlViewHost;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;

/**
 * A GPUI scroll container with native views in it. Its Views share one parent and keep their place
 * in its content, so a scroll step moves that parent alone and lays nothing out.
 */
final class NativeViewGroup {
  /** Ints per group in {@link NativeViews#place}'s array; GroupPlacement::record in native_view_placement.rs. */
  static final int RECORD = 9;

  /** The part of GPUI's surface the content shows through. */
  final Rect viewport = new Rect();

  /** Where the content's origin is on GPUI's surface. */
  int x;

  int y;

  /** Paint order among the frame's views and groups, as a view's. */
  int layer;

  /** Whether the last frame has it. */
  boolean shown;

  /** Its Views' parent, made when the first one comes. */
  Container container;

  /** Takes its place from {@link #RECORD} ints at `i`: {id (low, high), viewport left, top, right, bottom, x, y, layer}. */
  void place(int[] record, int i) {
    viewport.set(record[i + 2], record[i + 3], record[i + 4], record[i + 5]);
    x = record[i + 6];
    y = record[i + 7];
    layer = record[i + 8];
    shown = true;
  }

  /** Which part of the content shows. */
  private Rect window() {
    Rect window = new Rect(viewport);
    window.offset(-x, -y);
    return window;
  }

  /** How the Views' parent is shown. {@link NativeViews} picks one. */
  abstract static class Container {
    final NativeViewSlots slots;

    Container(NativeViewSlots slots) {
      this.slots = slots;
    }

    abstract void place(NativeViewGroup group, NativeViews.Frame frame);

    /** GPUI's surface is new: a child surface moves to it, hidden. */
    abstract void reparent(SurfaceControl.Transaction transaction);

    /** The Activity's configuration changed. */
    abstract void configurationChanged(Configuration configuration);

    /** Its views have left. */
    abstract void release();
  }

  /** A child of the underlay over the viewport, scrolled: in step with the window, so up to a frame behind GPUI. */
  static final class InWindow extends Container {
    InWindow(NativeViewSlots underlay, NativeViewSlots slots) {
      super(slots);
      underlay.add(slots);
    }

    @Override
    void place(NativeViewGroup group, NativeViews.Frame frame) {
      ViewGroup.LayoutParams params = slots.getLayoutParams();
      if (params.width != group.viewport.width() || params.height != group.viewport.height()) {
        params.width = group.viewport.width();
        params.height = group.viewport.height();
        slots.setLayoutParams(params);
      }
      Rect window = group.window();
      slots.setTranslationX(group.viewport.left);
      slots.setTranslationY(group.viewport.top);
      slots.scrollTo(window.left, window.top);
      slots.setZ(group.layer);
      slots.setVisibility(group.shown ? View.VISIBLE : View.GONE);
    }

    @Override
    void reparent(SurfaceControl.Transaction transaction) {}

    @Override
    void configurationChanged(Configuration configuration) {}

    @Override
    void release() {
      NativeViewSlots.remove(slots);
    }
  }

  /**
   * A surface under GPUI's buffer, moved by the transaction GPUI's next buffer carries, so its
   * views and their holes land in one frame. The surface holds the viewport and a margin of the
   * content around it. When the viewport nears the margin's edge the surface takes another part of
   * the content: its drawing and its place in the content change in one transaction, the one the
   * views' own next buffer carries, so nothing on screen moves.
   */
  @TargetApi(34)
  static final class InSurface extends Container {
    /** The margin on each side, as a part of the viewport: more scrolls longer between redraws, and holds more memory. */
    private static final float MARGIN = 0.25f;

    private final SurfaceView surfaceView;
    private final NativeViews.ViewSurface host;

    /** The host's other end: its surface, and the only way to tell its window of a new configuration. */
    private final SurfaceControlViewHost.SurfacePackage embedded;

    /** The content: its origin is the content's, its crop the viewport. Moves with GPUI's buffer. */
    private final SurfaceControl content;

    /** What the views draw into, a child of `content`. Moves with their buffer. */
    private final SurfaceControl drawn;

    /** The part of the content `drawn` holds. */
    private final Rect held = new Rect();

    /** `transaction` is the frame's that shows the group first (NativeViews.Frame). */
    InSurface(SurfaceView surfaceView, NativeViewSlots slots, SurfaceControl.Transaction transaction) {
      super(slots);
      this.surfaceView = surfaceView;
      // Keys and the IME are the Activity's window's: a view focused in this one would get neither.
      slots.setDescendantFocusability(ViewGroup.FOCUS_BLOCK_DESCENDANTS);
      slots.addOnAttachStateChangeListener(
          new View.OnAttachStateChangeListener() {
            // Every touch is GPUI's view's, which hands a native view its own
            // (NativeViewTouchDispatcher): this window takes none.
            @Override
            public void onViewAttachedToWindow(View view) {
              view.getRootSurfaceControl().setTouchableRegion(new Region());
            }

            @Override
            public void onViewDetachedFromWindow(View view) {}
          });
      host =
          new NativeViews.ViewSurface(
              slots.getContext(), surfaceView.getDisplay(), surfaceView.getHostToken());
      // A size before the first placement: setView lays the views out at once.
      host.setView(slots, 1, 1);
      embedded = host.getSurfacePackage();
      drawn = embedded.getSurfaceControl();
      content = new SurfaceControl.Builder().setName("parallax native view group").build();
      transaction.reparent(drawn, content).setVisibility(drawn, true);
      reparent(transaction);
    }

    @Override
    void place(NativeViewGroup group, NativeViews.Frame frame) {
      SurfaceControl.Transaction transaction = frame.withFrame();
      transaction.setVisibility(content, group.shown);
      // Gone, the window frees its buffers: a page the person left keeps its pooled views only.
      slots.setVisibility(group.shown ? View.VISIBLE : View.GONE);
      if (!group.shown) {
        return;
      }
      Rect window = group.window();
      hold(window);
      transaction
          .setPosition(content, group.x, group.y)
          .setCrop(content, window)
          .setLayer(content, group.layer);
    }

    /** Moves `drawn` to another part of the content, where `window` is near the edge of what it holds. */
    private void hold(Rect window) {
      int marginX = Math.round(window.width() * MARGIN);
      int marginY = Math.round(window.height() * MARGIN);
      Rect needed = new Rect(window);
      needed.inset(-marginX / 2, -marginY / 2);
      int width = window.width() + 2 * marginX;
      int height = window.height() + 2 * marginY;
      boolean resized = width != held.width() || height != held.height();
      if (!resized && held.contains(needed)) {
        return;
      }
      held.set(window);
      held.inset(-marginX, -marginY);
      if (resized) {
        host.relayout(width, height);
      }
      slots.scrollTo(held.left, held.top);
      SurfaceControl.Transaction moved =
          new SurfaceControl.Transaction().setPosition(drawn, held.left, held.top);
      AttachedSurfaceControl root = slots.getRootSurfaceControl();
      if (root == null) {
        // Before its first traversal, nothing is drawn yet that could be out of place.
        moved.apply();
      } else {
        root.applyTransactionOnDraw(moved);
        // The scroll alone may leave nothing to draw (no view in either part), and the move waits for a draw.
        slots.invalidate();
      }
    }

    /** Under GPUI's buffer (a negative layer among its surface's children), hidden. */
    @Override
    void reparent(SurfaceControl.Transaction transaction) {
      SurfaceControl parent = surfaceView.getSurfaceControl();
      if (parent != null && parent.isValid()) {
        transaction.reparent(content, parent).setLayer(content, -1).setVisibility(content, false);
      }
    }

    /** Android gives a new configuration to the windows WindowManager knows, and the host's is none of them. */
    @Override
    void configurationChanged(Configuration configuration) {
      embedded.notifyConfigurationChanged(configuration);
    }

    @Override
    void release() {
      new SurfaceControl.Transaction().reparent(content, null).apply();
      host.release();
      // `drawn` with it.
      embedded.release();
      content.release();
    }
  }
}
