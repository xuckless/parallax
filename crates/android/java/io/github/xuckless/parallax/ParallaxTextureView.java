// Ported from flutter/flutter
// engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterTextureView.java
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Parallax changes: the surface goes to Rust through ParallaxViewDelegate (which replaces the
// FlutterRenderer and is there from the start: no attach, detach, pause or resume); the view takes
// the input FlutterView takes around it. Dropped: content sizing, the XML constructor, RenderSurface,
// androidx annotations. Ledger: third_party/flutter/PORTED.md. How it fits together:
// docs/native-islands-android.md.
package io.github.xuckless.parallax;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.SurfaceTexture;
import android.util.SparseArray;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.TextureView;
import android.view.ViewStructure;
import android.view.WindowInsets;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.autofill.AutofillValue;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;

/**
 * GPUI's view in an app someone else wrote ({@link ParallaxNativeIslandView}): a texture, so the page's clips,
 * rounded corners, alpha and stacking apply to it as to any view, native views in its holes included.
 * A SurfaceView with holes sits above the whole window.
 */
final class ParallaxTextureView extends TextureView {
  final ParallaxViewDelegate delegate;

  private Surface renderSurface;

  // Connects the {@code SurfaceTexture} beneath this {@code TextureView} with native code.
  private final SurfaceTextureListener surfaceTextureListener =
      new SurfaceTextureListener() {
        @Override
        public void onSurfaceTextureAvailable(
            SurfaceTexture surfaceTexture, int width, int height) {
          renderSurface = new Surface(surfaceTexture);
          delegate.surfaceCreated(renderSurface);
          delegate.surfaceChanged(width, height);
        }

        @Override
        public void onSurfaceTextureSizeChanged(SurfaceTexture surface, int width, int height) {
          delegate.surfaceChanged(width, height);
        }

        @Override
        public void onSurfaceTextureUpdated(SurfaceTexture surface) {
          // Invoked every time a new frame is available. We don't care.
        }

        @Override
        public boolean onSurfaceTextureDestroyed(SurfaceTexture surface) {
          delegate.surfaceDestroyed();

          // Definitively release the surface to avoid leaked closeables, just in case
          if (renderSurface != null) {
            renderSurface.release();
            renderSurface = null;
          }

          // Return true to indicate that no further painting will take place
          // within this SurfaceTexture.
          return true;
        }
      };

  ParallaxTextureView(Context context, int activity, PlatformPlugin platformPlugin) {
    super(context);
    delegate = new ParallaxViewDelegate(this, null, activity, platformPlugin);
    // Listen for when our underlying SurfaceTexture becomes available, changes size, or
    // gets destroyed, and take the appropriate actions.
    setSurfaceTextureListener(surfaceTextureListener);
  }

  @Override
  protected void onConfigurationChanged(Configuration newConfig) {
    super.onConfigurationChanged(newConfig);
    delegate.onConfigurationChanged(newConfig);
  }

  @Override
  public boolean onTouchEvent(MotionEvent event) {
    return delegate.onTouchEvent(event);
  }

  @Override
  public boolean onGenericMotionEvent(MotionEvent event) {
    return delegate.onGenericMotionEvent(event) || super.onGenericMotionEvent(event);
  }

  // The page's focus stays where it is: a text field in the island takes it (TextInputPlugin).
  @Override
  protected void onAttachedToWindow() {
    super.onAttachedToWindow();
    delegate.onAttachedToWindow();
  }

  @Override
  protected void onDetachedFromWindow() {
    delegate.onDetachedFromWindow();
    super.onDetachedFromWindow();
  }

  @Override
  public AccessibilityNodeProvider getAccessibilityNodeProvider() {
    return delegate.getAccessibilityNodeProvider();
  }

  @Override
  public boolean dispatchHoverEvent(MotionEvent event) {
    Boolean taken = delegate.dispatchHoverEvent(event);
    return taken == null ? super.dispatchHoverEvent(event) : taken;
  }

  @Override
  public boolean dispatchKeyEvent(KeyEvent event) {
    return delegate.dispatchKeyEvent(event) || super.dispatchKeyEvent(event);
  }

  @Override
  public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
    return delegate.onCreateInputConnection(outAttrs);
  }

  @Override
  public void onProvideAutofillVirtualStructure(ViewStructure structure, int flags) {
    super.onProvideAutofillVirtualStructure(structure, flags);
    delegate.onProvideAutofillVirtualStructure(structure, flags);
  }

  @Override
  public void autofill(SparseArray<AutofillValue> values) {
    delegate.autofill(values);
  }

  @Override
  public WindowInsets onApplyWindowInsets(WindowInsets insets) {
    delegate.onApplyWindowInsets(insets);
    return super.onApplyWindowInsets(insets);
  }
}
