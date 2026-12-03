// The native seam of NativeUi (as parallax-android's ShadowParallaxSurfaceView): Robolectric cannot
// load the Rust library, so each answer is recorded here as "<native> <token> <values>".
package io.github.xuckless.parallax.nativeui;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.robolectric.annotation.Implementation;
import org.robolectric.annotation.Implements;

@Implements(NativeUi.class)
public class ShadowNativeUi {
  /** Every answer since the last clear, in order. Static because the natives are. */
  public static final List<String> answers = new ArrayList<>();

  @Implementation
  protected static void nativeCancelled(long token) {
    answers.add("cancelled " + token);
  }

  @Implementation
  protected static void nativeFailed(long token, String reason) {
    answers.add("failed " + token + " " + reason);
  }

  @Implementation
  protected static void nativeIndex(long token, int index) {
    answers.add("index " + token + " " + index);
  }

  @Implementation
  protected static void nativeMenuItem(long token, String id) {
    answers.add("menu " + token + " " + id);
  }

  @Implementation
  protected static void nativeDate(long token, long millis) {
    answers.add("date " + token + " " + millis);
  }

  @Implementation
  protected static void nativeShared(long token, String target) {
    answers.add("shared " + token + " " + target);
  }

  @Implementation
  protected static void nativeFiles(long token, String[] paths, String[] names, String[] types) {
    answers.add(
        "files " + token + " " + Arrays.toString(names) + " " + Arrays.toString(types));
  }
}
