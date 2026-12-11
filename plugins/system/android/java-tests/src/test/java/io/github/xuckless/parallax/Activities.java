// Test helper in parallax-android's package: a ParallaxActivity the plugin's tests can show UI in.
package io.github.xuckless.parallax;

import android.app.Activity;
import org.robolectric.Robolectric;

public final class Activities {
  private Activities() {}

  /**
   * A ParallaxActivity built without onCreate (that loads the Rust library) and given the
   * DialogModule onCreate would make.
   */
  public static ParallaxActivity parallaxActivity() {
    ParallaxActivity activity = Robolectric.buildActivity(ParallaxActivity.class).get();
    activity.dialogModule = new DialogModule((Activity) activity);
    return activity;
  }

  /** ParallaxActivity.onDestroy (protected), with its listeners; needs ShadowSurfaceNatives. */
  public static void destroy(ParallaxActivity activity) {
    activity.onDestroy();
  }
}
