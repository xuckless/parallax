// Parallax's own rows for the ported ColorPropConverter.resolveResourcePath and UiModeUtils.isDarkMode (React Native
// has no test for either at v0.88.1). Ledger: third_party/react-native/PORTED.md.
package io.github.xuckless.parallax;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.graphics.Color;
import android.view.ContextThemeWrapper;
import androidx.test.core.app.ApplicationProvider;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import org.junit.Test;
import org.robolectric.Shadows;
import org.robolectric.shadows.ShadowLooper;
import org.robolectric.shadows.ShadowUIModeManager;
import android.app.UiModeManager;
import org.junit.runner.RunWith;
import org.robolectric.annotation.Config;

@RunWith(AndroidJUnit4.class)
public class SystemColorsTest {
  private static Context themed() {
    return new ContextThemeWrapper(
        ApplicationProvider.getApplicationContext(), android.R.style.Theme_DeviceDefault_Light);
  }

  @Test
  public void resolveResourcePath_rows() {
    Context context = themed();
    // (row name, path, expected ARGB or null)
    Object[][] rows = {
      {"android colour resource", "@android:color/black", Color.BLACK},
      {"another android colour", "@android:color/white", Color.WHITE},
      {"unknown resource", "@android:color/not_a_colour", null},
      {"resource without a type", "@android:black", null},
      {"resource without a name", "@android:color/", null},
      {"no prefix", "android:color/black", null},
      {"empty", "", null},
      {"null", null, null},
      {"unknown theme attribute", "?attr/notAnAttribute", null},
    };
    for (Object[] row : rows) {
      assertEquals(
          (String) row[0], row[2], ColorPropConverter.resolveResourcePath(context, (String) row[1]));
    }
  }

  @Test
  public void resolveResourcePath_themeAttributeFromAndroid() {
    // `?attr/x` falls back to the android package when the app has no such attribute.
    Integer app = ColorPropConverter.resolveResourcePath(themed(), "?attr/colorBackground");
    Integer android = ColorPropConverter.resolveResourcePath(themed(), "?android:attr/colorBackground");
    assertNotNull(android);
    assertEquals(android, app);
  }

  @Test
  public void isDarkMode_light() {
    assertFalse(SystemColors.isDarkMode(ApplicationProvider.getApplicationContext()));
  }

  @Test
  @Config(qualifiers = "night")
  public void isDarkMode_night() {
    assertTrue(SystemColors.isDarkMode(ApplicationProvider.getApplicationContext()));
  }

  @Test
  @Config(sdk = 33)
  public void contrast_beforeAndroid14_isDefault() {
    assertEquals(0f, SystemColors.contrast(ApplicationProvider.getApplicationContext()), 0f);
  }

  @Test
  public void contrast_android14_isTheUiModeManagers() {
    // Robolectric's UiModeManager reports the default level.
    assertEquals(0f, SystemColors.contrast(ApplicationProvider.getApplicationContext()), 0f);
  }

  @Test
  public void watchContrast_rows() {
    Context context = ApplicationProvider.getApplicationContext();
    ShadowUIModeManager shadow = Shadows.shadowOf(context.getSystemService(UiModeManager.class));
    int[] heard = {0};
    Object watch = SystemColors.watchContrast(context, () -> heard[0]++);
    assertNotNull("a listener is registered on Android 14", watch);
    shadow.setContrast(1f);
    ShadowLooper.idleMainLooper();
    assertEquals("a change is heard once, on the main thread", 1, heard[0]);
    SystemColors.unwatchContrast(context, watch);
    shadow.setContrast(0f);
    ShadowLooper.idleMainLooper();
    assertEquals("a removed listener hears nothing", 1, heard[0]);
  }

  /** C2: the watch and its removal never touch an API 34 class below Android 14 (a detach crashed there). */
  @Test
  @Config(sdk = {28, 33})
  public void watchContrast_beforeAndroid14_isNothing() {
    Context context = ApplicationProvider.getApplicationContext();
    assertEquals(null, SystemColors.watchContrast(context, () -> {}));
    // (row name, handle): none, and a handle that is not ours.
    Object[][] rows = {{"no handle", null}, {"a foreign handle", new Object()}};
    for (Object[] row : rows) {
      SystemColors.unwatchContrast(context, row[1]);
    }
  }
}
