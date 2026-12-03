// Ported from androidx/androidx
// core/core/src/main/java/androidx/core/content/FileProvider.java @ androidx-main
// 404184e8aafcc3d2535e7c82ab3724d585b7ff79 (androidx.core 1.21.0-alpha01).
// Copyright (C) 2013 The Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Parallax changes: package; the one root (cache/parallax-share, SHARE_ROOT) is built in code
// (getPathStrategy) instead of parsed from the android.support.FILE_PROVIDER_PATHS meta-data XML,
// since a plugin cannot ship resources; so the static strategy cache goes too (a strategy is one
// HashMap entry); androidx annotations and ObjectsCompat dropped. Dropped: the XML parsing
// (parsePathStrategy, getFileProviderPathsMetaData, the TAG_ and ATTR_ constants, the resource id
// constructor), getTypeAnonymous. Kept as AndroidX has them: getUriForFile, query, getType,
// openFile, delete, the refused insert and update, attachInfo's security checks, and
// SimplePathStrategy. Ledger: third_party/androidx/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.text.TextUtils;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.HashMap;
import java.util.Map;

/**
 * FileProvider is a special subclass of {@link ContentProvider} that facilitates secure sharing of
 * files associated with an app by creating a <code>content://</code> {@link Uri} for a file
 * instead of a <code>file:///</code> {@link Uri}. Parallax's serves the files under {@link
 * #SHARE_ROOT} in the app's cache, at the authority {@link #authority}.
 */
public class FileProvider extends ContentProvider {
    private static final String[] COLUMNS = {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};

    /** Parallax: the one root, a directory of the app's cache, and its tag in the URIs. */
    public static final String SHARE_ROOT = "parallax-share";

    private static final String DISPLAYNAME_FIELD = "displayName";

    private final Object mLock = new Object();
    private String mAuthority;
    // Do NOT access directly! Use getLocalPathStrategy() instead.
    private PathStrategy mLocalPathStrategy;

    /** Parallax: the authority android/application.xml declares (${applicationId} + suffix). */
    public static String authority(Context context) {
        return context.getPackageName() + ".parallax.fileprovider";
    }

    /** Parallax: the directory whose files this provider serves. */
    public static File shareRoot(Context context) {
        return new File(context.getCacheDir(), SHARE_ROOT);
    }

    /**
     * Return a content URI for a given {@link File}. Specific temporary permissions for the content
     * URI can be set with {@link Context#grantUriPermission(String, Uri, int)}, or added to an
     * {@link android.content.Intent} by calling setData() and then setFlags().
     *
     * @throws IllegalArgumentException When the given {@link File} is outside the paths supported by
     *     the provider.
     */
    public static Uri getUriForFile(Context context, String authority, File file) {
        final PathStrategy strategy = getPathStrategy(context, authority);
        return strategy.getUriForFile(file);
    }

    /**
     * Return a content URI for a given {@link File}, with a display name for the file that
     * receiving apps read from {@link OpenableColumns#DISPLAY_NAME}.
     */
    public static Uri getUriForFile(Context context, String authority, File file,
            String displayName) {
        Uri uri = getUriForFile(context, authority, file);
        return uri.buildUpon().appendQueryParameter(DISPLAYNAME_FIELD, displayName).build();
    }

    // Parallax: the root is built in code (see the header).
    private static PathStrategy getPathStrategy(Context context, String authority) {
        final SimplePathStrategy strat = new SimplePathStrategy(authority);
        strat.addRoot(SHARE_ROOT, shareRoot(context));
        return strat;
    }

    private static int modeToMode(String mode) {
        int modeBits;
        if ("r".equals(mode)) {
            modeBits = ParcelFileDescriptor.MODE_READ_ONLY;
        } else if ("w".equals(mode) || "wt".equals(mode)) {
            modeBits = ParcelFileDescriptor.MODE_WRITE_ONLY | ParcelFileDescriptor.MODE_CREATE
                    | ParcelFileDescriptor.MODE_TRUNCATE;
        } else if ("wa".equals(mode)) {
            modeBits = ParcelFileDescriptor.MODE_WRITE_ONLY | ParcelFileDescriptor.MODE_CREATE
                    | ParcelFileDescriptor.MODE_APPEND;
        } else if ("rw".equals(mode)) {
            modeBits = ParcelFileDescriptor.MODE_READ_WRITE | ParcelFileDescriptor.MODE_CREATE;
        } else if ("rwt".equals(mode)) {
            modeBits = ParcelFileDescriptor.MODE_READ_WRITE | ParcelFileDescriptor.MODE_CREATE
                    | ParcelFileDescriptor.MODE_TRUNCATE;
        } else {
            throw new IllegalArgumentException("Invalid mode: " + mode);
        }
        return modeBits;
    }

    private static String[] copyOf(String[] original, int newLength) {
        final String[] result = new String[newLength];
        System.arraycopy(original, 0, result, 0, newLength);
        return result;
    }

    private static Object[] copyOf(Object[] original, int newLength) {
        final Object[] result = new Object[newLength];
        System.arraycopy(original, 0, result, 0, newLength);
        return result;
    }

    private static String removeTrailingSlash(String path) {
        if (path.length() > 0 && path.charAt(path.length() - 1) == '/') {
            return path.substring(0, path.length() - 1);
        } else {
            return path;
        }
    }

    /** The default FileProvider implementation does not need to be initialized. */
    @Override
    public boolean onCreate() {
        return true;
    }

    /**
     * After the FileProvider is instantiated, this method is called to provide the system with
     * information about the provider.
     */
    @SuppressWarnings("StringSplitter")
    @Override
    public void attachInfo(Context context, ProviderInfo info) {
        super.attachInfo(context, info);

        // Check our security attributes.
        if (info.exported) {
            // Our intent here is to help application developers to avoid *accidentally* opening up
            // this provider to the "world" which may lead to vulnerabilities in their applications.
            throw new SecurityException("Provider must not be exported");
        }
        if (!info.grantUriPermissions) {
            throw new SecurityException("Provider must grant uri permissions");
        }
        if (info.authority == null || info.authority.trim().isEmpty()) {
            throw new SecurityException("Provider must have a non-empty authority");
        }

        final String authority = info.authority.split(";")[0];
        synchronized (mLock) {
            mAuthority = authority;
        }
    }

    /**
     * Use a content URI returned by {@link #getUriForFile(Context, String, File) getUriForFile()} to
     * get information about a file managed by the FileProvider: {@link OpenableColumns#DISPLAY_NAME}
     * and {@link OpenableColumns#SIZE}.
     */
    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs,
            String sortOrder) {
        // ContentProvider has already checked granted permissions
        final File file = getLocalPathStrategy().getFileForUri(uri);
        String displayName = uri.getQueryParameter(DISPLAYNAME_FIELD);

        if (projection == null) {
            projection = COLUMNS;
        }

        String[] cols = new String[projection.length];
        Object[] values = new Object[projection.length];
        int i = 0;
        for (String col : projection) {
            if (OpenableColumns.DISPLAY_NAME.equals(col)) {
                cols[i] = OpenableColumns.DISPLAY_NAME;
                values[i++] = (displayName == null) ? file.getName() : displayName;
            } else if (OpenableColumns.SIZE.equals(col)) {
                cols[i] = OpenableColumns.SIZE;
                values[i++] = file.length();
            }
        }

        cols = copyOf(cols, i);
        values = copyOf(values, i);

        final MatrixCursor cursor = new MatrixCursor(cols, 1);
        cursor.addRow(values);
        return cursor;
    }

    /**
     * Returns the MIME type of a content URI returned by {@link #getUriForFile(Context, String,
     * File) getUriForFile()}: from the file extension, else application/octet-stream.
     */
    @Override
    public String getType(Uri uri) {
        // ContentProvider has already checked granted permissions
        final File file = getLocalPathStrategy().getFileForUri(uri);

        final int lastDot = file.getName().lastIndexOf('.');
        if (lastDot >= 0) {
            final String extension = file.getName().substring(lastDot + 1);
            final String mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension);
            if (mime != null) {
                return mime;
            }
        }

        return "application/octet-stream";
    }

    /** By default, this method throws an {@link UnsupportedOperationException}. */
    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException("No external inserts");
    }

    /** By default, this method throws an {@link UnsupportedOperationException}. */
    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException("No external updates");
    }

    /** Deletes the file associated with the specified content URI. */
    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        // ContentProvider has already checked granted permissions
        final File file = getLocalPathStrategy().getFileForUri(uri);
        return file.delete() ? 1 : 0;
    }

    /** By default, FileProvider automatically returns the {@link ParcelFileDescriptor} for a file. */
    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        // ContentProvider has already checked granted permissions
        final File file = getLocalPathStrategy().getFileForUri(uri);
        final int fileMode = modeToMode(mode);
        return ParcelFileDescriptor.open(file, fileMode);
    }

    private PathStrategy getLocalPathStrategy() {
        synchronized (mLock) {
            if (mAuthority == null) {
                throw new NullPointerException("mAuthority is null. Did you override attachInfo and "
                        + "did not call super.attachInfo()?");
            }

            if (mLocalPathStrategy == null) {
                mLocalPathStrategy = getPathStrategy(getContext(), mAuthority);
            }
            return mLocalPathStrategy;
        }
    }

    /** Strategy for mapping between {@link File} and {@link Uri}. */
    interface PathStrategy {
        /** Return a {@link Uri} that represents the given {@link File}. */
        Uri getUriForFile(File file);

        /** Return a {@link File} that represents the given {@link Uri}. */
        File getFileForUri(Uri uri);
    }

    /**
     * Strategy that provides access to files living under a narrow allowed list of filesystem
     * roots. It will throw {@link SecurityException} if callers try accessing files outside the
     * configured roots.
     */
    static class SimplePathStrategy implements PathStrategy {
        private final String mAuthority;
        private final HashMap<String, File> mRoots = new HashMap<>();

        SimplePathStrategy(String authority) {
            mAuthority = authority;
        }

        /**
         * Add a mapping from a name to a filesystem root. The provider only offers access to files
         * that live under configured roots.
         */
        void addRoot(String name, File root) {
            if (TextUtils.isEmpty(name)) {
                throw new IllegalArgumentException("Name must not be empty");
            }

            try {
                // Resolve to canonical path to keep path checking fast
                root = root.getCanonicalFile();
            } catch (IOException e) {
                throw new IllegalArgumentException("Failed to resolve canonical path for " + root,
                        e);
            }

            mRoots.put(name, root);
        }

        @Override
        public Uri getUriForFile(File file) {
            String path;
            try {
                path = file.getCanonicalPath();
            } catch (IOException e) {
                throw new IllegalArgumentException("Failed to resolve canonical path for " + file);
            }

            // Find the most-specific root path
            Map.Entry<String, File> mostSpecific = null;
            for (Map.Entry<String, File> root : mRoots.entrySet()) {
                final String rootPath = root.getValue().getPath();
                if (belongsToRoot(path, rootPath) && (mostSpecific == null
                        || rootPath.length() > mostSpecific.getValue().getPath().length())) {
                    mostSpecific = root;
                }
            }

            if (mostSpecific == null) {
                throw new IllegalArgumentException(
                        "Failed to find configured root that contains " + path);
            }

            // Start at first char of path under root
            final String rootPath = mostSpecific.getValue().getPath();
            if (rootPath.endsWith("/")) {
                path = path.substring(rootPath.length());
            } else {
                path = path.substring(rootPath.length() + 1);
            }

            // Encode the tag and path separately
            path = Uri.encode(mostSpecific.getKey()) + '/' + Uri.encode(path, "/");
            return new Uri.Builder().scheme("content").authority(mAuthority).encodedPath(
                    path).build();
        }

        @Override
        public File getFileForUri(Uri uri) {
            String path = uri.getEncodedPath();

            final int splitIndex = path.indexOf('/', 1);
            if (splitIndex == -1) {
                // If the URI is trying to access a root path (e.g. content://authority/tag)
                // there will be no trailing slash in `path`, returning root paths is not allowed.
                throw new IllegalArgumentException("Unable to find path from root: " + uri);
            }
            final String tag = Uri.decode(path.substring(1, splitIndex));
            path = Uri.decode(path.substring(splitIndex + 1));

            final File root = mRoots.get(tag);
            if (root == null) {
                throw new IllegalArgumentException("Unable to find configured root for " + uri);
            }

            File file = new File(root, path);
            try {
                file = file.getCanonicalFile();
            } catch (IOException e) {
                throw new IllegalArgumentException("Failed to resolve canonical path for " + file);
            }

            if (!belongsToRoot(file.getPath(), root.getPath())) {
                throw new SecurityException("Resolved path jumped beyond configured root");
            }

            return file;
        }

        private boolean belongsToRoot(String filePath, String rootPath) {
            // Both `filePath` and `rootPath` are typically gained via methods (e.g.
            // `getCanonicalPath`) which strip trailing slashes already. However this may not
            // always be true in the future, so retain this defensive check.
            filePath = removeTrailingSlash(filePath);
            rootPath = removeTrailingSlash(rootPath);

            // The `filePath` _must_ reside as a descendant of the `rootPath`
            return filePath.startsWith(rootPath + '/');
        }
    }
}
