// `propsChanged`'s backgrounds and insets ported from react-native-webview/react-native-webview
// packages/react-native-webview/apple/RNCWebViewImpl.m @ 7b70587c0cacb285f840a2eda9d74f9621a7f142 (Objective-C to
// Swift). Copyright (c) 2015-present, Facebook, Inc. MIT, see third_party/react-native-webview/LICENSE.

import WebKit
import parallax_inlay

/// The place a session's `WKWebView` is in while this is the last inlay to show it.
final class WebViewInlay: WebViewInlayBase {
  private let place = PlatformView()
  private var session: WebSessionInlay?

  override var view: PlatformView { place }

  override func setSession(_ session: WebSessionInlay?) {
    guard session !== self.session else { return }
    self.session?.leave(self)
    self.session = session
    session?.join(self)
  }

  /// After a change, and whenever the web view comes here from another inlay, which dressed it its own way.
  override func propsChanged() {
    guard let web = session?.web, web.superview === place else { return }
    let insets = props.contentInsets
    #if canImport(UIKit)
    // Without a background color the webview stays opaque and white, flashing before the page paints, so fall back to
    // the system background to follow the current appearance.
    // isOpaque must come first since the color is applied too late on its own.
    web.isOpaque = false
    web.backgroundColor = props.transparentBackground ? .clear : .systemBackground
    web.scrollView.backgroundColor = web.backgroundColor
    let scroll = web.scrollView
    if scroll.contentInset != insets {
      // At its top, the page stays at its top.
      let wasAtTop = scroll.contentOffset.y <= -scroll.contentInset.top
      scroll.contentInset = insets
      scroll.verticalScrollIndicatorInsets = insets
      scroll.horizontalScrollIndicatorInsets = insets
      if wasAtTop { scroll.contentOffset.y = -insets.top }
    }
    #else
    // No public way to a clear page on macOS; wry and react-native-webview set this key too.
    web.setValue(!props.transparentBackground, forKey: "drawsBackground")
    web.underPageBackgroundColor = props.transparentBackground ? .clear : nil
    if #available(macOS 26.0, *) { web.obscuredContentInsets = insets }
    #endif
  }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    session?.leave(self)
    session = nil
  }
}
