// What a page tells the app, as messages to the window around its frame (src/web.rs reads them). SCHEMES is the
// session's `external_schemes`, as JSON.
(() => {
  const tell = (what, text) => parent.postMessage({ parallax: { [what]: String(text) } }, "*");
  window.parallax = { postMessage: (text) => tell("message", text) };
  window.open = (url) => {
    if (url) tell("opened", new URL(url, document.baseURI).href);
    return null;
  };
  const external = SCHEMES;
  const here = ["", "_self", "_parent", "_top"];
  addEventListener("click", (event) => {
    const link = event.target.closest?.("a[href]");
    if (!link || event.defaultPrevented) return;
    if (here.includes(link.target) && !external.includes(link.protocol.slice(0, -1))) return;
    event.preventDefault();
    tell("opened", link.href);
  });
})();
