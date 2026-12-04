// <parallax-island demo="id">: a live Parallax demo (a guide-demos id) anywhere in a page. Each island is its own
// GPUI window on its own canvas; one wasm app serves them all. The API is stable; other pages use it
// (docs/web-islands.md):
//
//   <script type="module" src="/parallax/docs/islands.js"></script>
//   <parallax-island demo="slider" style="height:160px">optional poster</parallax-island>
//
// - demo: which demo; changing it switches the island's demo in place.
// - touch="demo": the demo keeps every touch (it scrolls inside). Default: a vertical swipe scrolls the page.
// - The page gives the island its size (reserve it: nothing shifts when it mounts), and `display: block` in its own
//   CSS, so the size holds before this script runs. Children are a poster, hidden once the island draws.
// - data-island is "waiting", "loading", "live" or "failed" (no WebGPU or WebGL2, or the demo would not start),
//   for CSS; "island-live" and "island-failed" events bubble from the element.
//
// The bundle (pkg/guide_demos.js next to this file) loads when the first island nears the viewport; each island
// mounts as it nears. Mounted islands out of view sleep: gpui_web draws them no frames until they return.

const BUNDLE = new URL("./pkg/guide_demos.js", import.meta.url);
// How near the viewport an island mounts, so it has drawn before it shows.
const NEAR = "400px 0px";

// Shared by every island: the canvas fills its island; a canvas waiting in <body> for its island stays off screen.
const STYLE = `
parallax-island { display: block; position: relative; overflow: hidden; }
parallax-island > canvas { position: absolute; inset: 0; touch-action: pan-y pinch-zoom !important; }
parallax-island[touch="demo"] > canvas { touch-action: none !important; }
body > canvas { position: fixed !important; left: -10000px; top: 0; width: 320px !important; height: 160px !important; }
`;

const canDraw = () => "gpu" in navigator || typeof WebGL2RenderingContext !== "undefined";

const posters = new WeakMap(); // Island → its children before it mounted.
let bundle = null; // Promise of the module, once loading started.
const load = () =>
  (bundle ??= import(BUNDLE.href).then(async (module) => {
    await module.default();
    return module;
  }));

// Each island's state, one value: "waiting" → "loading" → "live" | "failed". Set in one place.
const set = (island, state, detail) => {
  island.dataset.island = state;
  if (state === "live" || state === "failed") {
    island.dispatchEvent(new CustomEvent(`island-${state}`, { bubbles: true, detail }));
  }
};

const mount = async (island) => {
  set(island, "loading");
  try {
    if (!canDraw()) throw new Error("this browser has neither WebGPU nor WebGL2");
    const module = await load();
    await module.mount(island.getAttribute("demo"), island);
    for (const poster of posters.get(island) ?? []) poster.hidden = true;
    set(island, "live");
  } catch (error) {
    console.warn("Parallax island could not start:", error);
    set(island, "failed", String(error));
  }
};

const near = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      near.unobserve(entry.target);
      mount(entry.target);
    }
  },
  { rootMargin: NEAR },
);

class ParallaxIsland extends HTMLElement {
  static observedAttributes = ["demo"];

  connectedCallback() {
    if (!document.getElementById("parallax-island-style")) {
      const style = document.createElement("style");
      style.id = "parallax-island-style";
      style.textContent = STYLE;
      document.head.append(style);
    }
    posters.set(this, [...this.children]);
    set(this, "waiting");
    near.observe(this);
  }

  disconnectedCallback() {
    near.unobserve(this);
    if (this.dataset.island === "live") bundle?.then((module) => module.unmount(this));
  }

  attributeChangedCallback(_name, before, after) {
    if (before !== null && before !== after && this.dataset.island === "live") mount(this);
  }
}

customElements.define("parallax-island", ParallaxIsland);
