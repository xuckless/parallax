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
}
