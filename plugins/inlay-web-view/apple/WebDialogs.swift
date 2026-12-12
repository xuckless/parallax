// Ported from react-native-webview/react-native-webview packages/react-native-webview/apple/RNCWebViewImpl.m @
// 7b70587c0cacb285f840a2eda9d74f9621a7f142 (Objective-C to Swift).
// Copyright (c) 2015-present, Facebook, Inc. MIT, see third_party/react-native-webview/LICENSE.

import WebKit
import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// The page's `alert`, `confirm` and `prompt`, which WebKit leaves to the app, and on macOS its file inputs. WebKit
/// throws when an answer never comes, so a page in no window is answered as if the person had cancelled.
extension WebSessionInlay: WKUIDelegate {
  func webView(
    _ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo,
    completionHandler: @escaping @MainActor () -> Void
  ) {
    ask(message, cancels: false) { _ in completionHandler() }
  }

  func webView(
    _ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo,
    completionHandler: @escaping @MainActor (Bool) -> Void
  ) {
    ask(message) { completionHandler($0 != nil) }
  }

  func webView(
    _ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?,
    initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (String?) -> Void
  ) {
    ask(prompt, text: defaultText ?? "", completionHandler)
  }

  #if canImport(UIKit)
  /// `answer` gets the field's text ("" without one), or nil for cancelled.
  private func ask(
    _ message: String, cancels: Bool = true, text: String? = nil, _ answer: @escaping @MainActor (String?) -> Void
  ) {
    guard var top = web.window?.rootViewController else { return answer(nil) }
    while let presented = top.presentedViewController, !presented.isBeingDismissed { top = presented }
    // UIKit would drop the alert, and its answer with it.
    guard top.viewIfLoaded?.window != nil, top.presentedViewController == nil else { return answer(nil) }
    let alert = UIAlertController(title: "", message: message, preferredStyle: .alert)
    if let text { alert.addTextField { $0.text = text } }
    let ok = UIAlertAction(title: "OK", style: .default) { [weak alert] _ in
      answer(alert?.textFields?.last?.text ?? "")
    }
    alert.addAction(ok)
    if cancels { alert.addAction(UIAlertAction(title: "Cancel", style: .cancel) { _ in answer(nil) }) }
    alert.preferredAction = ok
    top.present(alert, animated: true)
  }
  #else
  /// `answer` gets the field's text ("" without one), or nil for cancelled.
  private func ask(
    _ message: String, cancels: Bool = true, text: String? = nil, _ answer: @escaping @MainActor (String?) -> Void
  ) {
    guard let window = web.window else { return answer(nil) }
    let alert = NSAlert()
    alert.messageText = message
    let field = text.map { text in
      let field = NSTextField(frame: NSRect(x: 0, y: 0, width: 275, height: 22))
      field.cell?.isScrollable = true
      field.maximumNumberOfLines = 1
      field.stringValue = text
      return field
    }
    alert.accessoryView = field
    alert.addButton(withTitle: "OK")
    if cancels { alert.addButton(withTitle: "Cancel") }
    alert.beginSheetModal(for: window) { response in
      answer(response == .alertFirstButtonReturn ? field?.stringValue ?? "" : nil)
    }
  }

  /// Enables file input on macos, see https://developer.apple.com/documentation/webkit/wkuidelegate/1641952-webview
  func webView(
    _ webView: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters, initiatedByFrame frame: WKFrameInfo,
    completionHandler: @escaping @MainActor ([URL]?) -> Void
  ) {
    guard let window = webView.window else { return completionHandler(nil) }
    let openPanel = NSOpenPanel()
    openPanel.allowsMultipleSelection = parameters.allowsMultipleSelection
    openPanel.canChooseDirectories = parameters.allowsDirectories
    openPanel.beginSheetModal(for: window) { result in
      completionHandler(result == .OK ? openPanel.urls : nil)
    }
  }
  #endif
}
