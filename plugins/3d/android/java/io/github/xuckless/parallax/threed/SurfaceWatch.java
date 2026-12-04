// Parallax's own glue (not ported). How it fits together: docs/plugin-3d.md.
package io.github.xuckless.parallax.threed;

import android.view.SurfaceHolder;

/**
 * Tells parallax-3d's Rust when a SurfaceView's Surface comes and goes (src/host/android.rs). The
 * Surface exists only while the view is laid out and shown; Rust draws into it while it does and
 * drops its wgpu surface inside surfaceDestroyed, before Android takes the Surface back. All calls
 * run on the main thread, where GPUI and Rust's viewport run.
 */
final class SurfaceWatch implements SurfaceHolder.Callback {
  /** Rust's watch, alive until Rust removes this callback. */
  private final long watch;

  private SurfaceWatch(long watch) {
    this.watch = watch;
  }

  /** Watches holder's Surface for Rust's watch; a Surface already there counts as created. */
  static SurfaceWatch watch(SurfaceHolder holder, long watch) {
    SurfaceWatch callback = new SurfaceWatch(watch);
    holder.addCallback(callback);
    if (holder.getSurface().isValid()) {
      nativeSurfaceCreated(watch);
    }
    return callback;
  }

  @Override
  public void surfaceCreated(SurfaceHolder holder) {
    nativeSurfaceCreated(watch);
  }

  /** The size follows the GPUI element, which Rust reads each frame. */
  @Override
  public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}

  @Override
  public void surfaceDestroyed(SurfaceHolder holder) {
    nativeSurfaceDestroyed(watch);
  }

  // Bound by RegisterNatives (the `natives` table in src/host/android.rs).
  private static native void nativeSurfaceCreated(long watch);

  private static native void nativeSurfaceDestroyed(long watch);
}
