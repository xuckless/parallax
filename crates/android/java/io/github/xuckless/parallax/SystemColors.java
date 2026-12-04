// isDarkMode ported from facebook/react-native
// packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/common/UiModeUtils.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea), Kotlin to Java. Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
//
// The OS settings parallax-platform's system colours read besides colour resources (docs/system-colors.md).
package io.github.xuckless.parallax;

import android.app.UiModeManager;
import android.content.Context;
import android.content.res.Configuration;
import android.os.Build;

final class SystemColors {
  private SystemColors() {}

  /**
   * Determines whether the current UI mode is dark mode
   *
   * @param context The context to check the UI mode from
   * @return true if the current UI mode is dark mode, false otherwise
   */
  static boolean isDarkMode(Context context) {
    return (context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
        == Configuration.UI_MODE_NIGHT_YES;
  }

  /** Android 14's contrast level, -1 to 1; 0 (the default) before Android 14. Read by Rust. */
  static float contrast(Context context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      return 0f;
    }
    UiModeManager uiModeManager = context.getSystemService(UiModeManager.class);
    return uiModeManager == null ? 0f : uiModeManager.getContrast();
  }

  /**
   * Runs {@code changed} (on the main thread) each time the contrast level changes: it is not a configuration
   * change, so the manifest's uiMode handling never hears it. As AndroidX's UiModeManagerCompat, which also
   * registers {@code UiModeManager.addContrastChangeListener} with the context's main executor (API 34). Returns
   * the handle for {@link #unwatchContrast}, or null where the OS has no such setting.
   */
  static Object watchContrast(Context context, Runnable changed) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      return null;
    }
    return Contrast34.watch(context, changed);
  }

  /** Removes what {@link #watchContrast} returned; null is nothing to remove. */
  static void unwatchContrast(Context context, Object watch) {
    if (watch == null || Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      return;
    }
    Contrast34.unwatch(context, watch);
  }

  /**
   * Every reference to an API 34 class lives here, so ART loads these classes only on Android 14+: an
   * {@code instanceof} or a lambda of that type in the outer class would resolve it on older versions and throw
   * NoClassDefFoundError.
   */
  private static final class Contrast34 {
    static Object watch(Context context, Runnable changed) {
      UiModeManager uiModeManager = context.getSystemService(UiModeManager.class);
      if (uiModeManager == null) {
        return null;
      }
      UiModeManager.ContrastChangeListener listener = contrast -> changed.run();
      uiModeManager.addContrastChangeListener(context.getMainExecutor(), listener);
      return listener;
    }

    static void unwatch(Context context, Object watch) {
      UiModeManager uiModeManager = context.getSystemService(UiModeManager.class);
      if (watch instanceof UiModeManager.ContrastChangeListener && uiModeManager != null) {
        uiModeManager.removeContrastChangeListener((UiModeManager.ContrastChangeListener) watch);
      }
    }
  }
}
