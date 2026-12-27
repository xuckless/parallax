// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/share/ShareModule.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea). Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
// And from expo/expo
// packages/expo-sharing/android/src/main/java/expo/modules/sharing/SharingModule.kt
// (createChooserIntent, createSharingIntent, startChooserAndAwaitResult, REQUEST_CODE, one share
// at a time) @ expo-sharing@58.0.24 (e9871f12a66edbf77a7ea798d81903483fc40069). Copyright (c)
// 2015-present 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE.
//
// Parallax changes: Kotlin -> Java, package; one module per share, given its ParallaxActivityHost;
// the content is a Bundle (RN's ReadableMap keys "title" and "message", plus "files": paths)
// and the Promise this file's interface. React Native's text share keeps its intent; Expo's file
// share joins it: each file is copied into FileProvider's root (cache/parallax-share/<uuid>/, by
// image-picker's copyUri: FileUtils.copy(InputStream, OutputStream) is API 29) and
// sent as a content URI (several: ACTION_SEND_MULTIPLE), read permission granted to every app
// the chooser lists. The chooser starts for a result, as Expo's does, through ParallaxActivityHost's
// ActivityResultListener, and the promise resolves when it closes (the Activity's destruction
// resolves it too): share_plus's shareWithResult tells the chosen target through
// SharePlusPendingIntent, the chooser's IntentSender (React Native's sharedAction with the target's
// component, dismissedAction without one).
// And from fluttercommunity/plus_plugins
// packages/share_plus/share_plus/android/src/main/kotlin/dev/fluttercommunity/plus/share/Share.kt
// (clearShareCacheFolder, fileIsInShareCache; the chooser's PendingIntent in share's withResult
// branch) and ShareSuccessManager.kt (onActivityResult returning SharePlusPendingIntent.result, reset
// before each share) @ share_plus-v13.3.1
// (53e5ecf38c8775af21c62c2932d07f88bad1a3b2). Copyright 2017, the Flutter project authors.
// BSD-3-Clause, see LICENSE-PLUS-PLUGINS. Each share first deletes the last
// share's copies (a directory each here, so two levels) and revokes their read grants; a file
// inside the share root is refused before the clearing (share_plus refuses it after), which would
// delete it.
// Dropped: Expo's file permission service and file:// URL parsing (paths come from Rust), its
// coroutine and IO dispatcher, getSharedPayloads and the share-into side (SharingSingleton,
// ShareIntoFileStore, the payload parsers); React Native's startActivity without an Activity.
// Ledgers: third_party/react-native/PORTED.md, third_party/expo/PORTED.md.
package io.github.xuckless.parallax.system;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import android.os.Bundle;
import io.github.xuckless.parallax.ParallaxActivity;
import io.github.xuckless.parallax.ParallaxActivityHost;
import java.io.File;
import java.io.IOException;
import java.net.URLConnection;
import java.util.ArrayList;
import java.util.UUID;

/** Intent module. Opens a chooser to send text and files to other apps. Main thread only. */
public class ShareModule
    implements ParallaxActivity.ActivityResultListener, ParallaxActivity.OnDestroyListener {

  /** React Native's Promise: the share's end, once; {@code activityType} is the chosen target. */
  public interface Promise {
    void resolve(String action, String activityType);

    void reject(String code, String message);
  }

  static final String ACTION_SHARED = "sharedAction";
  static final String ACTION_DISMISSED = "dismissedAction";
  static final String ERROR_INVALID_CONTENT = "E_INVALID_CONTENT";
  static final String ERROR_UNABLE_TO_OPEN_DIALOG = "E_UNABLE_TO_OPEN_DIALOG";
  // Expo's request code.
  static final int REQUEST_CODE = 8524;

  private final ParallaxActivityHost host;
  private final Activity activity;
  private Promise promise;

  ShareModule(ParallaxActivityHost host) {
    this.host = host;
    activity = host.getActivity();
  }

  /**
   * Open a chooser dialog to send text content to other apps.
   *
   * <p>Refer http://developer.android.com/intl/ko/training/sharing/send.html
   *
   * @param content the data to send
   * @param dialogTitle the title of the chooser dialog
   */
  public void share(Bundle content, String dialogTitle, Promise promise) {
    if (content == null) {
      promise.reject(ERROR_INVALID_CONTENT, "Content cannot be null");
      return;
    }
    try {
      Intent intent = new Intent(Intent.ACTION_SEND);
      intent.setTypeAndNormalize("text/plain");
      if (content.containsKey("title")) {
        intent.putExtra(Intent.EXTRA_SUBJECT, content.getString("title"));
      }
      if (content.containsKey("message")) {
        intent.putExtra(Intent.EXTRA_TEXT, content.getString("message"));
      }
      ArrayList<Uri> uris = contentUris(content.getStringArray("files"));
      if (!uris.isEmpty()) {
        addFiles(intent, uris);
      }
      // share_plus's withResult chooser: the chosen target reaches SharePlusPendingIntent.
      SharePlusPendingIntent.result = "";
      Intent chooser =
          Intent.createChooser(
              intent,
              dialogTitle,
              PendingIntent.getBroadcast(
                      activity,
                      0,
                      new Intent(activity, SharePlusPendingIntent.class),
                      PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE)
                  .getIntentSender());
      chooser.addCategory(Intent.CATEGORY_DEFAULT);
      // Expo's createChooserIntent: every app the chooser lists may read the files.
      for (ResolveInfo it :
          activity.getPackageManager().queryIntentActivities(intent, PackageManager.MATCH_DEFAULT_ONLY)) {
        for (Uri uri : uris) {
          activity.grantUriPermission(
              it.activityInfo.packageName, uri, Intent.FLAG_GRANT_READ_URI_PERMISSION);
        }
      }
      this.promise = promise;
      host.addActivityResultListener(this);
      host.addOnDestroyListener(this);
      host.startActivityForResult(chooser, REQUEST_CODE);
    } catch (Exception e) {
      finish();
      promise.reject(ERROR_UNABLE_TO_OPEN_DIALOG, "Failed to open share dialog");
    }
  }

  // Expo's createSharingIntent, for one file or (Parallax) several.
  private static void addFiles(Intent intent, ArrayList<Uri> uris) {
    if (uris.size() == 1) {
      intent.putExtra(Intent.EXTRA_STREAM, uris.get(0));
      String mimeType = URLConnection.guessContentTypeFromName(uris.get(0).getLastPathSegment());
      intent.setTypeAndNormalize(mimeType != null ? mimeType : "*/*");
    } else {
      intent.setAction(Intent.ACTION_SEND_MULTIPLE);
      intent.putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris);
      intent.setType("*/*");
    }
    ClipData clip = ClipData.newRawUri(null, uris.get(0));
    for (int i = 1; i < uris.size(); i++) {
      clip.addItem(new ClipData.Item(uris.get(i)));
    }
    intent.setClipData(clip);
    intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
  }

  /**
   * Parallax: clears the last share's copies, then copies each path into FileProvider's root and
   * returns their content URIs.
   */
  private ArrayList<Uri> contentUris(String[] paths) throws IOException {
    String[] sources = paths == null ? new String[0] : paths;
    // Parallax: checked before the clearing (share_plus clears first, deleting the refused file).
    for (String path : sources) {
      if (fileIsInShareCache(new File(path))) {
        // If file is saved in '.../cache/parallax-share' it will be erased by clearShareCacheFolder()
        throw new IOException(
            "Shared file can not be located in '" + FileProvider.shareRoot(activity) + "'");
      }
    }
    clearShareCacheFolder();
    ArrayList<Uri> uris = new ArrayList<>();
    for (String path : sources) {
      File source = new File(path);
      File dir = new File(FileProvider.shareRoot(activity), UUID.randomUUID().toString());
      if (!dir.mkdirs()) {
        throw new IOException("cannot create " + dir);
      }
      File copy = new File(dir, source.getName());
      // image-picker's copy loop: FileUtils.copy(InputStream, OutputStream) is API 29.
      ImagePickerModule.copyUri(
          Uri.fromFile(source), Uri.fromFile(copy), activity.getContentResolver());
      uris.add(FileProvider.getUriForFile(activity, FileProvider.authority(activity), copy));
    }
    return uris;
  }

  private boolean fileIsInShareCache(File file) {
    try {
      String path = file.getCanonicalPath();
      String root = FileProvider.shareRoot(activity).getCanonicalPath();
      // Parallax: a sibling whose name only begins like the root's is outside it.
      return path.equals(root) || path.startsWith(root + File.separator);
    } catch (IOException e) {
      return false;
    }
  }

  private void clearShareCacheFolder() {
    File[] folders = FileProvider.shareRoot(activity).listFiles();
    if (folders == null) {
      return;
    }
    for (File folder : folders) {
      File[] files = folder.listFiles();
      for (File file : files == null ? new File[0] : files) {
        activity.revokeUriPermission(
            FileProvider.getUriForFile(activity, FileProvider.authority(activity), file),
            Intent.FLAG_GRANT_READ_URI_PERMISSION);
        file.delete();
      }
      folder.delete();
    }
  }

  @Override
  public boolean onActivityResult(int requestCode, int resultCode, Intent data) {
    if (requestCode != REQUEST_CODE || promise == null) {
      return false;
    }
    resolveShared();
    return true;
  }

  @Override
  public void onDestroy() {
    if (promise != null) {
      resolveShared();
    }
  }

  /** ShareSuccessManager's result: the chosen target's component, or none when dismissed. */
  private void resolveShared() {
    Promise done = promise;
    String chosen = SharePlusPendingIntent.result;
    finish();
    if (chosen.isEmpty()) {
      done.resolve(ACTION_DISMISSED, null);
    } else {
      done.resolve(ACTION_SHARED, chosen);
    }
  }

  private void finish() {
    promise = null;
    host.removeActivityResultListener(this);
    host.removeOnDestroyListener(this);
  }
}
