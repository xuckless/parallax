// A page and everything Android keeps for it, outliving its views: docs/inlay-media-android.md.
//
// The settings, the transparent video poster and the crash-safe client are ported from tauri-apps/wry
// src/android/kotlin/{RustWebView,RustWebViewClient,RustWebChromeClient}.kt @ eb9c719. Copyright (c) 2020-2023 Tauri
// Programme within The Commons Conservancy. MIT, see third_party/wry/LICENSE. The download listener, opening another
// window's link and the insecure-page error are ported from react-native-webview/react-native-webview
// packages/react-native-webview/android/src/main/java/com/reactnativecommunity/webview/
// {RNCWebViewManager.kt,RNCWebChromeClient.java,RNCWebViewClient.java} @ 7b70587. Copyright (c) 2015-present, Facebook,
// Inc. MIT, see third_party/react-native-webview/LICENSE.
package io.github.xuckless.parallax.web

import android.annotation.SuppressLint
import android.app.Activity
import android.app.DownloadManager
import android.content.Context
import android.content.MutableContextWrapper
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.net.http.SslError
import android.os.Build
import android.os.Environment
import android.os.Message
import android.util.Log
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.URLUtil
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.ProfileStore
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.UUID
import org.json.JSONObject

internal const val TAG = "ParallaxWeb"

/** Profiles of sessions made with `private`, deleted the next time the app makes one. */
private const val PRIVATE_PROFILE = "parallax-private-"

/** The key an evaluated script's own exception comes back under. */
private const val THROWN = "__parallaxThrown"

/** What scrollableEdgesScript tells. */
private const val SCROLLABLE_EDGES = "parallaxScrollableEdges"

private val invalidCharRegex = "[\\\\/%\"]".toRegex()

/** A WebView answers for its document alone, and many a page scrolls inside an element. */
private class PageWebView(context: Context) : WebView(context) {
    /** The page's own answer (ScrollableEdgesScript.swift), a bit per edge; null until it gives one. */
    var scrollableEdges: Int? = null

    override fun canScrollVertically(direction: Int) =
        scrollableEdges?.let { it and (if (direction < 0) 1 else 2) != 0 } ?: super.canScrollVertically(direction)

    override fun canScrollHorizontally(direction: Int) =
        scrollableEdges?.let { it and (if (direction < 0) 4 else 8) != 0 } ?: super.canScrollHorizontally(direction)
}

class WebSessionInlay(context: Context) : WebSessionInlayBase(context) {
    /** What the page has come to, which decides between its placeholder and its picture. */
    private enum class Page { Blank, Drawn, Failed }

    /** Dialogs, `<select>` lists and file choosers need the Activity of the view that shows the page. */
    private val wrapper = MutableContextWrapper(context)

    private var made: PageWebView? = null

    /** Made with the first change, once `private` is known: a profile comes before everything else. */
    private val web: PageWebView get() = made ?: make().also { made = it }

    /** Those that show this session; the last one made has the page. */
    private val views = ArrayList<WebViewInlay>()

    private var page = Page.Blank
    private var loading = false
    private var said = WebPageState()
    private var loads = false
    private var documentScripts = emptyList<ScriptHandler>()
    private var chrome: WebChrome? = null

    internal val activity: Activity? get() = wrapper.baseContext as? Activity

    @SuppressLint("SetJavaScriptEnabled", "AddJavascriptInterface")
    private fun make(): PageWebView {
        val web = PageWebView(wrapper)
        web.layoutParams =
            ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        if (props.privateBrowsing) goPrivate(web)
        web.settings.apply {
            domStorageEnabled = true
            setGeolocationEnabled(true)
            mediaPlaybackRequiresUserGesture = false
            // A page laid out for a desktop fits the width and zooms, as in the browser.
            useWideViewPort = true
            loadWithOverviewMode = true
            builtInZoomControls = true
            displayZoomControls = false
            setSupportMultipleWindows(true)
        }
        cookies(web).setAcceptThirdPartyCookies(web, !props.privateBrowsing)
        // `window.parallax.postMessage(text)`: the listener object WebView injects has exactly that shape.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            WebViewCompat.addWebMessageListener(web, "parallax", setOf("*")) { _, message, _, main, _ ->
                // A frame from another site is not the page.
                if (main) message.data?.let(::sendPageMessageReceivedEvent)
            }
            WebViewCompat.addWebMessageListener(web, SCROLLABLE_EDGES, setOf("*")) { _, message, _, main, _ ->
                if (main) web.scrollableEdges = message.data?.toIntOrNull()
            }
            if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
                WebViewCompat.addDocumentStartJavaScript(web, scrollableEdgesScript(), setOf("*"))
            }
        } else {
            web.addJavascriptInterface(Bridge(), "parallax")
        }
        web.webViewClient = Client()
        web.webChromeClient = WebChrome(this).also { chrome = it }
        web.setDownloadListener { url, userAgent, disposition, type, _ -> download(web, url, userAgent, disposition, type) }
        return web
    }

    /** Read out of apple/ScrollableEdgesScript.swift, as src/session.rs does. `R` is the app's, so by its name. */
    private fun scrollableEdgesScript(): String {
        val id = context.resources.getIdentifier("parallax_scrollable_edges_script", "raw", context.packageName)
        val file = context.resources.openRawResource(id).bufferedReader().use { it.readText() }
        return file.split("\"\"\"").getOrElse(1) { "" }
    }

    private inner class Bridge {
        @JavascriptInterface
        fun postMessage(text: String) = sendPageMessageReceivedEvent(text)
    }

    /** A profile of its own, gone with the session: no cookies, storage or cache shared or kept. */
    private fun goPrivate(web: WebView) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            Log.w(TAG, "this WebView has no profiles: a private session keeps no storage but shares the app's cookies")
            web.settings.domStorageEnabled = false
            web.settings.cacheMode = android.webkit.WebSettings.LOAD_NO_CACHE
            return
        }
        // A profile used in this process cannot be deleted, so each is deleted by a later one.
        val profiles = ProfileStore.getInstance()
        for (name in profiles.allProfileNames - inUse) {
            if (name.startsWith(PRIVATE_PROFILE)) profiles.deleteProfile(name)
        }
        val name = PRIVATE_PROFILE + UUID.randomUUID()
        inUse += name
        WebViewCompat.setProfile(web, name)
    }

    private fun cookies(web: WebView): CookieManager =
        if (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            WebViewCompat.getProfile(web).cookieManager
        } else {
            CookieManager.getInstance()
        }

    // Props.

    override fun setUrl(url: String) {
        loads = true
    }

    override fun setHtml(html: String?) {
        loads = true
    }

    override fun setUserAgent(userAgent: String?) {
        web.settings.userAgentString = userAgent
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun setJavascriptEnabled(javascriptEnabled: Boolean) {
        web.settings.javaScriptEnabled = javascriptEnabled
    }

    /** One switch for the whole process, so a session that doesn't ask leaves another's on. */
    override fun setDeveloperToolsEnabled(developerToolsEnabled: Boolean) {
        if (developerToolsEnabled) WebView.setWebContentsDebuggingEnabled(true)
    }

    override fun setScriptsRunBeforePage(scriptsRunBeforePage: List<String>) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) return
        documentScripts.forEach(ScriptHandler::remove)
        documentScripts = scriptsRunBeforePage.map { WebViewCompat.addDocumentStartJavaScript(web, it, setOf("*")) }
    }

    override fun propsChanged() {
        if (!loads) return
        loads = false
        val html = props.html
        when {
            html != null -> {
                // A null base URL gives about:blank.
                web.loadDataWithBaseURL(props.url.ifEmpty { null }, html, "text/html", "UTF-8", null)
            }
            props.url.isNotEmpty() -> loadUrl(props.url)
        }
    }

    // Commands.

    override fun loadUrl(value: String) {
        web.settings.allowFileAccess = value.startsWith("file:")
        // `parallax_inlay::bundled_asset_address`'s URL, which is Media3's name for the APK's own files, as WebView's.
        web.loadUrl(value.replaceFirst(Regex("^asset:///"), "file:///android_asset/"))
    }

    override fun goBack() = web.goBack()

    override fun goForward() = web.goForward()

    /** A page whose process crashed left nothing to reload. */
    override fun reload() {
        if (web.url != null) return web.reload()
        loads = true
        propsChanged()
    }

    override fun stopLoading() = web.stopLoading()

    override fun evaluateJavascript(value: JavascriptToEvaluate) {
        if (!props.javascriptEnabled) {
            sendJavascriptEvaluatedEvent(JavascriptResult(value.id, "JavaScript is off", succeeded = false))
            return
        }
        // WebView answers "null" for a script that throws: the exception has to come back as a value.
        val script = "try {\n${value.source}\n} catch (error) { ({ $THROWN: String(error) }) }"
        web.evaluateJavascript(script) { json ->
            val thrown = if (json.startsWith("{\"$THROWN\"")) JSONObject(json).optString(THROWN) else null
            sendJavascriptEvaluatedEvent(JavascriptResult(value.id, thrown ?: json, succeeded = thrown == null))
        }
    }

    // Views.

    internal fun attach(view: WebViewInlay) {
        views += view
        show()
    }

    internal fun detach(view: WebViewInlay) {
        views -= view
        show()
    }

    /** Moves the page into the last view that shows it. Out of every view it runs on, undrawn. */
    private fun show() {
        // Views can outlast the session they were given.
        val web = made ?: return
        val view = views.lastOrNull()
        if (view != null && web.parent === view.view) return
        (web.parent as? ViewGroup)?.removeView(web)
        wrapper.baseContext = view?.context ?: context
        if (view == null) return
        style(view)
        view.view.addView(web)
        // The placeholder goes when the page's next frame is ready in its new place.
        if (page == Page.Drawn) web.postVisualStateCallback(0, object : WebView.VisualStateCallback() {
            override fun onComplete(requestId: Long) = view.firstFrameDrawn()
        })
    }

    internal fun style(view: WebViewInlay) {
        if (view !== views.lastOrNull()) return
        val web = made ?: return
        web.setBackgroundColor(if (view.props.transparentBackground) Color.TRANSPARENT else Color.WHITE)
        inset(view)
    }

    /** WebView ignores its own padding, so the document gets it, in CSS pixels, which are ours. */
    private fun inset(view: WebViewInlay) {
        if (page != Page.Drawn) return
        val padding = with(view.props.contentInsets) { "${top}px ${right}px ${bottom}px ${left}px" }
        web.evaluateJavascript(
            "document.documentElement.style.padding = document.documentElement.style.scrollPadding = '$padding'",
            null,
        )
    }

    // The page.

    internal fun report() {
        val state =
            WebPageState(web.url.orEmpty(), web.title.orEmpty(), web.canGoBack(), web.canGoForward(), loading)
        if (state == said) return
        said = state
        sendPageStateChangedEvent(state)
    }

    private fun failed(why: String) {
        sendLoadingFailedEvent(why)
        if (page == Page.Blank) page = Page.Failed
    }

    private inner class Client : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            val external = props.urlSchemesSentToApp.any { it.equals(request.url.scheme, ignoreCase = true) }
            if (external) sendLinkSentToAppEvent(request.url.toString())
            return external
        }

        override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
            loading = true
            made?.scrollableEdges = null
            if (page == Page.Failed) page = Page.Blank
            if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
                for (script in props.scriptsRunBeforePage) view.evaluateJavascript(script, null)
            }
            report()
        }

        override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) = report()

        override fun onPageCommitVisible(view: WebView, url: String) {
            // WebView commits its own error page too.
            if (page == Page.Failed) return
            page = Page.Drawn
            views.lastOrNull()?.let {
                if (it.props.contentInsets != NO_INSETS) inset(it)
                it.firstFrameDrawn()
            }
        }

        override fun onPageFinished(view: WebView, url: String) {
            loading = false
            report()
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame) failed("${error.description} (${request.url})")
        }

        override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
            // Cancel request and report it, for the page's own address only: a cancelled resource is the page's matter.
            handler.cancel()
            if (error.url == view.url) failed("the page's certificate is not valid (${error.url})")
        }

        /** Not answering true takes the app down with the page's process. */
        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            val last = view.url
            release()
            page = Page.Blank
            loading = false
            setUserAgent(props.userAgent)
            setJavascriptEnabled(props.javascriptEnabled)
            setScriptsRunBeforePage(props.scriptsRunBeforePage)
            failed(if (detail.didCrash()) "the page's process crashed" else "the page's process was ended")
            show()
            // Android ends pages it needs the memory of; one that crashed would only crash again.
            if (detail.didCrash()) return true
            if (last != null && props.html == null) loadUrl(last) else reload()
            return true
        }
    }

    /** A link to another window: the page asks for a WebView, which lives only to learn the address. */
    internal fun open(message: Message) {
        val window = WebView(wrapper)
        if (props.privateBrowsing && WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            WebViewCompat.setProfile(window, WebViewCompat.getProfile(web).name)
        }
        window.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                sendLinkSentToAppEvent(request.url.toString())
                // Not from inside its own callback.
                view.post(view::destroy)
                return true
            }
        }
        (message.obj as WebView.WebViewTransport).webView = window
        message.sendToTarget()
    }

    private fun download(web: WebView, url: String, userAgent: String, disposition: String?, type: String?) {
        val request = try {
            DownloadManager.Request(Uri.parse(url))
        } catch (error: IllegalArgumentException) {
            Log.w(TAG, "Unsupported URI, aborting download", error)
            return
        }
        // Sanitize filename by replacing invalid characters with "_"
        val name = URLUtil.guessFileName(url, disposition, type).replace(invalidCharRegex, "_")
        request.addRequestHeader("Cookie", cookies(web).getCookie(url))
        request.addRequestHeader("User-Agent", userAgent)
        request.setTitle(name)
        request.setMimeType(type)
        request.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
        // Before Android 10 the shared folder takes a permission; the app's own never does.
        if (Build.VERSION.SDK_INT > Build.VERSION_CODES.P) {
            request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
        } else {
            request.setDestinationInExternalFilesDir(context, Environment.DIRECTORY_DOWNLOADS, name)
        }
        try {
            (context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager).enqueue(request)
        } catch (error: SecurityException) {
            Log.w(TAG, "Unsupported URI, aborting download", error)
        }
    }

    private fun release() {
        val web = made ?: return
        made = null
        documentScripts = emptyList()
        chrome?.close()
        (web.parent as? ViewGroup)?.removeView(web)
        web.destroy()
    }

    override fun willBeDestroyed() = release()

    private companion object {
        /** Private profiles this process has opened. WebView lets nobody ask. */
        // The OS's bookkeeping, so one set per process, main thread only.
        val inUse = HashSet<String>()
    }
}
