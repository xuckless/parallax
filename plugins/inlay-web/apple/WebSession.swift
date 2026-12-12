// Ported from tauri-apps/wry src/wkwebview/mod.rs, navigation.rs, class/wry_web_view_delegate.rs and
// class/wry_navigation_delegate.rs @ eb9c719f957bb43c5d5507647ee56ebde6d76801 (Rust to Swift).
// Copyright (c) 2020-2023 Ngo Iok Ui & Tauri Programme within The Commons Conservancy. Apache-2.0 OR MIT, see
// third_party/wry/LICENSE.
// And from react-native-webview/react-native-webview packages/react-native-webview/apple/RNCWebViewImpl.m @
// 7b70587c0cacb285f840a2eda9d74f9621a7f142 (errors that are none, reload after a failed first load, files).
// Copyright (c) 2015-present, Facebook, Inc. MIT, see third_party/react-native-webview/LICENSE.

import WebKit
import parallax_inlay

/// `WKWebView`, whoever shows it.
final class WebSessionInlay: WebSessionInlayBase, WKNavigationDelegate, WKScriptMessageHandler {
  private enum Source {
    case html(String)
    case url(URL)
  }

  /// What the web view holds.
  private enum Page {
    case none
    /// The first page is on its way: scripts wait for it.
    case coming([JavascriptToEvaluate])
    case shown
  }

  private static let messageHandlerName = "parallax"
  #if os(macOS)
  private static let scrollableEdgesHandlerName = "parallaxScrollableEdges"
  #endif

  private var source: Source?
  private var page = Page.none
  /// `url` or `html` changed to something the web view doesn't have.
  private var isStale = false
  private var told: WebPageState?
  private var observers: [NSKeyValueObservation] = []
  /// The inlays showing it, oldest first. The web view is in the last one; the one before gets it back.
  private var viewers: [WebViewInlay] = []

  /// Made with the first props, which `private` is read from.
  private(set) lazy var web: WKWebView = {
    let config = WKWebViewConfiguration()
    // Incognito mode
    config.websiteDataStore = props.privateBrowsing ? .nonPersistent() : .default()
    config.userContentController.add(self, name: Self.messageHandlerName)
    #if canImport(UIKit)
    config.allowsInlineMediaPlayback = true
    #endif
    // Only available on macOS 12.3+ and iOS 15.4+
    if #available(macOS 12.3, *) { config.preferences.isElementFullscreenEnabled = true }
    #if os(macOS)
    config.userContentController.add(self, name: Self.scrollableEdgesHandlerName)
    let web = ScrollingWebView(frame: .zero, configuration: config)
    #else
    let web = WKWebView(frame: .zero, configuration: config)
    #endif
    web.navigationDelegate = self
    web.uiDelegate = self
    #if canImport(UIKit)
    // `insets` says it all: the safe area is the app's to add.
    web.scrollView.contentInsetAdjustmentBehavior = .never
    #endif
    observers = [
      watch(web, \.url), watch(web, \.title), watch(web, \.canGoBack), watch(web, \.canGoForward),
      watch(web, \.isLoading),
      web.observe(\.estimatedProgress) { [weak self] web, _ in
        MainActor.assumeIsolated { self?.sendLoadingProgressChangedEvent(web.estimatedProgress) }
      },
    ]
    return web
  }()

  private func watch<T>(_ web: WKWebView, _ path: KeyPath<WKWebView, T>) -> NSKeyValueObservation {
    web.observe(path) { [weak self] _, _ in MainActor.assumeIsolated { self?.tell() } }
  }

  /// WebKit changes several of these at a time: only what makes a new state goes out.
  private func tell() {
    let state = WebPageState(
      url: web.url?.absoluteString ?? "", title: web.title ?? "", canGoBack: web.canGoBack,
      canGoForward: web.canGoForward, isLoading: web.isLoading)
    guard state != told else { return }
    told = state
    sendPageStateChangedEvent(state)
  }

  // MARK: - Props

  override func setUrl(_ url: String) {
    // An app may put the URL `state` told it back into `url`: that page is here already.
    isStale = url != web.url?.absoluteString
  }

  override func setHtml(_ html: String?) { isStale = true }
  override func setUserAgent(_ userAgent: String?) { web.customUserAgent = userAgent }

  override func setDeveloperToolsEnabled(_ inspectable: Bool) {
    // Before macOS 13.3 there is only a private key for it.
    if #available(iOS 16.4, macOS 13.3, *) { web.isInspectable = inspectable }
  }

  override func setSwipeNavigationEnabled(_ swipeNavigation: Bool) {
    web.allowsBackForwardNavigationGestures = swipeNavigation
  }

  override func setScriptsRunBeforePage(_ scripts: [String]) {
    let manager = web.configuration.userContentController
    manager.removeAllUserScripts()
    let bridge = """
      Object.defineProperty(window, 'parallax', { value: Object.freeze({ postMessage: function(s) { \
      window.webkit.messageHandlers.\(Self.messageHandlerName).postMessage(String(s)) } }) });
      """
    #if os(macOS)
    let own = [bridge, scrollableEdgesScript]
    #else
    let own = [bridge]
    #endif
    for script in own + scripts {
      manager.addUserScript(WKUserScript(source: script, injectionTime: .atDocumentStart, forMainFrameOnly: true))
    }
  }

  override func propsChanged() {
    guard isStale else { return }
    isStale = false
    if let html = props.html {
      visit(.html(html))
    } else if !props.url.isEmpty {
      loadUrl(props.url)
    }
  }

  // MARK: - Commands

  override func loadUrl(_ url: String) {
    guard let url = url.hasPrefix("/") ? URL(fileURLWithPath: url) : URL(string: url) else { return fail("not a URL: \(url)") }
    visit(.url(url))
  }

  private func visit(_ source: Source) {
    self.source = source
    if case .none = page { page = .coming([]) }
    switch source {
    case .html(let html): web.loadHTMLString(html, baseURL: nil)
    // Its folder too, for the styles and pictures beside it.
    case .url(let url) where url.isFileURL:
      web.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
    case .url(let url): web.load(URLRequest(url: url))
    }
  }

  override func goBack() { web.goBack() }
  override func goForward() { web.goForward() }

  override func reload() {
    // When the initial load fails due to network connectivity issues, `reload` doesn't reload the webpage. Therefore,
    // we must manually load the request.
    if web.url == nil, let source {
      visit(source)
    } else {
      web.reload()
    }
  }

  override func stopLoading() {
    web.stopLoading()
    giveUp("stopped")
  }

  override func evaluateJavascript(_ script: JavascriptToEvaluate) {
    if case .coming(let waiting) = page {
      page = .coming(waiting + [script])
      return
    }
    web.evaluateJavaScript(script.source) { [weak self] value, error in
      if let error {
        let thrown = (error as NSError).userInfo["WKJavaScriptExceptionMessage"] as? String
        self?.sendJavascriptEvaluatedEvent(
          JavascriptResult(
            id: script.id, jsonOrErrorMessage: thrown ?? error.localizedDescription, succeeded: false))
      } else if let json = Self.json(value) {
        self?.sendJavascriptEvaluatedEvent(JavascriptResult(id: script.id, jsonOrErrorMessage: json, succeeded: true))
      } else {
        self?.sendJavascriptEvaluatedEvent(
          JavascriptResult(id: script.id, jsonOrErrorMessage: "the value is not JSON", succeeded: false))
      }
    }
  }

  private static func json(_ value: Any?) -> String? {
    guard let value else { return "null" }
    // `data` raises an Objective-C exception, which Swift can't catch, for a value that isn't JSON (a date, a NaN).
    guard JSONSerialization.isValidJSONObject([value]),
      let data = try? JSONSerialization.data(withJSONObject: value, options: .fragmentsAllowed)
    else { return nil }
    return String(decoding: data, as: UTF8.self)
  }

  // MARK: - Navigation

  /// No first page after all: the scripts waiting for it get their answer.
  private func giveUp(_ why: String) {
    guard case .coming(let waiting) = page else { return }
    page = .none
    for script in waiting {
      sendJavascriptEvaluatedEvent(JavascriptResult(id: script.id, jsonOrErrorMessage: why, succeeded: false))
    }
  }

  private func fail(_ why: String) {
    giveUp(why)
    sendLoadingFailedEvent(why)
  }

  private func failed(_ error: Error) {
    let error = error as NSError
    // NSURLErrorCancelled is reported when a page has a redirect OR if you load a new URL in the WebView before the
    // previous one came back. We can just ignore these since they aren't real errors.
    if error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled { return }
    // Error code 102 "Frame load interrupted" is raised by the WKWebView when the URL is from an http redirect. This is
    // a common pattern when implementing OAuth with a WebView.
    if error.domain == "WebKitErrorDomain" && (error.code == 102 || error.code == 101) {
      return giveUp(error.localizedDescription)
    }
    fail(error.localizedDescription)
  }

  func webView(
    _ webView: WKWebView, decidePolicyFor action: WKNavigationAction, preferences: WKWebpagePreferences,
    decisionHandler: @escaping @MainActor (WKNavigationActionPolicy, WKWebpagePreferences) -> Void
  ) {
    preferences.allowsContentJavaScript = props.javascriptEnabled
    // The request URL is nullable: a navigation with no URL cannot be evaluated against the navigation policy, so
    // cancel it.
    guard let url = action.request.url, !action.shouldPerformDownload else {
      return decisionHandler(.cancel, preferences)
    }
    let scheme = url.scheme?.lowercased()
    // No target frame: a new window, which is the app's to open.
    guard action.targetFrame == nil || props.urlSchemesSentToApp.contains(where: { $0.lowercased() == scheme }) else {
      return decisionHandler(.allow, preferences)
    }
    decisionHandler(.cancel, preferences)
    if action.targetFrame?.isMainFrame == true { giveUp("opened outside") }
    sendLinkSentToAppEvent(url.absoluteString)
  }

  func webView(_ webView: WKWebView, didCommit navigation: WKNavigation?) {
    guard case .coming(let waiting) = page else { return }
    page = .shown
    viewers.last?.firstFrameDrawn()
    for script in waiting { evaluateJavascript(script) }
  }

  func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation?, withError error: Error) {
    failed(error)
  }

  func webView(_ webView: WKWebView, didFail navigation: WKNavigation?, withError error: Error) { failed(error) }

  /// iOS ends the process of pages out of sight to get memory back, which leaves them blank.
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    guard case .shown = page else { return fail("the page's process ended") }
    page = .coming([])
    webView.reload()
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    // Frames of other sites can call the handler by its WebKit name: only the page itself is heard.
    guard message.frameInfo.isMainFrame, let text = message.body as? String else { return }
    #if os(macOS)
    if message.name == Self.scrollableEdgesHandlerName {
      (web as? ScrollingWebView)?.scrollableEdges = Int(text) ?? 0
      return
    }
    #endif
    sendPageMessageReceivedEvent(text)
  }

  // MARK: - Views

  func join(_ viewer: WebViewInlay) {
    viewers.append(viewer)
    show(in: viewer)
  }

  func leave(_ viewer: WebViewInlay) {
    viewers.removeAll { $0 === viewer }
    guard web.superview === viewer.view else { return }
    web.removeFromSuperview()
    if let last = viewers.last { show(in: last) }
  }

  private func show(in viewer: WebViewInlay) {
    viewer.view.fill(with: web)
    viewer.propsChanged()
    if case .shown = page { viewer.firstFrameDrawn() }
  }

  override func willBeDestroyed() {
    viewers = []
    observers = []
    web.stopLoading()
    web.navigationDelegate = nil
    web.uiDelegate = nil
    web.pauseAllMediaPlayback()
    // The controller retains its handler, this object.
    web.configuration.userContentController.removeScriptMessageHandler(forName: Self.messageHandlerName)
    #if os(macOS)
    web.configuration.userContentController.removeScriptMessageHandler(forName: Self.scrollableEdgesHandlerName)
    #endif
    web.configuration.userContentController.removeAllUserScripts()
    web.removeFromSuperview()
  }
}

#if os(macOS)
/// Says which ways the page can scroll: WKWebView has no NSScrollView to ask.
private final class ScrollingWebView: WKWebView {
  /// The page's last word (`scrollableEdgesScript`).
  var scrollableEdges = 0

  /// GPUI asks as a scroll over the view starts (gpui_platform_apple/src/native_view_scroll.rs): 0 is towards the top,
  /// 1 the bottom, 2 the left, 3 the right.
  @objc(gpuiCanScrollTowards:) func canScroll(towards edge: Int) -> Bool { scrollableEdges & (1 << edge) != 0 }
}
#endif
