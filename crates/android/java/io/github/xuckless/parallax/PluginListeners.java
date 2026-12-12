// Ported from flutter/flutter
// engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/FlutterEngineConnectionRegistry.java
// (FlutterEngineActivityPluginBinding: addActivityResultListener, removeActivityResultListener,
// onActivityResult) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Parallax changes: the binding
// belongs to a ParallaxActivityHost (no engine to attach to); OnDestroyListener stands in for
// ActivityAware.onDetachedFromActivity. Dropped: the other listener kinds (permissions, new intent,
// user leave hint, focus, save state), the binding's lifecycle reference, TraceSection. Ledger:
// third_party/flutter/PORTED.md. How plugins use it: docs/plugins.md.
package io.github.xuckless.parallax;

import android.content.Intent;
import io.github.xuckless.parallax.ParallaxActivity.ActivityResultListener;
import io.github.xuckless.parallax.ParallaxActivity.OnDestroyListener;
import java.util.HashSet;
import java.util.Set;

/** What plugins hear of one Activity: {@link ParallaxActivityHost}'s listeners. */
final class PluginListeners {
  final Set<ActivityResultListener> onActivityResultListeners = new HashSet<>();
  final Set<OnDestroyListener> onDestroyListeners = new HashSet<>();

  PluginListeners() {}

  /**
   * Invoked by the activity's {@code onActivityResult(...)}: every listener has its {@code
   * onActivityResult(...)} method invoked. A copy is walked, so a listener may remove itself.
   */
  boolean onActivityResult(int requestCode, int resultCode, Intent data) {
    boolean didConsumeResult = false;
    for (ActivityResultListener listener : new HashSet<>(onActivityResultListeners)) {
      didConsumeResult = listener.onActivityResult(requestCode, resultCode, data) || didConsumeResult;
    }
    return didConsumeResult;
  }

  void onDestroy() {
    for (OnDestroyListener listener : new HashSet<>(onDestroyListeners)) {
      listener.onDestroy();
    }
  }
}
