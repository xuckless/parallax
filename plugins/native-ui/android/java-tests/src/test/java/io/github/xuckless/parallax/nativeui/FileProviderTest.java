// Ported from androidx/androidx
// core/core/src/androidTest/java/androidx/core/content/FileProviderTest.java @ androidx-main
// 404184e8aafcc3d2535e7c82ab3724d585b7ff79 (androidx.core 1.21.0-alpha01).
// Copyright (C) 2013 The Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Parallax changes: package; an instrumentation test run on Robolectric; the provider is built in
// the test (Robolectric.buildContentProvider) at the plugin's authority, and the staged files sit
// in its one root (cache/parallax-share) instead of the files dir the test's XML declared.
// Kept, 21 of 25 cases: the twelve testStrategy* cases (verbatim), testQueryProjectionNull,
// testQueryProjectionOrder, testQueryExtraColumn, testQueryDisplayName, testReadFile,
// testReadFileWithCustomDisplayName, testWriteFile, testWriteMissingFile, testDelete. Dropped:
// testMetaDataTargets, testAdditionalAuthority, testNonExistentAuthority, testExplicitResourceId
// (the meta-data XML and its resource id are not ported). Ledger: third_party/androidx/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import static android.provider.OpenableColumns.DISPLAY_NAME;
import static android.provider.OpenableColumns.SIZE;
import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.fail;

import android.content.ContentResolver;
import android.content.Context;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.net.Uri;
import android.os.Environment;
import androidx.test.core.app.ApplicationProvider;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import io.github.xuckless.parallax.nativeui.FileProvider.SimplePathStrategy;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;

@RunWith(AndroidJUnit4.class)
public class FileProviderTest {
    private static final String TEST_FILE = "file.test";
    private static final byte[] TEST_DATA = new byte[]{(byte) 0xf0, 0x00, 0x0d};
    private static final byte[] TEST_DATA_ALT = new byte[]{(byte) 0x33, 0x66};
    private static final String TEST_FILE_DISPLAY_NAME = "Test Display Name";

    private ContentResolver mResolver;
    private Context mContext;
    private String mAuthority;

    private static File buildPath(File base, String... segments) {
        File cur = base;
        for (String segment : segments) {
            if (cur == null) {
                cur = new File(segment);
            } else {
                cur = new File(cur, segment);
            }
        }
        return cur;
    }

    /**
     * Closes 'closeable', ignoring any checked exceptions. Does nothing if 'closeable' is null.
     */
    private static void closeQuietly(AutoCloseable closeable) {
        if (closeable != null) {
            try {
                closeable.close();
            } catch (RuntimeException rethrown) {
                throw rethrown;
            } catch (Exception ignored) {
            }
        }
    }

    /**
     * Returns a byte[] containing the remainder of 'in', closing it when done.
     */
    private static byte[] readFully(InputStream in) throws IOException {
        try {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[1024];
            int count;
            while ((count = in.read(buffer)) != -1) {
                bytes.write(buffer, 0, count);
            }
            return bytes.toByteArray();
        } finally {
            in.close();
        }
    }

    @Before
    public void setup() throws Exception {
        mContext = ApplicationProvider.getApplicationContext();
        mResolver = mContext.getContentResolver();
        // Parallax: the provider as android/application.xml declares it.
        mAuthority = FileProvider.authority(mContext);
        ProviderInfo info = new ProviderInfo();
        info.authority = mAuthority;
        info.exported = false;
        info.grantUriPermissions = true;
        Robolectric.buildContentProvider(FileProvider.class).create(info);
        FileProvider.shareRoot(mContext).mkdirs();
    }

    @Test
    public void testStrategyUriSimple() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", mContext.getFilesDir());

        File file = buildPath(mContext.getFilesDir(), "file.test");
        assertEquals("content://authority/tag/file.test", strat.getUriForFile(file).toString());

        file = buildPath(mContext.getFilesDir(), "subdir", "file.test");
        assertEquals("content://authority/tag/subdir/file.test",
                strat.getUriForFile(file).toString());

        file = buildPath(Environment.getExternalStorageDirectory(), "file.test");
        try {
            strat.getUriForFile(file);
            fail("somehow got uri for file outside roots?");
        } catch (IllegalArgumentException e) {
        }
    }

    @Test
    public void testStrategyUriJumpOutside() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", mContext.getFilesDir());

        File file = buildPath(mContext.getFilesDir(), "..", "file.test");
        try {
            strat.getUriForFile(file);
            fail("file escaped!");
        } catch (IllegalArgumentException e) {
        }
    }

    @Test
    public void testStrategyUriRootPathShouldNotBeReturned() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", buildPath(mContext.getFilesDir(), "tag"));

        File file = buildPath(mContext.getFilesDir(), "tag");
        try {
            strat.getUriForFile(file);
            fail("root path returned");
        } catch (IllegalArgumentException e) {
        }
    }

    @Test
    public void testStrategyUriRootPathShouldNotBeReturnedUsingPathTraversal() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("my_tag", buildPath(mContext.getFilesDir(), "tag"));

        File file = buildPath(mContext.getFilesDir(), "my_tag", "..", "tag");
        try {
            strat.getUriForFile(file);
            fail("root path returned");
        } catch (IllegalArgumentException e) {
        }
    }

    @Test
    public void testStrategyUriShortestRoot() throws Exception {
        SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag1", mContext.getFilesDir());
        strat.addRoot("tag2", new File("/"));

        File file = buildPath(mContext.getFilesDir(), "file.test");
        assertEquals("content://authority/tag1/file.test", strat.getUriForFile(file).toString());

        strat = new SimplePathStrategy("authority");
        strat.addRoot("tag1", new File("/"));
        strat.addRoot("tag2", mContext.getFilesDir());

        file = buildPath(mContext.getFilesDir(), "file.test");
        assertEquals("content://authority/tag2/file.test", strat.getUriForFile(file).toString());
    }

    @Test
    public void testStrategyFileSimple() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", mContext.getFilesDir());

        File expectedRoot = mContext.getFilesDir().getCanonicalFile();
        File file = buildPath(expectedRoot, "file.test");
        assertEquals(file.getPath(),
                strat.getFileForUri(Uri.parse("content://authority/tag/file.test")).getPath());

        file = buildPath(expectedRoot, "subdir", "file.test");
        assertEquals(file.getPath(), strat.getFileForUri(
                Uri.parse("content://authority/tag/subdir/file.test")).getPath());
    }

    @Test
    public void testStrategyFileJumpOutside() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", mContext.getFilesDir());

        try {
            strat.getFileForUri(Uri.parse("content://authority/tag/../file.test"));
            fail("file escaped!");
        } catch (SecurityException e) {
        }
    }

    @Test
    public void testStrategyRootFolderShouldNotBeReturnedAsFileDirectly() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", buildPath(mContext.getFilesDir(), "tag"));

        try {
            strat.getFileForUri(Uri.parse("content://authority/tag"));
            fail("root folder returned");
        } catch (IllegalArgumentException e) {
        }
    }

    @Test
    public void testStrategyRootFolderShouldNotBeReturnedAsFileUsingPathTraversal()
            throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("my_tag", buildPath(mContext.getFilesDir(), "tag"));

        try {
            strat.getFileForUri(Uri.parse("content://authority/my_tag/../tag"));
            fail("root folder returned");
        } catch (SecurityException e) {
        }
    }

    @Test
    public void testStrategyEscaping() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("t/g", mContext.getFilesDir());

        File expectedRoot = mContext.getFilesDir().getCanonicalFile();
        File file = buildPath(expectedRoot, "lol\"wat?foo&bar", "wat.txt");
        final String expected = "content://authority/t%2Fg/lol%22wat%3Ffoo%26bar/wat.txt";

        assertEquals(expected, strat.getUriForFile(file).toString());
        assertEquals(file.getPath(), strat.getFileForUri(Uri.parse(expected)).getPath());
    }

    @Test
    public void testStrategyExtraParams() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", mContext.getFilesDir());

        File expectedRoot = mContext.getFilesDir().getCanonicalFile();
        File file = buildPath(expectedRoot, "file.txt");
        assertEquals(file.getPath(), strat.getFileForUri(
                Uri.parse("content://authority/tag/file.txt?extra=foo")).getPath());
    }

    @Test
    public void testStrategyExtraSeparators() throws Exception {
        final SimplePathStrategy strat = new SimplePathStrategy("authority");
        strat.addRoot("tag", mContext.getFilesDir());

        // When canonicalized, the path separators are trimmed
        File inFile = new File(mContext.getFilesDir(), "//foo//bar//");
        File expectedRoot = mContext.getFilesDir().getCanonicalFile();
        File outFile = new File(expectedRoot, "/foo/bar");
        final String expected = "content://authority/tag/foo/bar";

        assertEquals(expected, strat.getUriForFile(inFile).toString());
        assertEquals(outFile.getPath(), strat.getFileForUri(Uri.parse(expected)).getPath());
    }

    @Test
    public void testQueryProjectionNull() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA);

        // Verify that null brings out default columns
        Cursor cursor = mResolver.query(uri, null, null, null, null);
        try {
            assertEquals(1, cursor.getCount());
            cursor.moveToFirst();
            assertEquals(TEST_FILE, cursor.getString(cursor.getColumnIndex(DISPLAY_NAME)));
            assertEquals(TEST_DATA.length, cursor.getLong(cursor.getColumnIndex(SIZE)));
        } finally {
            cursor.close();
        }
    }

    @Test
    public void testQueryProjectionOrder() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA);

        // Verify that swapped order works
        Cursor cursor = mResolver.query(uri, new String[]{SIZE, DISPLAY_NAME}, null, null, null);
        try {
            assertEquals(1, cursor.getCount());
            cursor.moveToFirst();
            assertEquals(TEST_DATA.length, cursor.getLong(0));
            assertEquals(TEST_FILE, cursor.getString(1));
        } finally {
            cursor.close();
        }

        cursor = mResolver.query(uri, new String[]{DISPLAY_NAME, SIZE}, null, null, null);
        try {
            assertEquals(1, cursor.getCount());
            cursor.moveToFirst();
            assertEquals(TEST_FILE, cursor.getString(0));
            assertEquals(TEST_DATA.length, cursor.getLong(1));
        } finally {
            cursor.close();
        }
    }

    @Test
    public void testQueryExtraColumn() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA);

        // Verify that extra column doesn't gook things up
        Cursor cursor = mResolver.query(uri, new String[]{SIZE, "foobar", DISPLAY_NAME}, null, null,
                null);
        try {
            assertEquals(1, cursor.getCount());
            cursor.moveToFirst();
            assertEquals(TEST_DATA.length, cursor.getLong(0));
            assertEquals(TEST_FILE, cursor.getString(1));
        } finally {
            cursor.close();
        }
    }

    @Test
    public void testQueryDisplayName() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA, TEST_FILE_DISPLAY_NAME);

        Cursor cursor = mResolver.query(uri, null, null, null, null);
        try {
            cursor.moveToFirst();
            assertEquals(TEST_FILE_DISPLAY_NAME,
                    cursor.getString(cursor.getColumnIndex(DISPLAY_NAME)));
        } finally {
            cursor.close();
        }
    }

    @Test
    public void testReadFile() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA);

        assertContentsEquals(TEST_DATA, uri);
    }

    @Test
    public void testReadFileWithCustomDisplayName() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA, TEST_FILE_DISPLAY_NAME);

        assertContentsEquals(TEST_DATA, uri);
    }

    @Test
    public void testWriteFile() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA);

        assertContentsEquals(TEST_DATA, uri);

        final OutputStream out = mResolver.openOutputStream(uri);
        try {
            out.write(TEST_DATA_ALT);
        } finally {
            closeQuietly(out);
        }

        assertContentsEquals(TEST_DATA_ALT, uri);
    }

    @Test
    public void testWriteMissingFile() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, null);

        try {
            assertContentsEquals(new byte[0], uri);
            fail("Somehow read missing file?");
        } catch (FileNotFoundException e) {
        }

        final OutputStream out = mResolver.openOutputStream(uri);
        try {
            out.write(TEST_DATA_ALT);
        } finally {
            closeQuietly(out);
        }

        assertContentsEquals(TEST_DATA_ALT, uri);
    }

    @Test
    public void testDelete() throws Exception {
        final File file = new File(FileProvider.shareRoot(mContext), TEST_FILE);
        final Uri uri = stageFileAndGetUri(file, TEST_DATA);

        assertContentsEquals(TEST_DATA, uri);

        assertEquals(1, mResolver.delete(uri, null, null));
        assertEquals(0, mResolver.delete(uri, null, null));

        try {
            assertContentsEquals(new byte[0], uri);
            fail("Somehow read missing file?");
        } catch (FileNotFoundException e) {
        }
    }

    private void assertContentsEquals(byte[] expected, Uri actual) throws Exception {
        final InputStream in = mResolver.openInputStream(actual);
        try {
            assertArrayEquals(expected, readFully(in));
        } finally {
            closeQuietly(in);
        }
    }

    private Uri stageFileAndGetUri(File file, byte[] data) throws Exception {
        return stageFileAndGetUri(file, data, null);
    }

    private Uri stageFileAndGetUri(File file, byte[] data, String displayName)
            throws Exception {
        if (data != null) {
            final FileOutputStream out = new FileOutputStream(file);
            try {
                out.write(data);
            } finally {
                out.close();
            }
        } else {
            file.delete();
        }

        if (displayName != null) {
            return FileProvider.getUriForFile(mContext, mAuthority, file, displayName);
        }
        return FileProvider.getUriForFile(mContext, mAuthority, file);
    }
}
