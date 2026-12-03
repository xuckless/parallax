// Parallax's own rows for the glue and the ports with no upstream Android tests (react-native-menu's
// MenuView, react-native-image-picker): what each answers Rust through NativeUi's natives.
package io.github.xuckless.parallax.nativeui;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;
import static org.robolectric.Shadows.shadowOf;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.DialogInterface;
import android.content.Intent;
import android.net.Uri;
import android.provider.MediaStore;
import android.view.Menu;
import android.view.MenuItem;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ListView;
import android.widget.PopupMenu;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import io.github.xuckless.parallax.Activities;
import io.github.xuckless.parallax.ParallaxActivity;
import io.github.xuckless.parallax.ShadowSurfaceNatives;
import java.io.File;
import java.io.IOException;
import java.util.List;
import org.json.JSONArray;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowDialog;
import org.robolectric.shadows.ShadowLooper;
import org.robolectric.shadows.ShadowPopupMenu;
import org.robolectric.util.ReflectionHelpers;

@RunWith(AndroidJUnit4.class)
@Config(shadows = {ShadowNativeUi.class, ShadowSurfaceNatives.class})
public class NativeUiTest {
  private ParallaxActivity activity;

  @Before
  public void setUp() {
    activity = Activities.parallaxActivity();
    ShadowNativeUi.answers.clear();
  }

  // ---- The action sheet: the Activity's list dialog ----

  /** Photo: Save, Delete, Cancel (the example's sheet): rows 0 and 1, Cancel the negative button. */
  private AlertDialog sheet(long token) {
    assertTrue(
        NativeUi.actionSheet(
            activity, token, "Photo", new String[] {"Save", "Delete"}, new int[] {0, 1}, "Cancel", 2));
    return (AlertDialog) ShadowDialog.getLatestDialog();
  }

  @Test
  public void actionSheetRowAnswersItsIndex() {
    AlertDialog dialog = sheet(1);
    ListView list = dialog.getListView();
    shadowOf(list).performItemClick(1);
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("index 1 1"), ShadowNativeUi.answers);
  }

  @Test
  public void actionSheetCancelButtonAnswersTheCancelIndex() {
    AlertDialog dialog = sheet(2);
    dialog.getButton(DialogInterface.BUTTON_NEGATIVE).performClick();
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("index 2 2"), ShadowNativeUi.answers);
  }

  @Test
  public void actionSheetBackAnswersTheCancelIndex() {
    AlertDialog dialog = sheet(3);
    dialog.cancel();
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("index 3 2"), ShadowNativeUi.answers);
  }

  @Test
  public void actionSheetWithoutCancelIsCancelledByBack() {
    NativeUi.actionSheet(activity, 4, null, new String[] {"A"}, new int[] {0}, null, -1);
    ShadowDialog.getLatestDialog().cancel();
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("cancelled 4"), ShadowNativeUi.answers);
  }

  // ---- The popup menu: MenuView on a 1x1 anchor ----

  private static final String ACTIONS =
      "[{\"id\":\"copy\",\"title\":\"Copy\",\"attributes\":{\"disabled\":false,\"destructive\":false}},"
          + "{\"id\":\"wrap\",\"title\":\"Word wrap\",\"state\":\"on\"},"
          + "{\"id\":\"off\",\"title\":\"Off\",\"attributes\":{\"disabled\":true}},"
          + "{\"separator\":true},"
          + "{\"id\":\"delete\",\"title\":\"Delete\",\"attributes\":{\"destructive\":true}},"
          + "{\"title\":\"Share\",\"subactions\":[{\"id\":\"mail\",\"title\":\"Mail\"}]}]";

  @Test
  public void menuViewBuildsReactNativeMenusActions() throws Exception {
    MenuView view = new MenuView(activity, new JSONArray(ACTIONS), null);
    view.show();
    Menu menu = view.mPopupMenu.getMenu();

    assertEquals(5, menu.size());
    assertEquals("Copy", menu.getItem(0).getTitle().toString());
    assertTrue(menu.getItem(1).isCheckable());
    assertTrue(menu.getItem(1).isChecked());
    assertFalse(menu.getItem(2).isEnabled());
    // The separator starts the next group: Delete and Share sit in it.
    assertEquals(menu.getItem(0).getGroupId(), menu.getItem(2).getGroupId());
    assertEquals(menu.getItem(0).getGroupId() + 1, menu.getItem(3).getGroupId());
    MenuItem share = menu.getItem(4);
    assertTrue(share.hasSubMenu());
    assertEquals("Mail", share.getSubMenu().getItem(0).getTitle().toString());
  }

  /** A layout pass over the Activity's views, which Robolectric skips for an Activity not shown. */
  private void layOut() {
    View root = activity.getWindow().getDecorView();
    root.measure(
        View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY),
        View.MeasureSpec.makeMeasureSpec(1920, View.MeasureSpec.EXACTLY));
    root.layout(0, 0, 1080, 1920);
  }

  private ViewGroup content() {
    return activity.findViewById(android.R.id.content);
  }

  @Test
  public void popupMenuChoiceAnswersItsId() throws Exception {
    assertTrue(NativeUi.popupMenu(activity, 5, 10f, 20f, ACTIONS));
    layOut();
    PopupMenu popup = ShadowPopupMenu.getLatestPopupMenu();
    MenuItem delete = popup.getMenu().getItem(3);
    // A tap on the row: the framework's MenuItemImpl.invoke runs the item's own click listener.
    ReflectionHelpers.callInstanceMethod(delete, "invoke");
    popup.dismiss();
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("menu 5 delete"), ShadowNativeUi.answers);
  }

  @Test
  public void popupMenuDismissedIsCancelledAndItsAnchorGoes() throws Exception {
    NativeUi.popupMenu(activity, 6, 0f, 0f, ACTIONS);
    layOut();
    int withAnchor = content().getChildCount();
    ShadowPopupMenu.getLatestPopupMenu().dismiss();
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("cancelled 6"), ShadowNativeUi.answers);
    assertEquals(withAnchor - 1, content().getChildCount());
  }

  // Correctness review nit: the menu showed before its anchor was laid out, so PopupMenu placed it
  // by a view with no position yet.
  @Test
  public void popupMenuShowsAfterItsAnchorIsLaidOut() throws Exception {
    NativeUi.popupMenu(activity, 7, 10f, 20f, ACTIONS);
    assertNull("not before layout", ShadowPopupMenu.getLatestPopupMenu());

    layOut();

    assertTrue(ShadowPopupMenu.getLatestPopupMenu() != null);
  }

  // Correctness review S2: a menu with no row to show (empty, separators or hidden rows only)
  // showed nothing yet was never answered.
  @Test
  public void popupMenuWithNoRowIsCancelled() throws Exception {
    String[] menus = {
      "[]", "[{\"separator\":true}]", "[{\"id\":\"a\",\"title\":\"A\",\"attributes\":{\"hidden\":true}}]"
    };
    for (int token = 0; token < menus.length; token++) {
      assertTrue(menus[token], NativeUi.popupMenu(activity, token, 0f, 0f, menus[token]));
    }
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("cancelled 0", "cancelled 1", "cancelled 2"), ShadowNativeUi.answers);
  }

  // Correctness review S13: the other entry points refuse a finishing Activity.
  @Test
  public void popupMenuRefusesAFinishingActivity() throws Exception {
    activity.finish();

    assertFalse(NativeUi.popupMenu(activity, 8, 0f, 0f, ACTIONS));
  }

  // Correctness review S13: the Activity destroyed with the menu open dismisses it, which removes
  // the anchor once and answers cancelled (the listener removed the anchor, whose detach dismissed
  // the menu, whose close removed it again).
  @Test
  public void popupMenuOpenWhenTheActivityGoesIsCancelled() throws Exception {
    int before = content().getChildCount();
    NativeUi.popupMenu(activity, 9, 0f, 0f, ACTIONS);
    layOut();

    Activities.destroy(activity);
    ShadowLooper.idleMainLooper();

    assertEquals(List.of("cancelled 9"), ShadowNativeUi.answers);
    assertEquals(before, content().getChildCount());
  }

  // Lead B3: the Activity destroyed before the anchor was laid out still answers.
  @Test
  public void popupMenuNeverLaidOutIsCancelledWhenTheActivityGoes() throws Exception {
    int before = content().getChildCount();
    NativeUi.popupMenu(activity, 10, 0f, 0f, ACTIONS);

    Activities.destroy(activity);

    assertEquals(List.of("cancelled 10"), ShadowNativeUi.answers);
    assertEquals(before, content().getChildCount());
  }

  // ---- The photo picker: image-picker's launchImageLibrary over androidx's contracts ----

  @Test
  public void pickVisualMediaIsThePhotoPickerOnNewAndroid() {
    NativeUi.pickImages(activity, 9, "photo", 1);
    Intent intent = shadowOf(activity).getNextStartedActivityForResult().intent;

    assertEquals(MediaStore.ACTION_PICK_IMAGES, intent.getAction());
    assertEquals("image/*", intent.getType());
  }

  @Test
  @Config(sdk = 28)
  public void pickVisualMediaIsOpenDocumentOnApi28() {
    NativeUi.pickImages(activity, 9, "mixed", 0);
    Intent intent = shadowOf(activity).getNextStartedActivityForResult().intent;

    assertEquals(Intent.ACTION_OPEN_DOCUMENT, intent.getAction());
    assertEquals("*/*", intent.getType());
    assertTrue(intent.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false));
  }

  @Test
  public void photoPickerBackIsCancelled() {
    NativeUi.pickImages(activity, 10, "photo", 1);
    Intent intent = shadowOf(activity).getNextStartedActivityForResult().intent;
    shadowOf(activity).receiveResult(intent, Activity.RESULT_CANCELED, null);

    assertEquals(List.of("cancelled 10"), ShadowNativeUi.answers);
  }

  @Test
  public void collectUrisFromDataReadsClipDataThenData() {
    Intent single = new Intent().setData(Uri.parse("content://a/1"));
    assertEquals(List.of(Uri.parse("content://a/1")), ImagePickerModule.collectUrisFromData(single));

    Intent several = new Intent();
    ClipData clip = ClipData.newRawUri(null, Uri.parse("content://a/1"));
    clip.addItem(new ClipData.Item(Uri.parse("content://a/2")));
    several.setClipData(clip);
    assertEquals(
        List.of(Uri.parse("content://a/1"), Uri.parse("content://a/2")),
        ImagePickerModule.collectUrisFromData(several));
  }

  // Correctness review nit: a copy that cannot read its source failed silently, so the pick
  // answered an empty file as the asset.
  @Test
  public void copyUriFailsInsteadOfAShortCopy() {
    Uri missing = Uri.fromFile(new File(activity.getCacheDir(), "missing.jpg"));
    Uri copy = Uri.fromFile(new File(activity.getCacheDir(), "copy.jpg"));

    assertThrows(
        IOException.class,
        () -> ImagePickerModule.copyUri(missing, copy, activity.getContentResolver()));
  }

  // Correctness review nit: a null display name failed the whole pick (a NullPointerException in
  // the extension and type lookups); it falls back to the URI's last segment.
  @Test
  public void nullDisplayNameIsTheLastSegment() {
    Robolectric.setupContentProvider(NamelessProvider.class, NamelessProvider.AUTHORITY);
    Uri uri = Uri.parse("content://" + NamelessProvider.AUTHORITY + "/media/photo.png");

    assertEquals("photo.png", ImagePickerModule.getFileName(uri, activity));
    assertEquals("png", ImagePickerModule.getMimeTypeForContent(uri, activity));
  }

  @Test
  public void fileTypeFromMimeRows() {
    // (MIME type, extension): image-picker's own cases, then MimeTypeMap's.
    String[][] rows = {{null, "jpg"}, {"image/jpeg", "jpg"}, {"image/png", "png"}, {"image/gif", "gif"}};
    for (String[] row : rows) {
      assertEquals(row[0], row[1], ImagePickerModule.getFileTypeFromMime(row[0]));
    }
  }
}
