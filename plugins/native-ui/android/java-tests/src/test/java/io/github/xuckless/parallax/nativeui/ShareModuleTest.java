// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/test/java/com/facebook/react/modules/share/ShareModuleTest.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea). Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
//
// Parallax changes: Kotlin -> Java, package; a ParallaxActivity instead of a FragmentActivity and
// React context; the chooser is started for a result (Expo's rule), so it is read with
// getNextStartedActivityForResult and the promise resolves when the result arrives, with the target
// SharePlusPendingIntent saw (share_plus's shareWithResult); SimplePromise keeps the counts, the
// action, the target and the error code only. Both cases kept: testShareDialog, testInvalidContent.
// Parallax's own rows, marked: one file, two files, the Activity's destruction, no choice.
// Ledger: third_party/react-native/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;
import static org.robolectric.Shadows.shadowOf;

import android.app.Activity;
import android.content.ComponentName;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import io.github.xuckless.parallax.Activities;
import io.github.xuckless.parallax.ParallaxActivity;
import io.github.xuckless.parallax.ShadowSurfaceNatives;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowActivity;

@RunWith(AndroidJUnit4.class)
@Config(shadows = ShadowSurfaceNatives.class)
public class ShareModuleTest {

  private ParallaxActivity activity;
  private ShareModule shareModule;

  @Before
  public void prepareModules() {
    activity = Activities.parallaxActivity();
    shareModule = new ShareModule(activity);
  }

  @Test
  public void testShareDialog() {
    String title = "Title";
    String message = "Message";
    String dialogTitle = "Dialog Title";

    Bundle content = new Bundle();
    content.putString("title", title);
    content.putString("message", message);

    SimplePromise promise = new SimplePromise();

    shareModule.share(content, dialogTitle, promise);

    ShadowActivity.IntentForResult started =
        shadowOf(activity).getNextStartedActivityForResult();
    assertNotNull(started);
    Intent chooserIntent = started.intent;
    assertEquals(Intent.ACTION_CHOOSER, chooserIntent.getAction());
    assertEquals(dialogTitle, chooserIntent.getExtras().getString(Intent.EXTRA_TITLE));

    Intent contentIntent = chooserIntent.getExtras().getParcelable(Intent.EXTRA_INTENT, Intent.class);
    assertNotNull(contentIntent);
    assertEquals(Intent.ACTION_SEND, contentIntent.getAction());

    assertEquals(title, contentIntent.getExtras().getString(Intent.EXTRA_SUBJECT));
    assertEquals(message, contentIntent.getExtras().getString(Intent.EXTRA_TEXT));

    // Parallax: resolved when the chooser closes (Expo's rule), not when it opens, with the target the
    // chooser's IntentSender reported (share_plus's rule; Robolectric's PendingIntent gives the chooser
    // no IntentSender, so the system's send is played by `choose`).
    assertEquals(0, promise.resolved);
    choose(new ComponentName("com.example.mail", "com.example.mail.Compose"));
    shadowOf(activity).receiveResult(chooserIntent, Activity.RESULT_OK, null);
    assertEquals(1, promise.resolved);
    assertEquals(ShareModule.ACTION_SHARED, promise.value);
    assertEquals("com.example.mail/com.example.mail.Compose", promise.activityType);
  }

  // Parallax's own (share_plus's ShareSuccessManager): a chooser closed with no target chosen.
  @Test
  public void noChoiceIsDismissed() {
    Bundle content = new Bundle();
    content.putString("message", "Message");
    SimplePromise promise = new SimplePromise();

    shareModule.share(content, null, promise);
    Intent chooserIntent = shadowOf(activity).getNextStartedActivityForResult().intent;
    shadowOf(activity).receiveResult(chooserIntent, Activity.RESULT_CANCELED, null);

    assertEquals(1, promise.resolved);
    assertEquals(ShareModule.ACTION_DISMISSED, promise.value);
    assertEquals(null, promise.activityType);
  }

  // Parallax's own: a target chosen for an earlier share is not this one's.
  @Test
  public void eachShareStartsWithNoChoice() {
    choose(new ComponentName("com.example.mail", "com.example.mail.Compose"));
    Bundle content = new Bundle();
    content.putString("message", "Message");
    SimplePromise promise = new SimplePromise();

    shareModule.share(content, null, promise);
    Intent chooserIntent = shadowOf(activity).getNextStartedActivityForResult().intent;
    shadowOf(activity).receiveResult(chooserIntent, Activity.RESULT_CANCELED, null);

    assertEquals(ShareModule.ACTION_DISMISSED, promise.value);
  }

  /** What the system does when the person picks `target`: it sends the chooser's IntentSender. */
  private void choose(ComponentName target) {
    new SharePlusPendingIntent()
        .onReceive(activity, new Intent().putExtra(Intent.EXTRA_CHOSEN_COMPONENT, target));
  }

  @Test
  public void testInvalidContent() {
    String dialogTitle = "Dialog Title";

    SimplePromise promise = new SimplePromise();

    shareModule.share(null, dialogTitle, promise);

    assertEquals(1, promise.rejected);
    assertEquals(ShareModule.ERROR_INVALID_CONTENT, promise.errorCode);
  }

  // Parallax's own: one file goes as a content URI of the plugin's FileProvider, readable by the
  // target, with its own type.
  @Test
  public void oneFileIsAContentUri() throws Exception {
    Bundle content = new Bundle();
    content.putStringArray("files", new String[] {stage("photo.png")});

    shareModule.share(content, null, new SimplePromise());

    Intent contentIntent = sent();
    assertEquals(Intent.ACTION_SEND, contentIntent.getAction());
    assertEquals("image/png", contentIntent.getType());
    Uri uri = contentIntent.getParcelableExtra(Intent.EXTRA_STREAM, Uri.class);
    assertEquals("content", uri.getScheme());
    assertEquals(FileProvider.authority(activity), uri.getAuthority());
    assertTrue(uri.getPath().startsWith("/" + FileProvider.SHARE_ROOT + "/"));
    assertTrue(uri.getPath().endsWith("/photo.png"));
    assertTrue((contentIntent.getFlags() & Intent.FLAG_GRANT_READ_URI_PERMISSION) != 0);
    assertEquals(1, contentIntent.getClipData().getItemCount());
  }

  // Correctness review S12: on API 28, the minimum, a file share threw NoSuchMethodError
  // (FileUtils.copy(InputStream, OutputStream) is API 29).
  @Test
  @Config(sdk = 28)
  public void fileShareCopiesOnApi28() throws Exception {
    Bundle content = new Bundle();
    content.putStringArray("files", new String[] {stage("photo.png")});
    SimplePromise promise = new SimplePromise();

    shareModule.share(content, null, promise);

    assertEquals(0, promise.rejected);
    assertNotNull(shadowOf(activity).getNextStartedActivityForResult());
    assertEquals(List.of("photo.png"), copies());
  }

  // Correctness review nit (share_plus's clearShareCacheFolder): the copies were never cleaned up;
  // each share deletes the last share's.
  @Test
  public void nextShareDeletesTheLastCopies() throws Exception {
    Bundle first = new Bundle();
    first.putStringArray("files", new String[] {stage("a.txt")});
    shareModule.share(first, null, new SimplePromise());
    shadowOf(activity).receiveResult(
        shadowOf(activity).getNextStartedActivityForResult().intent, Activity.RESULT_CANCELED, null);
    assertEquals(List.of("a.txt"), copies());

    Bundle second = new Bundle();
    second.putStringArray("files", new String[] {stage("b.txt")});
    new ShareModule(activity).share(second, null, new SimplePromise());

    assertEquals(List.of("b.txt"), copies());
  }

  // share_plus's fileIsInShareCache: a file inside the share root would be deleted by that clearing.
  @Test
  public void aFileInTheShareRootIsRefused() throws Exception {
    File dir = new File(FileProvider.shareRoot(activity), "own");
    assertTrue(dir.mkdirs());
    File inside = new File(dir, "c.txt");
    Files.write(inside.toPath(), new byte[] {1});
    Bundle content = new Bundle();
    content.putStringArray("files", new String[] {inside.getPath()});
    SimplePromise promise = new SimplePromise();

    shareModule.share(content, null, promise);

    assertEquals(1, promise.rejected);
    assertTrue("refused before the clearing", inside.exists());
  }

  /** The names of the copies under FileProvider's root, in path order. */
  private List<String> copies() throws Exception {
    File root = FileProvider.shareRoot(activity);
    if (!root.exists()) {
      return List.of();
    }
    try (Stream<Path> paths = Files.walk(root.toPath())) {
      return paths
          .filter(Files::isRegularFile)
          .map(path -> path.getFileName().toString())
          .sorted()
          .collect(Collectors.toList());
    }
  }

  // Parallax's own: several files are one ACTION_SEND_MULTIPLE.
  @Test
  public void twoFilesAreOneSendMultiple() throws Exception {
    Bundle content = new Bundle();
    content.putStringArray("files", new String[] {stage("a.txt"), stage("b.txt")});

    shareModule.share(content, null, new SimplePromise());

    Intent contentIntent = sent();
    assertEquals(Intent.ACTION_SEND_MULTIPLE, contentIntent.getAction());
    ArrayList<Uri> uris = contentIntent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri.class);
    assertEquals(2, uris.size());
    assertEquals(2, contentIntent.getClipData().getItemCount());
  }

  // Parallax's own: an Activity destroyed while the chooser is up resolves the share.
  @Test
  public void destructionResolves() {
    Bundle content = new Bundle();
    content.putString("message", "Message");
    SimplePromise promise = new SimplePromise();

    shareModule.share(content, null, promise);
    Activities.destroy(activity);

    assertEquals(1, promise.resolved);
  }

  private Intent sent() {
    Intent chooserIntent = shadowOf(activity).getNextStartedActivityForResult().intent;
    return chooserIntent.getExtras().getParcelable(Intent.EXTRA_INTENT, Intent.class);
  }

  private String stage(String name) throws Exception {
    File file = new File(activity.getFilesDir(), name);
    try (FileOutputStream out = new FileOutputStream(file)) {
      out.write(new byte[] {1, 2, 3});
    }
    return file.getPath();
  }

  static class SimplePromise implements ShareModule.Promise {
    int resolved = 0;
    int rejected = 0;
    String value;
    String activityType;
    String errorCode;

    @Override
    public void resolve(String value, String activityType) {
      resolved++;
      this.value = value;
      this.activityType = activityType;
    }

    @Override
    public void reject(String code, String message) {
      rejected++;
      errorCode = code;
    }
  }
}
