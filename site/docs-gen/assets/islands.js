// Parallax islands: live Parallax canvases in an HTML page (docs/site.md, docs/docs-site.md). The one place that
// mounts them, used by the docs pages, the homepage and the local presets page. No framework.
//
// An island is `<parallax-island demo="id">`, with its height set in the HTML (mounting never shifts the page) and a
// `.demo-idle` button as its poster. `data-look` and `data-appearance` pick its theme (guide-demos host.rs). Pages
// change an island by changing those attributes; this module remounts it. The bundle has one GPUI window, so one
// island is live at a time: the one most in view, or the one last clicked.

// Loads start this far before an island scrolls into view. Small enough that the homepage's first island, a screen
// down, never loads with the first screen, even on a phone.
const NEAR = "120px 0px";
const ATTRIBUTES = ["demo", "data-look", "data-appearance"];

/** Starts islands under `root`: loads the bundle (from `bundleUrl`) only once one nears the viewport. */
export function islands(root = document, bundleUrl = new URL("./pkg/guide_demos.js", import.meta.url)) {
  const all = [...root.querySelectorAll("parallax-island")];
  if (all.length === 0) return;
  let bundle = null; // Promise of the module, once loading started; null again if it failed, so a click retries.
  let shown = null; // The island holding the canvas.
  const failed = new Set(); // Islands that could not start: scrolling never retries them, a click on the poster does.
  const ratios = new Map(all.map((island) => [island, 0]));

  const load = () =>
    (bundle ??= import(bundleUrl)
      .then(async (module) => {
        await module.default();
        return module;
      })
      .catch((error) => {
        bundle = null;
        throw error;
      }));

  const show = async (island) => {
    try {
      const module = await load();
      module.mount(island.getAttribute("demo"), island);
      shown?.removeAttribute("data-live");
      shown = island;
      island.setAttribute("data-live", "");
      failed.delete(island);
    } catch (error) {
      failed.add(island);
      console.warn("Parallax island could not start:", error);
      const poster = island.querySelector(".demo-idle");
      if (poster) poster.textContent = "This browser cannot run the live demo (needs WebGPU or WebGL2).";
    }
  };

  const mostVisible = () => {
    let best = null;
    for (const [island, ratio] of ratios) {
      if (ratio > 0 && !failed.has(island) && (!best || ratio > ratios.get(best))) best = island;
    }
    return best;
  };

  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) ratios.set(entry.target, entry.intersectionRatio);
      const best = mostVisible();
      // Keep the live island while it is still well in view: switching under the reader's pointer would lose their place.
      if (best && best !== shown && !(ratios.get(shown) > 0.5)) show(best);
    },
    { rootMargin: NEAR, threshold: [0, 0.25, 0.5, 0.75, 1] },
  );
  const changed = new MutationObserver((records) => {
    if (records.some((record) => record.target === shown)) show(shown);
  });
  for (const island of all) {
    observer.observe(island);
    changed.observe(island, { attributes: true, attributeFilter: ATTRIBUTES });
    island.querySelector(".demo-idle")?.addEventListener("click", () => show(island));
  }
  return { show };
}
