// <parallax-island demo="id">: a live Parallax demo (a guide-demos id) anywhere in a page. Each island is its own
// GPUI window on its own canvas; one wasm app serves them all. The API is stable; other pages use it
// (docs/web-islands.md):
//
//   <script type="module" src="/parallax/docs/islands.js"></script>
//   <parallax-island demo="slider" style="height:160px">optional poster</parallax-island>
//
// - demo: which demo; changing it switches the island's demo in place. Changing data-look or data-appearance mounts
//   it again too (the demo host reads them off the element).
// - touch="demo": the demo keeps every touch (it scrolls inside). Default: a vertical swipe scrolls the page.
// - The page gives the island its size (reserve it: nothing shifts when it mounts), and `display: block` in its own
//   CSS, so the size holds before this script runs. Children are a poster, hidden once the island draws.
// - data-island is "waiting", "loading", "live" or "failed" (no WebGPU or WebGL2, or the demo would not start),
//   for CSS; "island-live" and "island-failed" events bubble from the element.
//
// The bundle (pkg/guide_demos.js next to this file) loads when the first island nears the viewport; each island
// mounts as it nears. Mounted islands out of view sleep: gpui_web draws them no frames until they return. A page
// holds at most `live` windows: past it, the island out of view longest goes back to its poster ("waiting") and
// mounts again when it nears. The page sets both in its <head>:
//
//   <meta name="parallax-islands" content="margin=120px, live=8">
//
// - margin: how near the viewport an island mounts (default 120px: the first screen stays free of wasm).
// - live: the most windows at once (default 8; on WebGL2 each holds a context, and browsers allow few, Chromium 16).

const BUNDLE = new URL("./pkg/guide_demos.js", import.meta.url);
const SETTINGS = Object.fromEntries(
  (document.querySelector('meta[name="parallax-islands"]')?.content ?? "")
    .split(",")
    .map((pair) => pair.split("=").map((part) => part.trim()))
    .filter(([key, value]) => key && value),
);
const NEAR = `${SETTINGS.margin ?? "120px"} 0px`;
const LIVE = Number(SETTINGS.live ?? 8);

// Shared by every island: the canvas fills its island; a GPUI canvas waiting in <body> for its island stays off
// screen.
const STYLE = `
parallax-island { display: block; position: relative; overflow: hidden; }
parallax-island > canvas { position: absolute; inset: 0; touch-action: pan-y pinch-zoom !important; }
parallax-island[touch="demo"] > canvas { touch-action: none !important; }
body > canvas[data-gpui-window] { position: fixed !important; left: -10000px; top: 0; width: 320px !important; height: 160px !important; }
`;

// An island's life: state × event → [next state, action]. An event a state has no row for changes nothing. To add
// a case, add its row. "new" is before the first connect, "gone" while out of the document.
const STEPS = {
  new: { connect: ["waiting", "watch"] },
  waiting: { near: ["loading", "mount"], disconnect: ["gone", "unmount"] },
  loading: {
    mounted: ["live", "unveil"],
    failed: ["failed", "release"],
    demo: ["loading", "mount"],
    disconnect: ["gone", "unmount"],
  },
  live: { demo: ["loading", "mount"], evict: ["waiting", "evict"], disconnect: ["gone", "unmount"] },
  failed: { demo: ["loading", "mount"], disconnect: ["gone", "unmount"] },
  // A mount that finishes after the island left closes again.
  gone: { connect: ["waiting", "watch"], mounted: ["gone", "unmount"], failed: ["gone", "release"] },
};
const step = (state, event) => STEPS[state][event] ?? [state, "none"];

// The DOM event an island fires on entering a state. Add a row to announce another.
const EVENTS = { live: "island-live", failed: "island-failed" };

const states = new WeakMap(); // Island → its state.
const windows = new Set(); // Islands holding a window (mounting or mounted).
const lastSeen = new Map(); // Island holding a window → when it was last in view (Infinity while it is).
const posters = new WeakMap(); // Island → the poster wrapping its children, made at its first connect.
let bundle = null; // Promise of the module, once loading started.
const load = () =>
  (bundle ??= import(BUNDLE.href).then(async (module) => {
    await module.default();
    return module;
  }));

// What each action does to an island.
const ACTIONS = {
  none: () => {},
  watch: (island) => near.observe(island),
  mount: async (island) => {
    makeRoom(island);
    windows.add(island);
    seen.observe(island);
    try {
      if (!("gpu" in navigator || typeof WebGL2RenderingContext !== "undefined")) {
        throw new Error("this browser has neither WebGPU nor WebGL2");
      }
      const module = await load();
      await module.mount(island.getAttribute("demo"), island);
      send(island, "mounted");
    } catch (error) {
      console.warn("Parallax island could not start:", error);
      send(island, "failed", String(error));
    }
  },
  release: (island) => release(island),
  unveil: (island) => {
    const poster = posters.get(island);
    if (poster) poster.hidden = true;
  },
  unmount: (island) => {
    near.unobserve(island);
    release(island);
  },
  evict: (island) => {
    release(island);
    const poster = posters.get(island);
    if (poster) poster.hidden = false;
    near.observe(island);
  },
};

// Closes an island's window, if it has one.
const release = (island) => {
  windows.delete(island);
  lastSeen.delete(island);
  seen.unobserve(island);
  bundle?.then((module) => module.unmount(island), () => {});
};

// At the cap, sends the live island out of view longest back to its poster. None out of view: over the cap.
const makeRoom = (island) => {
  if (windows.has(island) || windows.size < LIVE) return;
  const [oldest] = [...lastSeen]
    .filter(([other, when]) => when !== Infinity && states.get(other) === "live")
    .sort(([, a], [, b]) => a - b)[0] ?? [];
  if (oldest) send(oldest, "evict");
  else console.warn(`Parallax islands: more than ${LIVE} windows, none out of view to close`);
};

// Runs `event` through STEPS for `island`: its new state, its action, the DOM event of a state it entered.
const send = (island, event, detail) => {
  const before = states.get(island) ?? "new";
  const [state, action] = step(before, event);
  states.set(island, state);
  if (state !== "new" && state !== "gone") island.dataset.island = state;
  ACTIONS[action](island);
  if (EVENTS[state] && state !== before) {
    island.dispatchEvent(new CustomEvent(EVENTS[state], { bubbles: true, detail }));
  }
};

const near = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      near.unobserve(entry.target);
      send(entry.target, "near");
    }
  },
  { rootMargin: NEAR },
);

// When each island holding a window was last in view, for makeRoom.
const seen = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    if (windows.has(entry.target)) {
      lastSeen.set(entry.target, entry.isIntersecting ? Infinity : performance.now());
    }
  }
});

class ParallaxIsland extends HTMLElement {
  static observedAttributes = ["demo", "data-look", "data-appearance"];

  connectedCallback() {
    if (!document.getElementById("parallax-island-style")) {
      const style = document.createElement("style");
      style.id = "parallax-island-style";
      style.textContent = STYLE;
      document.head.append(style);
    }
    // The mouse wheel scrolls the page over an island, as a vertical swipe does: the canvas still sees the wheel,
    // but its preventDefault is turned off (touch="demo" islands keep it, they scroll inside).
    if (!states.has(this)) {
      this.addEventListener("wheel", (event) => {
        if (this.getAttribute("touch") !== "demo") Object.defineProperty(event, "preventDefault", { value: () => {} });
      }, { capture: true, passive: true });
    }
    // The poster is the island's children as the page wrote them (text too), wrapped once.
    if (!states.has(this) && this.childNodes.length > 0) {
      const poster = document.createElement("span");
      poster.append(...this.childNodes);
      this.append(poster);
      posters.set(this, poster);
    }
    send(this, "connect");
  }

  disconnectedCallback() {
    send(this, "disconnect");
  }

  attributeChangedCallback(_name, before, after) {
    if (before !== null && before !== after) send(this, "demo");
  }
}

customElements.define("parallax-island", ParallaxIsland);
