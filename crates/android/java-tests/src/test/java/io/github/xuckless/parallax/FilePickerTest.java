// Parallax's own tests of FilePicker (ported from Tauri's DialogPlugin and Expo's
// DocumentPickerModule, which ship no Android tests): the filters, the intents, one prompt at a
// time, and what reaches Rust's nativePathsResult. See docs/android-tests.md.
package io.github.xuckless.parallax;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.ArgumentMatchers.isNull;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.verify;
import static org.robolectric.Shadows.shadowOf;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.os.FileObserver;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.mockito.ArgumentCaptor;
import org.robolectric.Robolectric;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowActivity;
import org.robolectric.shadows.ShadowMimeTypeMap;

@RunWith(AndroidJUnit4.class)
@Config(shadows = ShadowParallaxSurfaceView.class)
public class FilePickerTest {
  private ParallaxActivity activity;
  private FilePicker picker;

  @Before
  public void setUp() {
    ShadowParallaxSurfaceView.services = mock(ShadowParallaxSurfaceView.Services.class);
    ShadowMimeTypeMap mimeTypes = shadowOf(android.webkit.MimeTypeMap.getSingleton());
    mimeTypes.addExtensionMimeTypeMapping("png", "image/png");
    mimeTypes.addExtensionMimeTypeMapping("txt", "text/plain");
    activity = Robolectric.buildActivity(ParallaxActivity.class).get();
    picker = new FilePicker(activity);
  }

  @Test
  public void parseFiltersOptionTable() {
    // {row name, filters, MIME types}
    Object[][] rows = {
      {"none: none", new String[] {}, new String[] {}},
      {"extension: its type", new String[] {"png"}, new String[] {"image/png"}},
      {"MIME type: as is", new String[] {"image/*"}, new String[] {"image/*"}},
      {"text/csv: Android's name", new String[] {"text/csv"}, new String[] {"text/comma-separated-values"}},
      {"unknown extension: dropped", new String[] {"zzz"}, new String[] {}},
      {"repeats: once", new String[] {"image/png", "png", "txt"}, new String[] {"image/png", "text/plain"}},
    };
    for (Object[] row : rows) {
      assertArrayEquals(
          (String) row[0], (String[]) row[2], FilePicker.parseFiltersOption((String[]) row[1]));
    }
  }

  @Test
  public void openIntentTable() {
    // {row name, filters, type, EXTRA_MIME_TYPES (null: none)}
    Object[][] rows = {
      {"no filter: any file", new String[] {}, "*/*", null},
      {"one type: as the type", new String[] {"png"}, "image/png", null},
      {"two types: any, narrowed", new String[] {"png", "txt"}, "*/*", new String[] {"image/png", "text/plain"}},
    };
    int token = 0;
    for (Object[] row : rows) {
      String name = (String) row[0];
      assertTrue(name, picker.showFilePicker(token, true, (String[]) row[1]));
      ShadowActivity.IntentForResult started = shadowOf(activity).getNextStartedActivityForResult();
      assertEquals(name, FilePicker.OPEN_DOCUMENT_CODE, started.requestCode);
      assertEquals(name, Intent.ACTION_OPEN_DOCUMENT, started.intent.getAction());
      assertEquals(name, row[2], started.intent.getType());
      assertTrue(name, started.intent.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false));
      assertArrayEquals(name, (String[]) row[3], started.intent.getStringArrayExtra(Intent.EXTRA_MIME_TYPES));
      activity.onActivityResult(FilePicker.OPEN_DOCUMENT_CODE, Activity.RESULT_CANCELED, null);
      verify(ShadowParallaxSurfaceView.services).pathsResult(token, null, null);
      token++;
    }
  }

  @Test
  public void oneAtATime() {
    assertTrue(picker.showFilePicker(1, false, new String[] {}));
    assertFalse("busy", picker.showSaveDialog(2, "a.txt", new String[] {}));
    // Another request code is not ours: the prompt stays open.
    activity.onActivityResult(99, Activity.RESULT_CANCELED, null);
    assertFalse("still busy", picker.showFilePicker(3, false, new String[] {}));
    picker.onDestroy();
    verify(ShadowParallaxSurfaceView.services).pathsResult(1, null, null);
    assertTrue("free again", picker.showFilePicker(4, false, new String[] {}));
  }

  // Correctness review S6: no picker on the device (TV, Wear, kiosk builds) throws to Rust, which
  // answers the prompt with that error; the next prompt must not be busy.
  @Test
  public void noPickerLeavesNoPromptOpen() {
    shadowOf(RuntimeEnvironment.getApplication()).checkActivities(true);
    assertThrows(
        ActivityNotFoundException.class, () -> picker.showFilePicker(8, false, new String[] {}));
    assertThrows(
        ActivityNotFoundException.class, () -> picker.showSaveDialog(9, "a.txt", new String[] {}));
    shadowOf(RuntimeEnvironment.getApplication()).checkActivities(false);
    assertTrue("not busy", picker.showFilePicker(10, false, new String[] {}));
  }

  @Test
  public void pickCopiesToTheCache() throws Exception {
    File document = new File(activity.getCacheDir(), "picked.txt");
    Files.write(document.toPath(), "hello".getBytes(StandardCharsets.UTF_8));
    picker.showFilePicker(5, false, new String[] {});

    activity.onActivityResult(
        FilePicker.OPEN_DOCUMENT_CODE, Activity.RESULT_OK, new Intent().setData(Uri.fromFile(document)));

    ArgumentCaptor<String[]> paths = ArgumentCaptor.forClass(String[].class);
    verify(ShadowParallaxSurfaceView.services).pathsResult(eq(5), paths.capture(), isNull());
    File copy = new File(paths.getValue()[0]);
    assertEquals("picked.txt", copy.getName());
    assertTrue(copy.getParentFile().getParent().endsWith("DocumentPicker"));
    assertEquals("hello", new String(Files.readAllBytes(copy.toPath()), StandardCharsets.UTF_8));
  }

  @Test
  public void saveReturnsAnEmptyCacheFile() {
    assertTrue(picker.showSaveDialog(6, "out.txt", new String[] {"txt"}));
    Intent started = shadowOf(activity).getNextStartedActivityForResult().intent;
    assertEquals(Intent.ACTION_CREATE_DOCUMENT, started.getAction());
    assertEquals("out.txt", started.getStringExtra(Intent.EXTRA_TITLE));
    assertEquals("text/plain", started.getType());
    File document = new File(activity.getCacheDir(), "chosen.txt");

    activity.onActivityResult(
        FilePicker.CREATE_DOCUMENT_CODE, Activity.RESULT_OK, new Intent().setData(Uri.fromFile(document)));

    ArgumentCaptor<String[]> paths = ArgumentCaptor.forClass(String[].class);
    verify(ShadowParallaxSurfaceView.services).pathsResult(eq(6), paths.capture(), isNull());
    File target = new File(paths.getValue()[0]);
    assertEquals("chosen.txt", target.getName());
    assertTrue(target.exists());
    assertEquals(0, target.length());
    picker.onDestroy();
  }

  /** Runs a save prompt answered with {@code document}; returns the cache path Rust gets. */
  private String save(int token, File document) {
    picker.showSaveDialog(token, document.getName(), new String[] {});
    activity.onActivityResult(
        FilePicker.CREATE_DOCUMENT_CODE, Activity.RESULT_OK, new Intent().setData(Uri.fromFile(document)));
    ArgumentCaptor<String[]> paths = ArgumentCaptor.forClass(String[].class);
    verify(ShadowParallaxSurfaceView.services).pathsResult(eq(token), paths.capture(), isNull());
    return paths.getValue()[0];
  }

  private static String read(File file) throws Exception {
    return new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
  }

  // Correctness review S14: Rust's commit_saved_file copies the written file to its document now
  // and gets the copy's error, instead of a later copy whose failure is only logged.
  @Test
  public void commitCopiesTheSaveNow() throws Exception {
    File document = new File(activity.getCacheDir(), "committed.txt");
    String path = save(11, document);
    Files.write(new File(path).toPath(), "saved".getBytes(StandardCharsets.UTF_8));

    assertNull("copied", picker.commitSavedFile(path));
    assertEquals("saved", read(document));
    assertNotNull("not a save's path", picker.commitSavedFile(document.getPath()));
    picker.onDestroy();
  }

  @Test
  public void commitReportsAFailedCopy() {
    File document = new File(new File(activity.getCacheDir(), "gone"), "lost.txt");
    String path = save(12, document);
    assertNotNull("the document's folder is gone", picker.commitSavedFile(path));
    picker.onDestroy();
  }

  // Correctness review S14: an atomic write (a temp file renamed over the path) is a MOVED_TO of the
  // file's name in its directory; other names there are the app's temp files.
  @Test
  public void watcherCopiesAnAtomicRename() throws Exception {
    File document = new File(activity.getCacheDir(), "renamed.txt");
    String path = save(13, document);
    File target = new File(path);
    File temp = new File(target.getParentFile(), "renamed.txt.tmp");
    Files.write(temp.toPath(), "atomic".getBytes(StandardCharsets.UTF_8));
    FilePicker.WriteBack watcher = picker.saves.get(path);

    watcher.onEvent(FileObserver.CLOSE_WRITE, temp.getName());
    assertFalse("a temp file is not the save", document.exists());
    assertTrue(temp.renameTo(target));
    watcher.onEvent(FileObserver.MOVED_TO, target.getName());
    assertEquals("atomic", read(document));
    picker.onDestroy();
  }

  @Test
  public void unreadableDocumentIsAnError() {
    picker.showFilePicker(7, false, new String[] {});
    activity.onActivityResult(
        FilePicker.OPEN_DOCUMENT_CODE,
        Activity.RESULT_OK,
        new Intent().setData(Uri.fromFile(new File(activity.getCacheDir(), "missing"))));
    verify(ShadowParallaxSurfaceView.services).pathsResult(eq(7), isNull(), any(String.class));
  }
}
