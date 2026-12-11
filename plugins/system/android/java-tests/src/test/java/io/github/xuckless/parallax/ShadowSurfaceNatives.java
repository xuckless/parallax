// Instruments parallax-android's ParallaxSurfaceView so its natives are Robolectric no-ops (the Rust
// library cannot load): ParallaxActivity.onDestroy reports to Rust through one.
package io.github.xuckless.parallax;

import org.robolectric.annotation.Implements;
import org.robolectric.shadows.ShadowSurfaceView;

@Implements(ParallaxSurfaceView.class)
public class ShadowSurfaceNatives extends ShadowSurfaceView {}
