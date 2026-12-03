// Ported from fluttercommunity/plus_plugins
// packages/share_plus/share_plus/android/src/main/kotlin/dev/fluttercommunity/plus/share/SharePlusPendingIntent.kt
// @ share_plus-v13.3.1 (53e5ecf38c8775af21c62c2932d07f88bad1a3b2). Copyright 2017, the Flutter project
// authors. BSD-3-Clause, see LICENSE-PLUS-PLUGINS.
//
// Parallax changes: Kotlin -> Java, package; the API 33 branch only for the typed getParcelableExtra
// (API 28 is Parallax's minimum, past LOLLIPOP_MR1). Its static result is OS-forced state: Android
// instantiates the receiver itself, so ShareModule reads what it saw from here. Declared in
// android/application.xml. Ledger: third_party/plus-plugins/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

/**
 * This helper class allows us to use FLAG_MUTABLE on the PendingIntent used in the Share class, as
 * it allows us to make the underlying Intent explicit, therefore avoiding any risks an implicit
 * mutable Intent may carry.
 *
 * <p>When the PendingIntent is sent, the system will instantiate this class and call `onReceive` on
 * it.
 */
public class SharePlusPendingIntent extends BroadcastReceiver {
  /** Static member to access the result of the system instantiated instance */
  static String result = "";

  /** Handler called after an action was chosen. Called only on success. */
  @Override
  @SuppressWarnings("deprecation")
  public void onReceive(Context context, Intent intent) {
    // Extract chosen ComponentName
    ComponentName chosenComponent;
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      // Only available from API level 33 onwards
      chosenComponent = intent.getParcelableExtra(Intent.EXTRA_CHOSEN_COMPONENT, ComponentName.class);
    } else {
      // Deprecated in API level 33
      chosenComponent = intent.getParcelableExtra(Intent.EXTRA_CHOSEN_COMPONENT);
    }

    // Unambiguously identify the chosen action
    if (chosenComponent != null) {
      result = chosenComponent.flattenToString();
    }
  }
}
