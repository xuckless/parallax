// Parallax's own: the launch extras (`am start --es look liquid27 --es appearance dark`) become the app's
// `--look` / `--appearance` arguments (docs/presets-checks.md). One row per intent.
package io.github.xuckless.parallax;

import static org.junit.Assert.assertArrayEquals;

import android.content.Intent;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import org.junit.Test;
import org.junit.runner.RunWith;

@RunWith(AndroidJUnit4.class)
public class LaunchArgsTest {
  // {look extra or null, appearance extra or null, expected arguments}
  private static final Object[][] ROWS = {
    {null, null, new String[] {}},
    {"liquid27", null, new String[] {"--look", "liquid27"}},
    {null, "dark", new String[] {"--appearance", "dark"}},
    {"matter", "dark", new String[] {"--look", "matter", "--appearance", "dark"}},
  };

  @Test
  public void extrasBecomeArguments() {
    for (Object[] row : ROWS) {
      Intent intent = new Intent();
      if (row[0] != null) intent.putExtra("look", (String) row[0]);
      if (row[1] != null) intent.putExtra("appearance", (String) row[1]);
      assertArrayEquals(row[0] + "/" + row[1], (String[]) row[2], ParallaxActivity.launchArgs(intent));
    }
  }

  @Test
  public void noIntentGivesNoArguments() {
    assertArrayEquals(new String[] {}, ParallaxActivity.launchArgs(null));
  }
}
