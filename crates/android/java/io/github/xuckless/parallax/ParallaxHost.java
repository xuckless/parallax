// Parallax's own. The listener methods' names and contracts are Flutter's ActivityPluginBinding's
// (PluginListeners.java, which has the code). How plugins use it: docs/plugins-android.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.content.Intent;

/**
 * An Activity that shows Parallax, as plugins need it: a {@link ParallaxActivity}, or someone else's
 * with {@link ParallaxView}s in it, which hands out no results and tells nobody it is destroyed. Get
 * it with {@link #of} from the Activity {@code with_activity} gives your Rust.
 */
public interface ParallaxHost {
  /** {@code activity}'s: itself when it is a ParallaxActivity. Main thread only. */
  static ParallaxHost of(Activity activity) {
    return activity instanceof ParallaxActivity
        ? (ParallaxActivity) activity
        : ParallaxHostFragment.of(activity);
  }

  Activity getActivity();

  /** Its result goes to the {@link ParallaxActivity.ActivityResultListener}s here. */
  void startActivityForResult(Intent intent, int requestCode);

  /** This Activity's alert dialogs: plugins show theirs here too, so one dialog is up at a time. */
  DialogModule dialogModule();

  PluginListeners listeners();

  /**
   * Adds a listener that is invoked whenever this Activity's {@code onActivityResult(...)} method
   * is invoked. Pick request codes your plugin alone uses.
   */
  default void addActivityResultListener(ParallaxActivity.ActivityResultListener listener) {
    listeners().onActivityResultListeners.add(listener);
  }

  /** Removes a listener that was added in {@link #addActivityResultListener}. */
  default void removeActivityResultListener(ParallaxActivity.ActivityResultListener listener) {
    listeners().onActivityResultListeners.remove(listener);
  }

  /** Adds a listener that is invoked when this Activity is destroyed. */
  default void addOnDestroyListener(ParallaxActivity.OnDestroyListener listener) {
    listeners().onDestroyListeners.add(listener);
  }

  /** Removes a listener that was added in {@link #addOnDestroyListener}. */
  default void removeOnDestroyListener(ParallaxActivity.OnDestroyListener listener) {
    listeners().onDestroyListeners.remove(listener);
  }
}
