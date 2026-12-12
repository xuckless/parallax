// What a page asks of the browser around it: permissions, files, windows, the whole screen. JavaScript's dialogs are
// WebView's own, which needs only the Activity the session gives it.
//
// Ported from tauri-apps/wry src/android/kotlin/RustWebChromeClient.kt @ eb9c719. Copyright (c) 2020-2023 Tauri
// Programme within The Commons Conservancy. MIT, see third_party/wry/LICENSE. Geolocation's permissions are ported from
// react-native-webview/react-native-webview packages/react-native-webview/android/src/main/java/com/reactnativecommunity/
// webview/RNCGeolocationPermissions.java @ 7b70587. Copyright (c) 2015-present, Facebook, Inc. MIT, see
// third_party/react-native-webview/LICENSE.
package io.github.xuckless.parallax.web

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.app.Dialog
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Message
import android.view.View
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import io.github.xuckless.parallax.ParallaxActivity
import io.github.xuckless.parallax.ParallaxActivityHost

/** What a page may ask for → the Android permission behind it. A resource without a row is refused. */
private val RESOURCES: Map<String, String?> = mapOf(
    PermissionRequest.RESOURCE_VIDEO_CAPTURE to Manifest.permission.CAMERA,
    PermissionRequest.RESOURCE_AUDIO_CAPTURE to Manifest.permission.RECORD_AUDIO,
    PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID to null,
)

internal class WebChrome(private val session: WebSessionInlay) : WebChromeClient() {
    private val files = FileChooser()

    /** A page's element over the whole screen, and how to tell the page it ended. */
    private var full: Dialog? = null

    /** A site and a permission the person has said yes to, for this session. */
    private val allowed = HashSet<Pair<String, String>>()

    fun close() {
        files.cancel()
        full?.dismiss()
    }

    override fun onProgressChanged(view: WebView, progress: Int) =
        session.sendLoadingProgressChangedEvent(progress / 100.0)

    override fun onReceivedTitle(view: WebView, title: String) = session.report()

    override fun onCreateWindow(view: WebView, dialog: Boolean, userGesture: Boolean, message: Message): Boolean {
        session.open(message)
        return true
    }

    override fun getDefaultVideoPoster(): Bitmap {
        // Return a transparent bitmap so Chromium doesn't paint its default gray play-button placeholder on <video> elements.
        return Bitmap.createBitmap(50, 50, Bitmap.Config.ARGB_8888)
    }

    override fun onShowFileChooser(
        view: WebView,
        callback: ValueCallback<Array<Uri>>,
        params: FileChooserParams,
    ): Boolean {
        files.open(session.activity, callback, params)
        return true
    }

    /** In a dialog, because GPUI's surface is above every view of the Activity's own window. */
    override fun onShowCustomView(view: View, callback: CustomViewCallback) {
        val activity = session.activity ?: return callback.onCustomViewHidden()
        full = Dialog(activity, android.R.style.Theme_Black_NoTitleBar_Fullscreen).apply {
            setContentView(view)
            setOnDismissListener {
                full = null
                callback.onCustomViewHidden()
            }
            show()
        }
    }

    override fun onHideCustomView() {
        full?.dismiss()
    }

    override fun onPermissionRequest(request: PermissionRequest) {
        val known = request.resources.filter(RESOURCES::containsKey)
        val needed = known.mapNotNull(RESOURCES::get)
        ask(request.origin.toString(), needed) { granted ->
            val resources = known.filter { resource -> RESOURCES[resource].let { it == null || it in granted } }
            if (resources.isEmpty()) request.deny() else request.grant(resources.toTypedArray())
        }
    }

    /**
     * Apps that declare precise location request it together with approximate location: Android 12+ ignores or rejects
     * a request for ACCESS_FINE_LOCATION on its own, and the combined request lets the user choose "Approximate".
     * Either is enough for a page.
     */
    override fun onGeolocationPermissionsShowPrompt(origin: String, callback: GeolocationPermissions.Callback) {
        val locations = listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
        ask(origin, locations) { callback.invoke(origin, it.isNotEmpty(), false) }
    }

    /**
     * Those of `permissions` a site may use: the app declares them, the person lets the site, and Android lets the app.
     * A site never gets what the app holds without being asked for, as in a browser.
     */
    private fun ask(origin: String, permissions: List<String>, answer: (Set<String>) -> Unit) {
        val activity = session.activity ?: return answer(emptySet())
        val declared = activity.packageManager
            .getPackageInfo(activity.packageName, PackageManager.GET_PERMISSIONS)
            .requestedPermissions.orEmpty()
        val wanted = permissions.filter(declared::contains)
        if (wanted.isEmpty()) return answer(emptySet())
        val asked = wanted.map { origin to it }
        val allow = {
            allowed += asked
            PermissionFragment.ask(activity, wanted, answer)
        }
        if (allowed.containsAll(asked)) return allow()
        // Android's own words for each permission, in the person's language.
        val labels = wanted.map { activity.packageManager.getPermissionInfo(it, 0).loadLabel(activity.packageManager) }
        val dialog = AlertDialog.Builder(activity)
            .setTitle(origin)
            .setMessage(labels.joinToString("\n"))
            .setPositiveButton(android.R.string.ok) { _, _ -> allow() }
            .setNegativeButton(android.R.string.cancel) { _, _ -> answer(emptySet()) }
            .setOnCancelListener { answer(emptySet()) }
            .show()
        // The session outlives the Activity; its dialogs do not.
        val host = ParallaxActivityHost.of(activity)
        val gone = ParallaxActivity.OnDestroyListener(dialog::cancel)
        host.addOnDestroyListener(gone)
        dialog.setOnDismissListener { host.removeOnDestroyListener(gone) }
    }
}

/** Whether Android lets the app already. */
internal fun Activity.granted(permission: String) =
    checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
