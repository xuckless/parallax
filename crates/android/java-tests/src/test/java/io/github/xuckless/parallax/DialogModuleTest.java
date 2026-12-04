// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/test/java/com/facebook/react/modules/dialog/DialogModuleTest.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea). Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
//
// Parallax changes: Kotlin -> Java, package; the module hosts a platform AlertDialog on a plain
// Activity (no FragmentActivity, no AppCompat theme), so the dialog is read with
// ShadowAlertDialog.getLatestAlertDialog() instead of the fragment; options are a Bundle instead
// of a JavaOnlyMap. testCallbackPositive/Negative/Neutral become one table (testCallbackButtons).
// Dropped: testNonAppCompatActivityTheme (one theme path left) and the error callback checks (no
// error callback). Parallax's own rows, marked: the list of items, showAlertForNative reaching
// the native seam, and the Activity's destruction dismissing the dialog. Ledger:
// third_party/react-native/PORTED.md.
package io.github.xuckless.parallax;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.verify;
import static org.robolectric.Shadows.shadowOf;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.os.Bundle;
import android.os.Looper;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.android.controller.ActivityController;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowAlertDialog;

@RunWith(AndroidJUnit4.class)
@Config(shadows = ShadowParallaxSurfaceView.class)
public class DialogModuleTest {

  private ActivityController<Activity> activityController;
  private DialogModule dialogModule;

  static class SimpleCallback implements DialogModule.Callback {
    Object[] args;
    int calls;

    @Override
    public void invoke(Object... args) {
      calls++;
      this.args = args;
    }
  }

  @Before
  public void setUp() {
    activityController = Robolectric.buildActivity(Activity.class);
    dialogModule = new DialogModule(activityController.create().start().resume().get());
  }

  @After
  public void tearDown() {
    activityController.pause().stop().destroy();
  }

  private static AlertDialog latestDialog() {
    shadowOf(Looper.getMainLooper()).idle();
    AlertDialog dialog = ShadowAlertDialog.getLatestAlertDialog();
    assertNotNull("Dialog was not displayed", dialog);
    return dialog;
  }

  @Test
  public void testAllOptions() {
    Bundle options = new Bundle();
    options.putString("title", "Title");
    options.putString("message", "Message");
    options.putString("buttonPositive", "OK");
    options.putString("buttonNegative", "Cancel");
    options.putString("buttonNeutral", "Later");
    options.putBoolean("cancelable", false);

    dialogModule.showAlert(options, new SimpleCallback());
    AlertDialog dialog = latestDialog();

    assertFalse(shadowOf(dialog).isCancelable());
    assertEquals("OK", dialog.getButton(DialogInterface.BUTTON_POSITIVE).getText().toString());
    assertEquals(
        "Cancel", dialog.getButton(DialogInterface.BUTTON_NEGATIVE).getText().toString());
    assertEquals("Later", dialog.getButton(DialogInterface.BUTTON_NEUTRAL).getText().toString());
  }

  // testCallbackPositive, testCallbackNegative, testCallbackNeutral: one row each.
  @Test
  public void testCallbackButtons() {
    // {option key, label, button}
    Object[][] rows = {
      {"buttonPositive", "OK", DialogInterface.BUTTON_POSITIVE},
      {"buttonNegative", "Cancel", DialogInterface.BUTTON_NEGATIVE},
      {"buttonNeutral", "Later", DialogInterface.BUTTON_NEUTRAL},
    };
    for (Object[] row : rows) {
      Bundle options = new Bundle();
      options.putString((String) row[0], (String) row[1]);

      SimpleCallback actionCallback = new SimpleCallback();
      dialogModule.showAlert(options, actionCallback);
      AlertDialog dialog = latestDialog();
      dialog.getButton((int) row[2]).performClick();
      shadowOf(Looper.getMainLooper()).idle();

      String name = (String) row[0];
      assertEquals(name, 1, actionCallback.calls);
      assertEquals(name, DialogModule.ACTION_BUTTON_CLICKED, actionCallback.args[0]);
      assertEquals(name, row[2], actionCallback.args[1]);
    }
  }

  @Test
  public void testCallbackDismiss() {
    SimpleCallback actionCallback = new SimpleCallback();
    dialogModule.showAlert(new Bundle(), actionCallback);
    latestDialog().dismiss();
    shadowOf(Looper.getMainLooper()).idle();

    assertEquals(1, actionCallback.calls);
    assertEquals(DialogModule.ACTION_DISMISSED, actionCallback.args[0]);
  }

  // Parallax's own: more than three answers are a list; a tap reports the item's index once.
  @Test
  public void itemsReportTheirIndex() {
    Bundle options = new Bundle();
    options.putString("title", "Pick");
    options.putCharSequenceArray("items", new CharSequence[] {"A", "B", "C", "D"});

    SimpleCallback actionCallback = new SimpleCallback();
    dialogModule.showAlert(options, actionCallback);
    AlertDialog dialog = latestDialog();
    assertEquals(4, dialog.getListView().getAdapter().getCount());
    shadowOf(dialog).clickOnItem(2);
    shadowOf(Looper.getMainLooper()).idle();

    assertEquals(1, actionCallback.calls);
    assertArrayEquals(new Object[] {DialogModule.ACTION_BUTTON_CLICKED, 2}, actionCallback.args);
  }

  // Parallax's own: GPUI's prompt reaches Rust's nativeDialogResult with its token; a second
  // alert dismisses the first, which reports `dismissed` once.
  @Test
  public void showAlertForNativeAnswersRust() {
    ShadowParallaxSurfaceView.services = mock(ShadowParallaxSurfaceView.Services.class);

    assertTrue(
        dialogModule.showAlertForNative(7, "Title", null, "OK", "Cancel", null, null, true));
    AlertDialog first = latestDialog();
    assertTrue(shadowOf(first).isCancelable());
    assertTrue(dialogModule.showAlertForNative(8, "Again", "Detail", "OK", null, null, null, false));
    AlertDialog second = latestDialog();
    second.getButton(DialogInterface.BUTTON_POSITIVE).performClick();
    shadowOf(Looper.getMainLooper()).idle();

    verify(ShadowParallaxSurfaceView.services).dialogResult(7, DialogModule.ACTION_DISMISSED, 0);
    verify(ShadowParallaxSurfaceView.services)
        .dialogResult(8, DialogModule.ACTION_BUTTON_CLICKED, DialogInterface.BUTTON_POSITIVE);
  }

  // Parallax's own: the Activity going dismisses the dialog (no leaked window), reported once.
  @Test
  public void onDestroyDismisses() {
    SimpleCallback actionCallback = new SimpleCallback();
    dialogModule.showAlert(new Bundle(), actionCallback);
    AlertDialog dialog = latestDialog();
    dialogModule.onDestroy();
    shadowOf(Looper.getMainLooper()).idle();

    assertFalse(dialog.isShowing());
    assertEquals(1, actionCallback.calls);
    assertEquals(DialogModule.ACTION_DISMISSED, actionCallback.args[0]);
  }
}
