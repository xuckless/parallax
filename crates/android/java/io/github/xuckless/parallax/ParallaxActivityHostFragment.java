// Parallax's own glue (not ported). The way in is androidx's
// lifecycle/lifecycle-runtime/src/androidMain/kotlin/androidx/lifecycle/ReportFragment.android.kt
// (injectIfNeededIn), read as reference: a framework fragment without a view, added by tag, hears
// the lifecycle of any Activity and gets the results of what it starts. What it does with them is
// FlutterFragment's, read as reference. How it fits together: docs/native-islands-android.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.app.Fragment;
import android.app.FragmentManager;
import android.content.Intent;
import android.os.Bundle;
import java.util.HashSet;
import java.util.Set;

/**
 * Someone else's Activity with {@link ParallaxNativeIslandView}s in it: their lifecycle, and the
 * dialogs, links, prompts and listeners a {@link ParallaxActivity} has itself. One per Activity.
 */
@SuppressWarnings("deprecation") // androidx's fragments need a FragmentActivity and androidx.
public final class ParallaxActivityHostFragment extends Fragment implements ParallaxActivityHost {
  private static final String TAG = "io.github.xuckless.parallax.HOST";

  // Read by Rust over JNI, under ParallaxActivity's names (crates/android/src/services.rs).
  DialogModule dialogModule;
  UrlLauncher urlLauncher;
  FilePicker filePicker;

  private final PluginListeners listeners = new PluginListeners();

  private final Set<ParallaxNativeIslandView> views = new HashSet<>();

  /** While it watches ({@link #watchAccessibility}). */
  private AccessibilityInfoModule accessibilityInfo;

  /** How far the Activity has come, as Flutter's AppLifecycleState counts it. */
  enum Stage {
    CREATED,
    STARTED,
    RESUMED
  }

  private Stage stage = Stage.CREATED;

  /** Android recreates it with its Activity. */
  public ParallaxActivityHostFragment() {}

  static ParallaxActivityHostFragment of(Activity activity) {
    FragmentManager manager = activity.getFragmentManager();
    Fragment there = manager.findFragmentByTag(TAG);
    if (there != null) {
      return (ParallaxActivityHostFragment) there;
    }
    ParallaxActivityHostFragment fragment = new ParallaxActivityHostFragment();
    // Allowing state loss: it has none, and an island may come after the Activity saved its own.
    manager.beginTransaction().add(fragment, TAG).commitAllowingStateLoss();
    manager.executePendingTransactions();
    return fragment;
  }

  void add(ParallaxNativeIslandView view) {
    views.add(view);
    view.follow(stage);
    watchAccessibility();
  }

  void remove(ParallaxNativeIslandView view) {
    views.remove(view);
    watchAccessibility();
  }

  @Override
  public void onCreate(Bundle savedInstanceState) {
    super.onCreate(savedInstanceState);
    dialogModule = new DialogModule(this);
    urlLauncher = new UrlLauncher(getActivity());
    filePicker = new FilePicker(this);
  }

  @Override
  public void onStart() {
    super.onStart();
    reach(Stage.STARTED);
  }

  @Override
  public void onResume() {
    super.onResume();
    reach(Stage.RESUMED);
  }

  @Override
  public void onPause() {
    reach(Stage.STARTED);
    super.onPause();
  }

  @Override
  public void onStop() {
    reach(Stage.CREATED);
    super.onStop();
  }

  @Override
  public void onDestroy() {
    // Plugins let go first, while the islands' windows still exist, as ParallaxActivity.onDestroy.
    listeners.onDestroy();
    for (ParallaxNativeIslandView view : new HashSet<>(views)) {
      view.closeIsland();
    }
    super.onDestroy();
  }

  @Override
  public void onTrimMemory(int level) {
    super.onTrimMemory(level);
    for (ParallaxNativeIslandView view : views) {
      view.trimMemory(level);
    }
  }

  @Override
  public void onActivityResult(int requestCode, int resultCode, Intent data) {
    if (!listeners.onActivityResult(requestCode, resultCode, data)) {
      super.onActivityResult(requestCode, resultCode, data);
    }
  }

  @Override
  public DialogModule dialogModule() {
    return dialogModule;
  }

  @Override
  public PluginListeners pluginListeners() {
    return listeners;
  }

  private void reach(Stage stage) {
    this.stage = stage;
    for (ParallaxNativeIslandView view : views) {
      view.follow(stage);
    }
    watchAccessibility();
  }

  // While resumed, as ParallaxActivity, and only with an island here: one loaded the library these
  // settings go to, which a recreated Activity's fragment comes back before.
  private void watchAccessibility() {
    boolean watch = stage == Stage.RESUMED && !views.isEmpty();
    if (watch == (accessibilityInfo != null)) {
      return;
    }
    if (watch) {
      accessibilityInfo = new AccessibilityInfoModule(getActivity().getContentResolver());
      accessibilityInfo.onHostResume();
    } else {
      accessibilityInfo.onHostPause();
      accessibilityInfo = null;
    }
  }
}
