// Images and files on the clipboard, both ways. Written after expo/expo packages/expo-clipboard (images staged in a
// cache directory and served by the app's own provider, off the main thread); the text rules are Flutter's
// PlatformPlugin.getClipboardData (PlatformPlugin.java), and the copy is OpenedFiles', after Expo's
// copyDocumentToCacheDirectory. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see
// third_party/expo/LICENSE. How it fits together: docs/android-clipboard.md.
package io.github.xuckless.parallax;

import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.Context;
import android.net.Uri;
import android.util.Log;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InterruptedIOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * The clipboard's entries as Rust reads and writes them: each a kind ({@code "text"}, {@code "file"}, or an image's
 * MIME type) with its value. Main thread only; a read copies other apps' content on a thread of its own.
 */
final class ClipboardFiles {
  private static final String TAG = "parallax";

  /** The most bytes of images and files one read or write copies. */
  private static final long MAX_BYTES = 64L * 1024 * 1024;

  /** How long a read waits for other apps' providers to hand their content over. */
  private static final long READ_BUDGET_MS = 3000;

  /** How long a read's copies stay for the app before a later read deletes them. */
  private static final long KEEP_MS = 24L * 60 * 60 * 1000;

  private ClipboardFiles() {}

  /** Whether there is text to paste, from the clip's types alone, so it never raises Android's paste notice. */
  static boolean hasText(Context context) {
    ClipDescription description = manager(context).getPrimaryClipDescription();
    if (description == null) return false;
    for (int i = 0; i < description.getMimeTypeCount(); i++) {
      String type = description.getMimeType(i);
      // Android gives every content URI this second type, a picture's too.
      if (type.startsWith("text/") && !type.equals(ClipDescription.MIMETYPE_TEXT_URILIST)) return true;
    }
    return false;
  }

  /**
   * The primary clip as kind and value pairs, in the clip's order; null without a readable clip. A content URI of an
   * image or a file is copied into the cache and answered by its path; a clip that is only a text document also gives
   * its text, first, as Flutter's paste does. What cannot be copied is a {@code "refused"} pair that says why.
   */
  static String[] read(Context context) {
    ClipboardManager clipboard = manager(context);
    if (!clipboard.hasPrimaryClip()) return null;
    ClipData clip;
    try {
      clip = clipboard.getPrimaryClip();
    } catch (SecurityException e) {
      Log.w(TAG, "cannot read the clipboard", e);
      return null;
    }
    if (clip == null) return null;
    Context app = context.getApplicationContext();
    if (!hasUri(clip)) return entries(app, clip, false).toArray(new String[0]);
    // Another app's provider may be slow or never answer, so the main thread waits only so long.
    FutureTask<List<String>> copy = new FutureTask<>(() -> entries(app, clip, true));
    new Thread(copy, "parallax-clipboard").start();
    String refused;
    try {
      return copy.get(READ_BUDGET_MS, TimeUnit.MILLISECONDS).toArray(new String[0]);
    } catch (TimeoutException e) {
      refused = "its content took longer than " + READ_BUDGET_MS + " ms to read";
    } catch (ExecutionException e) {
      refused = String.valueOf(e.getCause());
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      refused = "the read was interrupted";
    }
    copy.cancel(true);
    List<String> entries = entries(app, clip, false);
    add(entries, "refused", refused);
    return entries.toArray(new String[0]);
  }

  /**
   * Makes {@code values[i]} (a String for {@code "text"} and {@code "file"}, a byte[] for an image) the clip's items,
   * images and files as content URIs of {@link ClipboardFileProvider}. Null once set; else why not, and the
   * clipboard is as it was.
   */
  static String write(Context context, String[] kinds, Object[] values) {
    if (context.getPackageManager().resolveContentProvider(ClipboardFileProvider.authority(context), 0) == null) {
      return "the app's manifest does not declare " + ClipboardFileProvider.class.getName();
    }
    List<ClipData.Item> items = new ArrayList<>();
    Set<String> types = new LinkedHashSet<>();
    Set<File> written = new HashSet<>();
    long left = MAX_BYTES;
    try {
      for (int i = 0; i < kinds.length; i++) {
        if (kinds[i].equals("text")) {
          items.add(new ClipData.Item((String) values[i]));
          types.add(ClipDescription.MIMETYPE_TEXT_PLAIN);
          continue;
        }
        File directory = newDirectory(ClipboardFileProvider.root(context));
        written.add(directory);
        File file;
        InputStream content;
        if (kinds[i].equals("file")) {
          File source = new File((String) values[i]);
          file = new File(directory, source.getName());
          content = new FileInputStream(source);
        } else {
          file = new File(directory, "image." + ClipboardFileProvider.extensionOf(kinds[i]));
          content = new ByteArrayInputStream((byte[]) values[i]);
        }
        try (InputStream in = content) {
          left = copy(in, file, left);
        }
        items.add(new ClipData.Item(ClipboardFileProvider.uriFor(context, file)));
        types.add(kinds[i].equals("file") ? ClipboardFileProvider.typeOf(file.getName()) : kinds[i]);
      }
      if (items.isEmpty()) return "there is nothing to write";
      ClipData clip =
          new ClipData(new ClipDescription("parallax", types.toArray(new String[0])), items.get(0));
      for (ClipData.Item item : items.subList(1, items.size())) clip.addItem(item);
      manager(context).setPrimaryClip(clip);
    } catch (IOException | RuntimeException e) {
      for (File directory : written) delete(directory);
      return String.valueOf(e.getMessage());
    }
    clearWritten(context, written);
    return null;
  }

  /** Deletes what earlier writes staged, but for `keep`: their clip is gone. */
  static void clearWritten(Context context, Set<File> keep) {
    File[] directories = ClipboardFileProvider.root(context).listFiles();
    if (directories == null) return;
    for (File directory : directories) {
      if (!keep.contains(directory)) delete(directory);
    }
  }

  // With `copyUris` false, the clip's text alone.
  private static List<String> entries(Context context, ClipData clip, boolean copyUris) {
    File root = new File(context.getCacheDir(), "parallax-clipboard/in");
    if (copyUris) deleteOld(root);
    List<String> entries = new ArrayList<>();
    long left = MAX_BYTES;
    for (int i = 0; i < clip.getItemCount(); i++) {
      ClipData.Item item = clip.getItemAt(i);
      CharSequence text = item.getText();
      if (text != null) add(entries, "text", text.toString());
      Uri uri = item.getUri();
      if (uri == null || !copyUris) continue;
      // Only content, as Flutter: a file: URI could name one of this app's own private files.
      if (!ContentResolver.SCHEME_CONTENT.equals(uri.getScheme())) {
        Log.w(TAG, "clipboard URI with scheme '" + uri.getScheme() + "' is unhandled");
        continue;
      }
      File directory = null;
      try {
        ContentResolver resolver = context.getContentResolver();
        String type = resolver.getType(uri);
        directory = newDirectory(root);
        File file = new File(directory, OpenedFiles.displayName(context, uri));
        try (InputStream in = resolver.openInputStream(uri)) {
          if (in == null) throw new IOException("the provider gave no content");
          left = copy(in, file, left);
        }
        if (type != null && type.startsWith("text/") && text == null && clip.getItemCount() == 1) {
          add(entries, "text", new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8));
        }
        boolean image = type != null && type.startsWith("image/") && type.indexOf('*') < 0;
        add(entries, image ? type : "file", file.getAbsolutePath());
      } catch (IOException | RuntimeException e) {
        if (directory != null) delete(directory);
        add(entries, "refused", "an item of " + uri.getAuthority() + ": " + e.getMessage());
      }
    }
    return entries;
  }

  private static boolean hasUri(ClipData clip) {
    for (int i = 0; i < clip.getItemCount(); i++) {
      if (clip.getItemAt(i).getUri() != null) return true;
    }
    return false;
  }

  private static void add(List<String> entries, String kind, String value) {
    entries.add(kind);
    entries.add(value);
  }

  // Copies all of `in` to `to` and answers what is left of the `left` bytes allowed.
  private static long copy(InputStream in, File to, long left) throws IOException {
    byte[] buffer = new byte[64 * 1024];
    try (OutputStream out = new FileOutputStream(to)) {
      for (int read; (read = in.read(buffer)) != -1; ) {
        left -= read;
        if (left < 0) {
          throw new IOException("over the limit of " + MAX_BYTES / (1024 * 1024) + " MiB");
        }
        if (Thread.currentThread().isInterrupted()) throw new InterruptedIOException("given up");
        out.write(buffer, 0, read);
      }
    }
    return left;
  }

  // A directory of its own for each copy, so each keeps its name.
  private static File newDirectory(File root) throws IOException {
    File directory = new File(root, UUID.randomUUID().toString());
    if (!directory.mkdirs()) throw new IOException("cannot create " + directory);
    return directory;
  }

  private static void deleteOld(File root) {
    File[] directories = root.listFiles();
    if (directories == null) return;
    long oldest = System.currentTimeMillis() - KEEP_MS;
    for (File directory : directories) {
      if (directory.lastModified() < oldest) delete(directory);
    }
  }

  // One directory of copies: files only inside.
  private static void delete(File directory) {
    File[] files = directory.listFiles();
    if (files != null) {
      for (File file : files) file.delete();
    }
    directory.delete();
  }

  private static ClipboardManager manager(Context context) {
    return (ClipboardManager) context.getSystemService(Context.CLIPBOARD_SERVICE);
  }
}
