// Ported from androidx/androidx
// core/core/src/main/java/androidx/core/content/FileProvider.java @ androidx-main
// 404184e8aafcc3d2535e7c82ab3724d585b7ff79 (androidx.core 1.21.0-alpha01).
// Copyright (C) 2013 The Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Parallax changes: package; read only, with one root (cache/parallax-clipboard/out) instead of the
// FILE_PROVIDER_PATHS XML and its strategies (SimplePathStrategy's two mappings are uriFor and fileFor);
// androidx annotations dropped. Dropped: display names, delete, write modes, getTypeAnonymous. Added: the image
// MIME types GPUI writes. plugins/system has the whole port for sharing; this crate cannot depend on a plugin.
// Ledger: third_party/androidx/PORTED.md.
package io.github.xuckless.parallax;

import android.content.ContentProvider;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Serves the images and files this app put on the clipboard to the app that pastes them: only the files under {@link
 * #root}, only to read, and only to a caller Android granted the URI.
 */
public class ClipboardFileProvider extends ContentProvider {
  // The extension and MIME type of each image format GPUI writes; MimeTypeMap does not know them all.
  private static final Map<String, String> IMAGE_TYPES =
      Map.of(
          "png", "image/png",
          "jpg", "image/jpeg",
          "webp", "image/webp",
          "gif", "image/gif",
          "svg", "image/svg+xml",
          "bmp", "image/bmp",
          "tiff", "image/tiff",
          "ico", "image/ico",
          "pnm", "image/x-portable-anymap");

  /** The authority application.xml declares (${applicationId} + suffix). */
  static String authority(Context context) {
    return context.getPackageName() + ".parallax.clipboard";
  }

  /** The directory whose files this provider serves. */
  static File root(Context context) {
    return new File(context.getCacheDir(), "parallax-clipboard/out");
  }

  static String extensionOf(String mimeType) {
    for (Map.Entry<String, String> type : IMAGE_TYPES.entrySet()) {
      if (type.getValue().equals(mimeType)) return type.getKey();
    }
    String extension = MimeTypeMap.getSingleton().getExtensionFromMimeType(mimeType);
    return extension == null ? "bin" : extension;
  }

  static String typeOf(String name) {
    String extension = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
    String type = IMAGE_TYPES.get(extension);
    if (type == null) type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension);
    return type == null ? "application/octet-stream" : type;
  }

  /** The content URI of `file`, which lies under {@link #root}. */
  static Uri uriFor(Context context, File file) throws IOException {
    String root = root(context).getCanonicalPath() + "/";
    String path = file.getCanonicalPath();
    if (!path.startsWith(root)) throw new IOException(path + " is not under " + root);
    return new Uri.Builder()
        .scheme(ContentResolver.SCHEME_CONTENT)
        .authority(authority(context))
        .encodedPath(Uri.encode(path.substring(root.length()), "/"))
        .build();
  }

  private File fileFor(Uri uri) throws FileNotFoundException {
    try {
      String root = root(getContext()).getCanonicalPath() + "/";
      File file = new File(root, uri.getPath()).getCanonicalFile();
      if (!file.getPath().startsWith(root)) {
        throw new SecurityException("Resolved path jumped beyond configured root");
      }
      if (!file.isFile()) throw new FileNotFoundException("no such clipboard file: " + uri);
      return file;
    } catch (IOException e) {
      throw new FileNotFoundException(e.getMessage());
    }
  }

  @Override
  public boolean onCreate() {
    return true;
  }

  @Override
  public void attachInfo(Context context, ProviderInfo info) {
    super.attachInfo(context, info);
    // Check our security attributes.
    if (info.exported) {
      throw new SecurityException("Provider must not be exported");
    }
    if (!info.grantUriPermissions) {
      throw new SecurityException("Provider must grant uri permissions");
    }
  }

  @Override
  public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
    // ContentProvider has already checked granted permissions
    File file;
    try {
      file = fileFor(uri);
    } catch (FileNotFoundException e) {
      return null;
    }
    if (projection == null) {
      projection = new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
    }
    List<String> columns = new ArrayList<>();
    List<Object> values = new ArrayList<>();
    for (String column : projection) {
      if (OpenableColumns.DISPLAY_NAME.equals(column)) {
        columns.add(column);
        values.add(file.getName());
      } else if (OpenableColumns.SIZE.equals(column)) {
        columns.add(column);
        values.add(file.length());
      }
    }
    MatrixCursor cursor = new MatrixCursor(columns.toArray(new String[0]), 1);
    cursor.addRow(values);
    return cursor;
  }

  @Override
  public String getType(Uri uri) {
    return typeOf(String.valueOf(uri.getLastPathSegment()));
  }

  @Override
  public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
    if (!"r".equals(mode)) throw new SecurityException("The clipboard's files are read only");
    return ParcelFileDescriptor.open(fileFor(uri), ParcelFileDescriptor.MODE_READ_ONLY);
  }

  @Override
  public Uri insert(Uri uri, ContentValues values) {
    throw new UnsupportedOperationException("No external inserts");
  }

  @Override
  public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
    throw new UnsupportedOperationException("No external updates");
  }

  @Override
  public int delete(Uri uri, String selection, String[] selectionArgs) {
    throw new UnsupportedOperationException("No external deletes");
  }
}
