// Ported from react-native-image-picker/react-native-image-picker
// android/src/main/java/com/imagepicker/ImagePickerModuleImpl.java (launchImageLibrary,
// onActivityResult, onAssetsObtained, REQUEST_LAUNCH_LIBRARY) and Utils.java (createFile,
// copyUri, getAppSpecificStorageUri, getFileTypeFromMime, isImageType, isVideoType,
// isContentType, getMimeType, getMimeTypeForContent, getFileName, getFileNameForContent,
// collectUrisFromData, the response's assets) @ v8.3.1
// (61c0cd41f6f18e24743fc117b6191f7e455d2e61). Copyright (c) 2015-present, Facebook, Inc. MIT,
// see third_party/react-native-community/LICENSE-IMAGE-PICKER.
// And from androidx/androidx
// activity/activity/src/main/java/androidx/activity/result/contract/ActivityResultContracts.kt
// (PickVisualMedia and PickMultipleVisualMedia: createIntent, isSystemPickerAvailable,
// getSystemFallbackPicker, getVisualMimeType, getMaxItems) @ androidx-main
// 404184e8aafcc3d2535e7c82ab3724d585b7ff79 (androidx.activity 1.14.0-alpha03). Copyright 2020 The
// Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Parallax changes: Java and Kotlin -> Java, package; one module per pick, given its
// ParallaxActivityHost, whose ActivityResultListener stands in for React Native's
// ActivityEventListener; the androidx contracts are this file's createIntent (image-picker calls
// them); the options are mediaType and selectionLimit only; the callback gets each asset's copy,
// name and type (Asset) or a cancel or an error message instead of a ReadableMap, on the main
// thread (the copies are made on image-picker's single-thread executor); copyUri throws instead of
// printing (a short copy is a failed pick, not an asset); a provider with no display name gives the
// URI's last segment, and getAppSpecificStorageUri reads the name through getFileNameForContent
// (its own cursor was never closed). Dropped: the camera
// (launchCamera, the capture request codes, FileProvider URIs for the camera, saveToPhotos,
// permissions), restrictMimeTypes, resizing and JPEG conversion, dimensions, file size, base64,
// EXIF and video metadata, the original path; androidx's launch tab, accent colour, ordered
// selection and media transcoding extras, and its single-select result parsing (one path for
// both). Ledgers: third_party/react-native-community/PORTED.md, third_party/androidx/PORTED.md.
package io.github.xuckless.parallax.system;

import android.app.Activity;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.ext.SdkExtensions;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import io.github.xuckless.parallax.ParallaxActivity;
import io.github.xuckless.parallax.ParallaxActivityHost;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** The photo picker for one pick. Main thread only, but for the copies. */
public class ImagePickerModule
    implements ParallaxActivity.ActivityResultListener, ParallaxActivity.OnDestroyListener {
  public static final int REQUEST_LAUNCH_LIBRARY = 13003;

  public static String fileNamePrefix = "rn_image_picker_lib_temp_";
  public static String mediaTypePhoto = "photo";
  public static String mediaTypeVideo = "video";

  /** A picked item: its copy in the cache, its display name and its MIME type. */
  public static final class Asset {
    public final String path;
    public final String fileName;
    public final String type;

    Asset(String path, String fileName, String type) {
      this.path = path;
      this.fileName = fileName;
      this.type = type;
    }
  }

  /** What a pick reports, once, on the main thread. */
  public interface Callback {
    void onAssets(List<Asset> assets);

    void onCancel();

    void onError(String message);
  }

  private final ParallaxActivityHost host;
  private final Activity activity;
  Callback callback;

  ImagePickerModule(ParallaxActivityHost host) {
    this.host = host;
    activity = host.getActivity();
  }

  /**
   * Opens the photo picker: {@code mediaType} "photo", "video" or "mixed"; {@code selectionLimit}
   * 1 for one item, 0 for no limit.
   */
  public void launchImageLibrary(String mediaType, int selectionLimit, final Callback callback) {
    this.callback = callback;

    boolean isSingleSelect = selectionLimit == 1;
    boolean isPhoto = mediaType.equals(mediaTypePhoto);
    boolean isVideo = mediaType.equals(mediaTypeVideo);
    String visualMimeType = isPhoto ? "image/*" : isVideo ? "video/*" : null;

    // https://developer.android.com/training/data-storage/shared/photopicker
    Intent libraryIntent =
        isSingleSelect
            ? PickVisualMedia.createIntent(activity, visualMimeType)
            : PickVisualMedia.createMultipleIntent(
                activity,
                visualMimeType,
                selectionLimit > 1 ? selectionLimit : PickVisualMedia.getMaxItems());

    host.addActivityResultListener(this);
    host.addOnDestroyListener(this);
    try {
      host.startActivityForResult(libraryIntent, REQUEST_LAUNCH_LIBRARY);
    } catch (RuntimeException e) {
      finish();
      callback.onError(e.getMessage());
    }
  }

  void onAssetsObtained(List<Uri> fileUris, Callback callback) {
    ExecutorService executor = Executors.newSingleThreadExecutor();

    executor.submit(
        () -> {
          try {
            List<Asset> assets = getResponseAssets(fileUris, activity);
            activity.runOnUiThread(() -> callback.onAssets(assets));
          } catch (IOException | RuntimeException exception) {
            activity.runOnUiThread(() -> callback.onError(String.valueOf(exception.getMessage())));
          }
        });
    executor.shutdown();
  }

  @Override
  public boolean onActivityResult(int requestCode, int resultCode, Intent data) {
    // onActivityResult is called even when ActivityNotFoundException occurs
    if (requestCode != REQUEST_LAUNCH_LIBRARY || (this.callback == null)) {
      return false;
    }
    Callback callback = this.callback;
    finish();
    if (resultCode != Activity.RESULT_OK || data == null) {
      callback.onCancel();
      return true;
    }
    onAssetsObtained(collectUrisFromData(data), callback);
    return true;
  }

  @Override
  public void onDestroy() {
    if (callback != null) {
      Callback callback = this.callback;
      finish();
      callback.onCancel();
    }
  }

  private void finish() {
    callback = null;
    host.removeActivityResultListener(this);
    host.removeOnDestroyListener(this);
  }

  // ---- Utils.java ----

  public static File createFile(Context reactContext, String fileType) {
    try {
      String filename = fileNamePrefix + UUID.randomUUID() + "." + fileType;

      // getCacheDir will auto-clean according to android docs
      File fileDir = reactContext.getCacheDir();

      File file = new File(fileDir, filename);
      file.createNewFile();
      return file;

    } catch (Exception e) {
      e.printStackTrace();
      return null;
    }
  }

  public static void copyUri(Uri fromUri, Uri toUri, ContentResolver resolver) throws IOException {
    try (OutputStream os = resolver.openOutputStream(toUri);
        InputStream is = resolver.openInputStream(fromUri)) {
      if (os == null || is == null) {
        throw new FileNotFoundException("cannot open " + (is == null ? fromUri : toUri));
      }

      byte[] buffer = new byte[8192];
      int bytesRead;

      while ((bytesRead = is.read(buffer)) != -1) {
        os.write(buffer, 0, bytesRead);
      }
    }
  }

  // Make a copy of shared storage files inside app specific storage so that users can access it later.
  public static Uri getAppSpecificStorageUri(Uri sharedStorageUri, Context context)
      throws IOException {
    if (sharedStorageUri == null) {
      return null;
    }
    ContentResolver contentResolver = context.getContentResolver();
    String fileType = getFileTypeFromMime(contentResolver.getType(sharedStorageUri));

    if (fileType == null) {
      String fileName = getFileNameForContent(sharedStorageUri, context);
      int lastDotIndex = fileName.lastIndexOf('.');

      if (lastDotIndex != -1) {
        fileType = fileName.substring(lastDotIndex + 1);
      }
    }

    Uri toUri = Uri.fromFile(createFile(context, fileType));
    copyUri(sharedStorageUri, toUri, contentResolver);
    return toUri;
  }

  static String getFileTypeFromMime(String mimeType) {
    if (mimeType == null) {
      return "jpg";
    }
    switch (mimeType) {
      case "image/jpeg":
        return "jpg";
      case "image/png":
        return "png";
      case "image/gif":
        return "gif";
    }
    return MimeTypeMap.getSingleton().getExtensionFromMimeType(mimeType);
  }

  static boolean isImageType(Uri uri, Context context) {
    return isContentType("image/", uri, context);
  }

  static boolean isVideoType(Uri uri, Context context) {
    return isContentType("video/", uri, context);
  }

  /**
   * Verifies the content typs of a file URI. A helper function for isVideoType and isImageType
   *
   * @param contentMimeType - "video/" or "image/"
   * @param uri - file uri
   * @param context - react context
   * @return a boolean to determine if file is of specified content type i.e. image or video
   */
  static boolean isContentType(String contentMimeType, Uri uri, Context context) {
    final String mimeType = getMimeType(uri, context);

    if (mimeType != null) {
      return mimeType.contains(contentMimeType);
    }

    return false;
  }

  static String getMimeType(Uri uri, Context context) {
    if (uri.getScheme().equals("file")) {
      return MimeTypeMap.getSingleton()
          .getMimeTypeFromExtension(MimeTypeMap.getFileExtensionFromUrl(uri.toString()));
    } else if (uri.getScheme().equals("content")) {
      ContentResolver contentResolver = context.getContentResolver();
      String contentResolverMimeType = contentResolver.getType(uri);

      if (contentResolverMimeType == null || contentResolverMimeType.isBlank()) {
        return getMimeTypeForContent(uri, context);
      } else {
        return contentResolverMimeType;
      }
    }

    return "Unknown";
  }

  static String getMimeTypeForContent(Uri uri, Context context) {
    String fileName = getFileNameForContent(uri, context);
    String fileType = "Unknown";

    int lastDotIndex = fileName.lastIndexOf('.');
    if (lastDotIndex != -1) {
      fileType = fileName.substring(lastDotIndex + 1);
    }
    return fileType;
  }

  static String getFileName(Uri uri, Context context) {
    if (uri.getScheme().equals("file")) {
      return uri.getLastPathSegment();
    } else if (uri.getScheme().equals("content")) {
      return getFileNameForContent(uri, context);
    }

    return "Unknown";
  }

  // Never null: a provider without a display name (no cursor, no column, a null value) gives the
  // URI's last segment, then "Unknown" (getFileName's fallback).
  static String getFileNameForContent(Uri uri, Context context) {
    ContentResolver contentResolver = context.getContentResolver();
    String fileName = null;
    try (Cursor cursor = contentResolver.query(uri, null, null, null, null)) {
      if (cursor != null && cursor.moveToFirst()) {
        int nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
        fileName = nameIndex < 0 ? null : cursor.getString(nameIndex);
      }
    }
    if (fileName == null) {
      fileName = uri.getLastPathSegment();
    }
    return fileName == null ? "Unknown" : fileName;
  }

  static List<Uri> collectUrisFromData(Intent data) {
    // Default Gallery app on older Android versions doesn't support multiple image
    // picking and thus never uses clip data.
    if (data.getClipData() == null) {
      return Collections.singletonList(data.getData());
    }

    ClipData clipData = data.getClipData();
    List<Uri> fileUris = new ArrayList<>(clipData.getItemCount());

    for (int i = 0; i < clipData.getItemCount(); ++i) {
      fileUris.add(clipData.getItemAt(i).getUri());
    }

    return fileUris;
  }

  // getResponseMap, keeping each asset's copy, name and type.
  static List<Asset> getResponseAssets(List<Uri> fileUris, Context context)
      throws IOException {
    List<Asset> assets = new ArrayList<>(fileUris.size());

    for (int i = 0; i < fileUris.size(); ++i) {
      Uri uri = fileUris.get(i);

      if (!isImageType(uri, context) && !isVideoType(uri, context)) {
        throw new RuntimeException("Unsupported file type");
      }
      Uri appSpecificUrl = uri;
      if (uri.getScheme().contains("content")) {
        appSpecificUrl = getAppSpecificStorageUri(uri, context);
      }
      assets.add(
          new Asset(appSpecificUrl.getPath(), getFileName(uri, context), getMimeType(uri, context)));
    }

    return assets;
  }

  // ---- androidx ActivityResultContracts.PickVisualMedia / PickMultipleVisualMedia ----

  static final class PickVisualMedia {
    private PickVisualMedia() {}

    /**
     * Intent action used to launch the system photo picker: an OEM's system app may implement it
     * where the framework's ACTION_PICK_IMAGES is missing.
     */
    static final String ACTION_SYSTEM_FALLBACK_PICK_IMAGES =
        "androidx.activity.result.contract.action.PICK_IMAGES";

    static final String EXTRA_SYSTEM_FALLBACK_PICK_IMAGES_MAX =
        "androidx.activity.result.contract.extra.PICK_IMAGES_MAX";

    /** Whether the system framework provided ACTION_PICK_IMAGES Photo Picker is available. */
    static boolean isSystemPickerAvailable() {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        return true;
      } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        // getExtension is seen as part of Android Tiramisu only while the SdkExtensions
        // have been added on Android R
        return SdkExtensions.getExtensionVersion(Build.VERSION_CODES.R) >= 2;
      } else {
        return false;
      }
    }

    static boolean isSystemFallbackPickerAvailable(Context context) {
      return getSystemFallbackPicker(context) != null;
    }

    @SuppressWarnings("deprecation")
    static ResolveInfo getSystemFallbackPicker(Context context) {
      return context
          .getPackageManager()
          .resolveActivity(
              new Intent(ACTION_SYSTEM_FALLBACK_PICK_IMAGES),
              PackageManager.MATCH_DEFAULT_ONLY | PackageManager.MATCH_SYSTEM_ONLY);
    }

    static int getMaxItems() {
      if (isSystemPickerAvailable()) {
        return MediaStore.getPickImagesMaxLimit();
      } else {
        return Integer.MAX_VALUE;
      }
    }

    /** PickVisualMedia.createIntent; {@code type} null is images and videos (ImageAndVideo). */
    static Intent createIntent(Context context, String type) {
      // Check if Photo Picker is available on the device
      if (isSystemPickerAvailable()) {
        Intent intent = new Intent(MediaStore.ACTION_PICK_IMAGES);
        intent.setType(type);
        return intent;
      } else if (isSystemFallbackPickerAvailable(context)) {
        ResolveInfo fallbackPicker = getSystemFallbackPicker(context);
        Intent intent = new Intent(ACTION_SYSTEM_FALLBACK_PICK_IMAGES);
        intent.setClassName(
            fallbackPicker.activityInfo.applicationInfo.packageName,
            fallbackPicker.activityInfo.name);
        intent.setType(type);
        return intent;
      } else {
        // For older devices running KitKat and higher and devices running Android 12
        // and 13 without the SDK extension that includes the Photo Picker, rely on the
        // ACTION_OPEN_DOCUMENT intent
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.setType(type);

        if (intent.getType() == null) {
          // ACTION_OPEN_DOCUMENT requires to set this parameter when launching the
          // intent with multiple mime types
          intent.setType("*/*");
          intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/*", "video/*"});
        }
        return intent;
      }
    }

    /** PickMultipleVisualMedia.createIntent, for at most {@code maxItems} (more than 1). */
    static Intent createMultipleIntent(Context context, String type, int maxItems) {
      // Check to see if the photo picker is available
      if (isSystemPickerAvailable()) {
        Intent intent = new Intent(MediaStore.ACTION_PICK_IMAGES);
        intent.setType(type);
        int currentMaxItems = Math.min(maxItems, MediaStore.getPickImagesMaxLimit());
        intent.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, currentMaxItems);
        return intent;
      } else if (isSystemFallbackPickerAvailable(context)) {
        ResolveInfo fallbackPicker = getSystemFallbackPicker(context);
        Intent intent = new Intent(ACTION_SYSTEM_FALLBACK_PICK_IMAGES);
        intent.setClassName(
            fallbackPicker.activityInfo.applicationInfo.packageName,
            fallbackPicker.activityInfo.name);
        intent.setType(type);
        intent.putExtra(EXTRA_SYSTEM_FALLBACK_PICK_IMAGES_MAX, maxItems);
        return intent;
      } else {
        // For older devices running KitKat and higher and devices running Android 12
        // and 13 without the SDK extension that includes the Photo Picker, rely on the
        // ACTION_OPEN_DOCUMENT intent
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.setType(type);
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);

        if (intent.getType() == null) {
          // ACTION_OPEN_DOCUMENT requires to set this parameter when launching the
          // intent with multiple mime types
          intent.setType("*/*");
          intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/*", "video/*"});
        }
        return intent;
      }
    }
  }
}
