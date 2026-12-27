// Parallax's own. The listener methods' names and contracts are Flutter's ActivityPluginBinding's
// (PluginListeners.java, which has the code). How plugins use it: docs/plugins-android.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.content.Intent;
import android.content.IntentSender;
import android.os.Bundle;

/**
 * An Activity that shows Parallax, as plugins need it: a {@link ParallaxActivity}, or someone else's
 * with {@link ParallaxNativeIslandView}s in it, which hands out no results and tells nobody it is
 * destroyed. Get it with {@link #of} from the Activity {@code with_activity} gives your Rust.
 */
public interface ParallaxActivityHost {
  /** {@code activity}'s: itself when it is a ParallaxActivity. Main thread only. */
  static ParallaxActivityHost of(Activity activity) {
    return activity instanceof ParallaxActivity
        ? (ParallaxActivity) activity
        : ParallaxActivityHostFragment.of(activity);
  }

  Activity getActivity();

  /** Its result goes to the {@link ParallaxActivity.ActivityResultListener}s here. */
  void startActivityForResult(Intent intent, int requestCode);

  /**
   * The same for an IntentSender, such as a Play services resolution's. Never the Activity's own
   * method: in someone else's Activity its result reaches no listener.
   */
  default void startIntentSenderForResult(IntentSender sender, int requestCode)
      throws IntentSender.SendIntentException {
    startIntentSenderForResult(sender, requestCode, null, 0, 0, 0, null);
  }

  /** Android's own, which an Activity and a Fragment both have. */
  void startIntentSenderForResult(
      IntentSender sender,
      int requestCode,
      Intent fillInIntent,
      int flagsMask,
      int flagsValues,
      int extraFlags,
      Bundle options)
      throws IntentSender.SendIntentException;

  /** This Activity's alert dialogs: plugins show theirs here too, so one dialog is up at a time. */
  DialogModule dialogModule();

  /**
   * What the app gave {@link #setRestorationData} before Android ended it, when this Activity is
   * brought back; null otherwise, and in someone else's Activity, which restores itself.
   */
  default String getRestorationData() {
    return null;
  }

  /** What Android keeps for this Activity if it ends the app in the background. */
  default void setRestorationData(String data) {}

  /** Parallax's own: plugins add and remove theirs below. */
  PluginListeners pluginListeners();

  /**
   * Adds a listener that is invoked whenever this Activity's {@code onActivityResult(...)} method
   * is invoked. Pick request codes your plugin alone uses.
   */
  default void addActivityResultListener(ParallaxActivity.ActivityResultListener listener) {
    pluginListeners().onActivityResultListeners.add(listener);
  }

  /** Removes a listener that was added in {@link #addActivityResultListener}. */
  default void removeActivityResultListener(ParallaxActivity.ActivityResultListener listener) {
    pluginListeners().onActivityResultListeners.remove(listener);
  }

  /** Adds a listener that is invoked when this Activity is destroyed. */
  default void addOnDestroyListener(ParallaxActivity.OnDestroyListener listener) {
    pluginListeners().onDestroyListeners.add(listener);
  }

  /** Removes a listener that was added in {@link #addOnDestroyListener}. */
  default void removeOnDestroyListener(ParallaxActivity.OnDestroyListener listener) {
    pluginListeners().onDestroyListeners.remove(listener);
  }
}
