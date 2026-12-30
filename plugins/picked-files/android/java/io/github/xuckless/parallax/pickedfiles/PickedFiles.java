// Ported from:
// - expo/expo packages/expo-file-system/android/src/main/java/expo/modules/filesystem/FilePickerContract.kt
//   (createIntent's ACTION_OPEN_DOCUMENT and ACTION_OPEN_DOCUMENT_TREE, parseResult's clipData or data and its
//   persistable permissions) @ d2df2f3537e8a45192fae2bf7a807238e4c3a02c. Copyright (c) 2015-present 650
//   Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE.
// - androidx/androidx documentfile/documentfile/src/main/java/androidx/documentfile/provider/TreeDocumentFile.java
//   (listFiles: the children URI and each child's document URI; createFile) @ androidx-main
//   404184e8aafcc3d2535e7c82ab3724d585b7ff79. Copyright 2018 The Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Changed: Kotlin to Java, a plain result listener, answers go to Rust; the permission is taken when the access is
// saved, not at the pick; one cursor per folder reads every column, where DocumentFile queries each item again.
// Added: the check of the system's limit of persisted grants, the existing name check before a make.
// Ledgers: third_party/expo/PORTED.md, third_party/androidx/PORTED.md.
package io.github.xuckless.parallax.pickedfiles;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.UriPermission;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.webkit.MimeTypeMap;
import io.github.xuckless.parallax.ParallaxActivity;
import io.github.xuckless.parallax.ParallaxActivityHost;
import java.io.ByteArrayOutputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Picked files and folders. {@code reply} is Rust's pointer, given back exactly once. {@code pick} and {@code call}
 * are called on the main thread; every query and copy runs on the worker.
 */
public final class PickedFiles {
    private PickedFiles() {}

    private static final int OPEN_DOCUMENT_CODE = 8611;
    private static final int OPEN_TREE_CODE = 8612;
    private static final int ACCESS = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
    private static final String[] COLUMNS = {
        Document.COLUMN_DOCUMENT_ID,
        Document.COLUMN_DISPLAY_NAME,
        Document.COLUMN_MIME_TYPE,
        Document.COLUMN_SIZE,
        Document.COLUMN_LAST_MODIFIED,
        Document.COLUMN_FLAGS,
    };

    /** One thread, so writes to a document never run into each other and calls are answered in order. */
    private static final ExecutorService worker = Executors.newSingleThreadExecutor();

    /** The one picker open, if any: the OS answers with a request code, not with who asked. Main thread only. */
    private static Pick pending;

    /** An error by the name Rust knows (src/android.rs). */
    private static final class Failure extends Exception {
        final String name;

        Failure(String name, String words) {
            super(words);
            this.name = name;
        }
    }

    private interface Work {
        /** Returns the JSON answer, the bytes read, or null. */
        Object run() throws Exception;
    }

    private static void answer(long reply, Work work) {
        worker.execute(() -> {
            String error = null;
            String text = "";
            byte[] bytes = null;
            try {
                Object done = work.run();
                if (done instanceof byte[]) bytes = (byte[]) done;
                else if (done != null) text = done.toString();
            } catch (Failure e) {
                error = e.name;
                text = e.getMessage();
            } catch (SecurityException e) {
                error = "access_gone";
            } catch (FileNotFoundException e) {
                error = "not_found";
            } catch (UnsupportedOperationException e) {
                error = "not_available";
            } catch (Exception | OutOfMemoryError e) {
                // Android's ExternalStorageProvider reports a missing document inside an IllegalArgumentException.
                String words = String.valueOf(e.getMessage());
                error = words.contains("FileNotFoundException") ? "not_found" : "os";
                text = words;
            }
            nativeAnswer(reply, error, text, bytes);
        });
    }

    /** ACTION_OPEN_DOCUMENT or ACTION_OPEN_DOCUMENT_TREE. A cancel answers an empty list. */
    public static void pick(Activity activity, long reply, boolean folder, boolean multiple, String[] filters) {
        if (pending != null) {
            nativeAnswer(reply, "os", "another picker is open", null);
            return;
        }
        Intent intent = new Intent(folder ? Intent.ACTION_OPEN_DOCUMENT_TREE : Intent.ACTION_OPEN_DOCUMENT);
        intent.addFlags(ACCESS | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        if (folder) {
            intent.addFlags(Intent.FLAG_GRANT_PREFIX_URI_PERMISSION);
        } else {
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
            String[] types = mimeTypes(filters);
            intent.setType(types.length == 1 ? types[0] : "*/*");
            if (types.length > 1) intent.putExtra(Intent.EXTRA_MIME_TYPES, types);
        }
        Pick pick = new Pick(ParallaxActivityHost.of(activity), activity.getApplicationContext(), reply, folder);
        try {
            pick.host.startActivityForResult(intent, pick.code());
        } catch (ActivityNotFoundException e) {
            nativeAnswer(reply, "not_available", "this device has no file picker", null);
            return;
        }
        pending = pick;
        pick.host.addActivityResultListener(pick);
        pick.host.addOnDestroyListener(pick);
    }

    /** MIME types of `filters` (MIME types and extensions). An extension Android has no type for offers every file. */
    private static String[] mimeTypes(String[] filters) {
        Set<String> types = new LinkedHashSet<>();
        for (String filter : filters) {
            String type = filter.contains("/") ? filter : MimeTypeMap.getSingleton().getMimeTypeFromExtension(filter);
            if (type == null) return new String[] {"*/*"};
            types.add(type);
        }
        return types.isEmpty() ? new String[] {"*/*"} : types.toArray(new String[0]);
    }

    private static final class Pick
            implements ParallaxActivity.ActivityResultListener, ParallaxActivity.OnDestroyListener {
        final ParallaxActivityHost host;
        private final Context context;
        private final long reply;
        private final boolean folder;

        Pick(ParallaxActivityHost host, Context context, long reply, boolean folder) {
            this.host = host;
            this.context = context;
            this.reply = reply;
            this.folder = folder;
        }

        int code() {
            return folder ? OPEN_TREE_CODE : OPEN_DOCUMENT_CODE;
        }

        private void close() {
            pending = null;
            host.removeActivityResultListener(this);
            host.removeOnDestroyListener(this);
        }

        @Override
        public boolean onActivityResult(int requestCode, int resultCode, Intent data) {
            if (requestCode != code()) return false;
            close();
            List<Uri> picked = new ArrayList<>();
            if (resultCode == Activity.RESULT_OK && data != null) {
                if (data.getClipData() != null) {
                    for (int i = 0; i < data.getClipData().getItemCount(); i++) {
                        picked.add(data.getClipData().getItemAt(i).getUri());
                    }
                } else if (data.getData() != null) {
                    picked.add(data.getData());
                }
            }
            int grant = data == null ? 0 : data.getFlags() & ACCESS;
            answer(reply, () -> {
                JSONArray items = new JSONArray();
                for (Uri uri : picked) {
                    Uri document = folder
                            ? DocumentsContract.buildDocumentUriUsingTree(uri, DocumentsContract.getTreeDocumentId(uri))
                            : uri;
                    items.put(item(context.getContentResolver(), document, grant));
                }
                return items;
            });
            return true;
        }

        @Override
        public void onDestroy() {
            close();
            nativeAnswer(reply, null, "[]", null);
        }
    }

    /**
     * One operation on `uri`. `argument` is the new name of make_file and make_folder; `grant` is the read and write
     * flags the location was given; `bytes` is what write writes.
     */
    public static void call(Context context, long reply, String name, String uri, String argument, int grant, byte[] bytes) {
        Context app = context.getApplicationContext();
        answer(reply, () -> run(app.getContentResolver(), name, Uri.parse(uri), argument, grant, bytes));
    }

    private static Object run(ContentResolver resolver, String name, Uri uri, String argument, int grant, byte[] bytes)
            throws Exception {
        switch (name) {
            case "open":
                return open(resolver, uri);
            case "save":
                save(resolver, uri, grant);
                return null;
            case "forget":
                forget(resolver, uri);
                return null;
            case "details":
                return details(resolver, uri, grant);
            case "read":
                return read(resolver, uri);
            case "write":
                write(resolver, uri, bytes);
                return null;
            case "list":
                return list(resolver, uri, grant);
            case "make_file": {
                int dot = argument.lastIndexOf('.');
                String type = dot < 0 ? null
                        : MimeTypeMap.getSingleton().getMimeTypeFromExtension(argument.substring(dot + 1).toLowerCase(java.util.Locale.ROOT));
                return make(resolver, uri, type == null ? "application/octet-stream" : type, argument, grant);
            }
            case "make_folder":
                return make(resolver, uri, Document.MIME_TYPE_DIR, argument, grant);
            case "delete":
                if (!DocumentsContract.deleteDocument(resolver, uri)) throw new Failure("os", "the provider did not delete it");
                return null;
            default:
                throw new Failure("os", "unknown call");
        }
    }

    /** Whether `uri` is a document inside a picked folder, or the folder itself. */
    private static boolean inTree(Uri uri) {
        List<String> path = uri.getPathSegments();
        return path.size() >= 2 && "tree".equals(path.get(0));
    }

    /** The URI the grant is on: the folder's tree for anything inside it, else the document. */
    private static Uri granted(Uri uri) {
        return inTree(uri)
                ? DocumentsContract.buildTreeDocumentUri(uri.getAuthority(), DocumentsContract.getTreeDocumentId(uri))
                : uri;
    }

    private static UriPermission persisted(ContentResolver resolver, Uri granted) {
        for (UriPermission permission : resolver.getPersistedUriPermissions()) {
            if (permission.getUri().equals(granted)) return permission;
        }
        return null;
    }

    private static int flags(UriPermission permission) {
        return (permission.isReadPermission() ? Intent.FLAG_GRANT_READ_URI_PERMISSION : 0)
                | (permission.isWritePermission() ? Intent.FLAG_GRANT_WRITE_URI_PERMISSION : 0);
    }

    private static Object open(ContentResolver resolver, Uri uri) throws Exception {
        UriPermission permission = persisted(resolver, granted(uri));
        if (permission == null || !permission.isReadPermission()) throw new Failure("access_gone", "");
        try {
            return new JSONArray().put(item(resolver, uri, flags(permission)));
        } catch (FileNotFoundException e) {
            throw new Failure("access_gone", "");
        }
    }

    private static void save(ContentResolver resolver, Uri uri, int grant) throws Failure {
        Uri root = granted(uri);
        // Android 11 raised the limit from 128 to 512. Over it, the system drops the oldest grant without a word.
        int limit = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ? 512 : 128;
        if (persisted(resolver, root) == null && resolver.getPersistedUriPermissions().size() >= limit) {
            throw new Failure("os", "Android keeps at most " + limit + " saved files and folders per app: forget one first");
        }
        try {
            resolver.takePersistableUriPermission(root, grant);
        } catch (SecurityException e) {
            throw new Failure("os", "Android gave no access to this that outlives the run");
        }
    }

    // A document inside a folder has no grant of its own: releasing the folder's would end the folder's saved access.
    private static void forget(ContentResolver resolver, Uri uri) {
        if (inTree(uri) && !DocumentsContract.getDocumentId(uri).equals(DocumentsContract.getTreeDocumentId(uri))) {
            return;
        }
        UriPermission permission = persisted(resolver, granted(uri));
        if (permission != null) resolver.releasePersistableUriPermission(permission.getUri(), flags(permission));
    }

    /** The document's row, on its first column set; a missing one is a FileNotFoundException. */
    private static Cursor row(ContentResolver resolver, Uri document) throws FileNotFoundException {
        Cursor cursor = resolver.query(document, COLUMNS, null, null, null);
        if (cursor != null && cursor.moveToFirst()) return cursor;
        if (cursor != null) cursor.close();
        throw new FileNotFoundException(document.toString());
    }

    private static JSONObject item(ContentResolver resolver, Uri document, int grant)
            throws FileNotFoundException, JSONException {
        try (Cursor cursor = row(resolver, document)) {
            return item(document, cursor.getString(1), cursor.getString(2), grant);
        }
    }

    private static JSONObject item(Uri document, String name, String type, int grant) throws JSONException {
        return new JSONObject()
                .put("uri", document.toString())
                .put("name", name == null ? String.valueOf(document.getLastPathSegment()) : name)
                .put("folder", Document.MIME_TYPE_DIR.equals(type))
                .put("grant", grant);
    }

    private static Object details(ContentResolver resolver, Uri uri, int grant) throws Exception {
        try (Cursor cursor = row(resolver, uri)) {
            String type = cursor.getString(2);
            boolean folder = Document.MIME_TYPE_DIR.equals(type);
            int can = folder ? Document.FLAG_DIR_SUPPORTS_CREATE : Document.FLAG_SUPPORTS_WRITE;
            JSONObject out = new JSONObject()
                    .put("writable", (grant & Intent.FLAG_GRANT_WRITE_URI_PERMISSION) != 0 && (cursor.getInt(5) & can) != 0);
            if (!folder && !cursor.isNull(3)) out.put("size", cursor.getLong(3));
            if (!folder && type != null) out.put("mime", type);
            if (!cursor.isNull(4) && cursor.getLong(4) > 0) out.put("modified", cursor.getLong(4));
            return out;
        }
    }

    private static Object read(ContentResolver resolver, Uri uri) throws Exception {
        ParcelFileDescriptor file = resolver.openFileDescriptor(uri, "r");
        if (file == null) throw new Failure("os", "the provider gave no file");
        try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(file)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[65536];
            for (int read = in.read(buffer); read >= 0; read = in.read(buffer)) out.write(buffer, 0, read);
            return out.toByteArray();
        }
    }

    // "wt" empties the document first: the storage access framework cannot replace one in a single step.
    private static void write(ContentResolver resolver, Uri uri, byte[] bytes) throws Failure, IOException {
        ParcelFileDescriptor file = resolver.openFileDescriptor(uri, "wt");
        if (file == null) throw new Failure("os", "the provider gave no file");
        try (OutputStream out = new ParcelFileDescriptor.AutoCloseOutputStream(file)) {
            out.write(bytes);
        }
    }

    private static Cursor children(ContentResolver resolver, Uri folder) throws FileNotFoundException {
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(folder, DocumentsContract.getDocumentId(folder));
        Cursor cursor = resolver.query(children, COLUMNS, null, null, null);
        if (cursor == null) throw new FileNotFoundException(folder.toString());
        return cursor;
    }

    private static Object list(ContentResolver resolver, Uri folder, int grant) throws Exception {
        JSONArray items = new JSONArray();
        try (Cursor cursor = children(resolver, folder)) {
            while (cursor.moveToNext()) {
                Uri document = DocumentsContract.buildDocumentUriUsingTree(folder, cursor.getString(0));
                items.put(item(document, cursor.getString(1), cursor.getString(2), grant));
            }
        }
        return items;
    }

    // Providers rename rather than refuse ("name (1)"), so the names are looked at first.
    private static Object make(ContentResolver resolver, Uri folder, String type, String name, int grant)
            throws Exception {
        try (Cursor cursor = children(resolver, folder)) {
            while (cursor.moveToNext()) {
                if (name.equals(cursor.getString(1))) throw new Failure("already_exists", "");
            }
        }
        Uri made = DocumentsContract.createDocument(resolver, folder, type, name);
        if (made == null) throw new Failure("os", "the provider could not make it");
        return new JSONArray().put(item(resolver, made, grant));
    }

    private static native void nativeAnswer(long reply, String errorName, String text, byte[] bytes);
}
