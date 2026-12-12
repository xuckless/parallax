// Which ways the page can still scroll under the pointer, which WKWebView (on macOS), WebView2, WPE WebKit and Android's
// WebView don't say. src/session.rs reads the script out of this file, from between the quotes, for Windows and Linux,
// and WebSessionInlay.kt does for Android, where android/res/raw links to it.

/// Sends `parallaxScrollableEdges` a number whenever it changes: a bit per edge, from the lowest the top, the bottom, the
/// left and the right. Frames of the page's own site count; into another site's it cannot see.
let scrollableEdgesScript = #"""
(() => {
  const own = window.webkit?.messageHandlers?.parallaxScrollableEdges ?? window.parallaxScrollableEdges;
  const webview2 = window.chrome?.webview;
  if (window.top !== window || !(own || webview2)) return;
  // WebView2 has one channel: the app's messages are strings there, and this is a number.
  const tell = own ? (edges) => own.postMessage(String(edges)) : (edges) => webview2.postMessage(edges);

  const axis = (scrolls, contained, at, shown, content, fromEnd) => {
    if (!scrolls) return 0;
    // The page keeps its scrolls from what is around it.
    if (contained) return 3;
    const most = content - shown;
    // Right to left, the start is 0 and the rest is negative.
    const from = fromEnd ? at + most : at;
    return (from >= 1 ? 1 : 0) | (most - from >= 1 ? 2 : 0);
  };
  const room = (box, scrolls, contained, style) =>
    axis(scrolls(style.overflowY), contained("Y"), box.scrollTop, box.clientHeight, box.scrollHeight, false) |
    (axis(scrolls(style.overflowX), contained("X"), box.scrollLeft, box.clientWidth, box.scrollWidth,
      style.direction === "rtl") << 2);

  const ofPage = (page) => {
    const [root, body] = [page.documentElement, page.body].map((box) => box && getComputedStyle(box));
    // The window scrolls by the root's overflow, or the body's where the root has none.
    const style = root.overflowY === "visible" && root.overflowX === "visible" && body ? body : root;
    const contained = (way) => [root, body].some((style) => style && style["overscrollBehavior" + way] !== "auto");
    return room(page.scrollingElement ?? page.documentElement, (overflow) => !/hidden|clip/.test(overflow), contained, style);
  };
  const ofBox = (box) => {
    const style = getComputedStyle(box);
    return room(box, (overflow) => /auto|scroll/.test(overflow), (way) => style["overscrollBehavior" + way] !== "auto", style);
  };

  let under = null;
  let told = null;
  let waits = false;
  const look = () => {
    waits = false;
    // Zoomed in by fingers, it pans.
    let edges = window.visualViewport?.scale > 1 ? 15 : 0;
    let at = under?.isConnected ? under : document.documentElement;
    while (at) {
      const page = at.ownerDocument;
      if (at === page.documentElement) {
        edges |= ofPage(page);
        at = page.defaultView?.frameElement;
      } else {
        // The body's overflow is the window's.
        if (at !== page.body) edges |= ofBox(at);
        at = at.assignedSlot ?? at.parentElement ?? at.getRootNode().host;
      }
    }
    if (edges !== told) tell(told = edges);
  };
  const lookSoon = () => {
    if (waits) return;
    waits = true;
    requestAnimationFrame(look);
  };

  const heard = new WeakSet();
  const listen = (page) => {
    if (!page || heard.has(page)) return;
    heard.add(page);
    const options = { capture: true, passive: true };
    page.addEventListener("pointerover", (event) => {
      const target = event.composedPath()[0];
      if (target.contentDocument) listen(target.contentDocument);
      under = target;
      look();
    }, options);
    for (const name of ["scroll", "wheel"]) page.addEventListener(name, lookSoon, options);
  };
  listen(document);
  for (const name of ["DOMContentLoaded", "load", "resize"]) addEventListener(name, lookSoon);
  document.addEventListener("DOMContentLoaded", () => new ResizeObserver(lookSoon).observe(document.documentElement));
})();
"""#
