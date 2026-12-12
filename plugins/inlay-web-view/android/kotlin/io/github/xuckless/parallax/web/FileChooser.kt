// A page's `<input type=file>`: the camera app, or a chooser with the camera in it.
//
// Ported from react-native-webview/react-native-webview
// packages/react-native-webview/android/src/main/java/com/reactnativecommunity/webview/
// {RNCWebViewModule,RNCFileChooser,RNCWebViewFileProvider}.java and
// packages/react-native-webview/android/src/main/res/xml/file_provider_paths.xml @ 7b70587. Copyright (c) 2015-present,
// Facebook, Inc. MIT, see third_party/react-native-webview/LICENSE.
package io.github.xuckless.parallax.web

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.MediaStore
import android.util.Log
import android.webkit.MimeTypeMap
import android.webkit.ValueCallback
import android.webkit.WebChromeClient.FileChooserParams
import androidx.core.content.FileProvider
import io.github.xuckless.parallax.ParallaxActivity
import io.github.xuckless.parallax.ParallaxActivityHost
import io.github.xuckless.parallax.inlay.PermissionFragment
import io.github.xuckless.parallax.inlay.granted
import java.io.File
import java.io.IOException

/** Ours alone among the Activity's request codes (docs/plugins-android.md). */
private const val PICKER = 5210

private const val ANY = "*/*"

/** What a camera app can make for a page: the MIME type to look for, the intent, the file it writes. */
private enum class Capture(val type: String, val action: String, val prefix: String, val suffix: String) {
    Image("image", MediaStore.ACTION_IMAGE_CAPTURE, "image-", ".jpg"),
    Video("video", MediaStore.ACTION_VIDEO_CAPTURE, "video-", ".mp4"),
}

/**
 * Providing a custom `FileProvider` prevents manifest `<provider>` name collisions.
 *
 * See https://developer.android.com/guide/topics/manifest/provider-element.html for details.
 */
class WebFileProvider : FileProvider()

internal class FileChooser {
    /** The chooser that is up. WebView asks for another only once this one's callback has been answered. */
    private class Open(val host: ParallaxActivityHost, val callback: ValueCallback<Array<Uri>>) {
        val captured = ArrayList<File>()
        var listener: ParallaxActivity.ActivityResultListener? = null
        var gone: ParallaxActivity.OnDestroyListener? = null
    }

    private var open: Open? = null

    fun open(activity: Activity?, callback: ValueCallback<Array<Uri>>, params: FileChooserParams) {
        cancel()
        if (activity == null) {
            Log.w(TAG, "there is no Activity to show the file chooser")
            return callback.onReceiveValue(null)
        }
        val host = ParallaxActivityHost.of(activity)
        val open = Open(host, callback)
        this.open = open
        // The session outlives the Activity; a result for it does not.
        open.gone = ParallaxActivity.OnDestroyListener { if (this.open === open) cancel() }.also(host::addOnDestroyListener)
        val captures = Capture.entries.filter { capture -> mimeTypes(params).any { ANY in it || capture.type in it } }
        // Camera intents need no permission, unless the app declares CAMERA in its manifest: then starting them throws a
        // SecurityException until CAMERA is granted.
        if (params.isCaptureEnabled && captures.isNotEmpty() && !cameraOpen(activity)) {
            // Once answered, open the camera app (granted) or the file chooser (denied)
            PermissionFragment.ask(activity, listOf(Manifest.permission.CAMERA)) {
                if (this.open === open && !activity.isDestroyed) show(open, params, captures)
            }
        } else {
            show(open, params, captures)
        }
    }

    private fun cameraOpen(activity: Activity): Boolean {
        val declared = activity.packageManager
            .getPackageInfo(activity.packageName, PackageManager.GET_PERMISSIONS)
            .requestedPermissions.orEmpty()
        return Manifest.permission.CAMERA !in declared || activity.granted(Manifest.permission.CAMERA)
    }

    private fun show(open: Open, params: FileChooserParams, captures: List<Capture>) {
        val cameras = if (cameraOpen(open.host.activity)) captures.mapNotNull { camera(open, it) } else emptyList()
        // No camera app: fall back to the file chooser
        if (params.isCaptureEnabled && cameras.isNotEmpty() && start(open, cameras.first())) return
        val files = Intent(Intent.ACTION_GET_CONTENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(ANY)
            .putExtra(Intent.EXTRA_MIME_TYPES, mimeTypes(params).toTypedArray())
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.mode == FileChooserParams.MODE_OPEN_MULTIPLE)
        val chooser = Intent(Intent.ACTION_CHOOSER)
            .putExtra(Intent.EXTRA_INTENT, files)
            .putExtra(Intent.EXTRA_INITIAL_INTENTS, cameras.toTypedArray())
        if (!start(open, chooser)) cancel()
    }

    /**
     * Starts the intent instead of checking resolveActivity() first, which returns null on Android 11+ for apps that
     * are not visible to this one (package visibility)
     */
    private fun start(open: Open, intent: Intent): Boolean {
        val listener = open.listener ?: ParallaxActivity.ActivityResultListener { code, result, data ->
            (code == PICKER).also { if (it) close(selected(open, result, data)) }
        }.also {
            open.listener = it
            open.host.addActivityResultListener(it)
        }
        return try {
            open.host.startActivityForResult(intent, PICKER)
            true
        } catch (_: ActivityNotFoundException) {
            Log.w(TAG, "there is no Activity to handle this Intent")
            open.host.removeActivityResultListener(listener)
            open.listener = null
            false
        }
    }

    /** What the camera wrote, or what was picked; null for neither. */
    private fun selected(open: Open, result: Int, data: Intent?): Array<Uri>? {
        if (result != Activity.RESULT_OK) return null
        open.captured.find { it.length() > 0 }?.let { return arrayOf(uri(open.host.activity, it)) }
        val clip = data?.clipData ?: return FileChooserParams.parseResult(result, data)
        return Array(clip.itemCount) { clip.getItemAt(it).uri }
    }

    private fun close(files: Array<Uri>?) {
        val open = this.open ?: return
        this.open = null
        open.listener?.let(open.host::removeActivityResultListener)
        open.gone?.let(open.host::removeOnDestroyListener)
        open.captured.filter { it.length() == 0L }.forEach(File::delete)
        open.callback.onReceiveValue(files)
    }

    fun cancel() = close(null)

    private fun camera(open: Open, capture: Capture): Intent? =
        try {
            val activity = open.host.activity
            val file = File.createTempFile(capture.prefix, capture.suffix, activity.getExternalFilesDir(null))
            open.captured += file
            Intent(capture.action).putExtra(MediaStore.EXTRA_OUTPUT, uri(activity, file))
        } catch (error: IOException) {
            Log.e(TAG, "Error occurred while creating the File", error)
            null
        }

    private fun uri(activity: Activity, file: File): Uri =
        FileProvider.getUriForFile(activity, "${activity.packageName}.parallax.web.files", file)

    private fun mimeTypes(params: FileChooserParams): List<String> {
        // when our array returned from getAcceptTypes() has no values set from the webview i.e. <input type="file" />,
        // without any "accept" attr will be an array with one empty string element, afaik
        val types = params.acceptTypes.filter(String::isNotEmpty).ifEmpty { listOf(ANY) }
        return types.map {
            // convert file extensions to mime types
            if (it.startsWith(".")) MimeTypeMap.getSingleton().getMimeTypeFromExtension(it.drop(1)) ?: it else it
        }
    }
}
