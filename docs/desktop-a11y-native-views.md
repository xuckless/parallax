# Native views in the desktop accessibility tree

Every `NativeView` is a placeholder node in GPUI's tree ([a11y-core.md](a11y-core.md#native-views-patch-0076)). On
the desktop the view's own content gets there one of two ways, per OS (owner decision, 2026-11-28):

| OS | How | Where |
|---|---|---|
| macOS | the attached `NSView` is the placeholder's child in `accessibilityChildren` (reading order), the placeholder its `accessibilityParent`; hit tests and focus there go into the view | [patch 0093](../patches/0093-desktop-a11y-native-views.patch) (`NativeViews::a11y_views`) + AccessKit patch 0008 |
| Windows, WebView2 | the page's UIA provider is the placeholder's `FirstChild` / `LastChild`; `ElementProviderFromPoint` and `GetFocus` ask the page's fragment root | patch 0093 (`a11y_native_views.rs`) + AccessKit patch 0002 |
| Windows, swap chain | no provider of its own: graft only | — |
| Wayland | graft only: AT-SPI's Socket/Plug embedding is not in `accesskit_unix` | core's graft (0076) |
| any | `view.set_accessibility_tree(Some(update), cx)` grafts the view's own tree (CEF's accessibility handler); a grafted view is not stitched too | core (0076) |

## Using it

- **macOS:** nothing to do: every attached view without a graft is listed. Give the placeholder a label and role
  (`set_accessibility_label`, `set_accessibility_role`); the `NSView` answers for its own content (a `WKWebView`
  does).
- **Windows, WebView2:** once the composition controller exists,
  `ICoreWebView2CompositionController2::AutomationProvider()` and
  `gpui_windows::set_native_view_automation_provider(&view, Some(provider))`. GPUI keeps it until the view drops
  (or `None`). [examples/native-view](../examples/native-view/)'s `windows/webview2.rs` (`stitch`) is the pattern.
  Microsoft documents no more than "returns the Automation Provider for the WebView": the page's own fragments answer
  every other navigation, their parent included.
- **Grafts:** pass the view's whole `TreeUpdate` each time it changes; actions come back through
  `on_accessibility_action`. `native-view`'s Wayland page grafts a document and a line of text (`page_tree`).

## Checked by

[a11y-checks.sh](../scripts/a11y-checks.sh) ([a11y-checks.md](a11y-checks.md)): `native-view-graft` (Wayland, AT-SPI:
the grafted document and its text in place, in CI's `linux-touch`), `native-view-webview2` (Windows, UIA: the page's
elements under the placeholder, in CI's `windows-touch`). macOS: the owner's VoiceOver run
([desktop-a11y.md](desktop-a11y.md#macos-owner-check)).
