// The docs site's islands in a browser (docs/web-islands.md), on a Chromium started with --remote-debugging-port:
// every <parallax-island> on a page becomes its own live GPUI window at once, and islands out of view draw nothing.
// Frames are counted per canvas where they reach the screen: WebGL2's present (`blitFramebuffer`) and WebGPU's
// `getCurrentTexture`, one each per frame.
//
// Usage: node scripts/islands-check.mjs <page url> <port> [<id of an island that animates>]
//   all: every island turns live with its own canvas and window, all drawn at once in a viewport tall enough for all.
//   with an animating island: it draws while in view (its frames per second are printed), then, with every island
//   out of view, no canvas draws, the page runs no animation frame, and its main-thread time is printed.
// Prints each check and the numbers; exits 1 if a check fails. islands-check.sh builds the site and runs it.
import { connect, sleep, until } from "./cdp.mjs";

const [url, port, animating] = process.argv.slice(2);
if (!url || !port) {
  console.error("usage: node scripts/islands-check.mjs <page url> <port> [<animating island id>]");
  process.exit(2);
}

const counter = `(() => {
  let rafs = 0;
  const request = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) => request((time) => { rafs += 1; callback(time); });
  const frames = new Map();
  let backend = "none yet";
  const count = (canvas, api) => { backend = api; frames.set(canvas, (frames.get(canvas) ?? 0) + 1); };
  const gl = window.WebGL2RenderingContext?.prototype;
  if (gl) {
    const blit = gl.blitFramebuffer;
    gl.blitFramebuffer = function (...args) { count(this.canvas, "WebGL2"); return blit.apply(this, args); };
  }
  const gpu = window.GPUCanvasContext?.prototype;
  if (gpu) {
    const current = gpu.getCurrentTexture;
    gpu.getCurrentTexture = function (...args) { count(this.canvas, "WebGPU"); return current.apply(this, args); };
  }
  window.islandsCheck = {
    rafs: () => rafs,
    backend: () => backend,
    // Frames per island id since the last reset.
    frames: () => Object.fromEntries([...document.querySelectorAll("parallax-island")].map((island) => {
      const canvas = island.querySelector("canvas");
      return [island.getAttribute("demo"), canvas ? frames.get(canvas) ?? 0 : null];
    })),
    reset: () => { frames.clear(); rafs = 0; },
  };
})();`;

const results = [];
const check = (name, ok, detail = "") => {
  results.push(ok);
  console.log(`${ok ? "ok" : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`);
};

const { send, evaluate, close } = await connect(port);
await send("Page.enable");
await send("Runtime.enable");
await send("Performance.enable");
await send("Emulation.setFocusEmulationEnabled", { enabled: true });
await send("Page.addScriptToEvaluateOnNewDocument", { source: counter });

// A viewport tall enough for every island at once.
const resize = (width, height) =>
  send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
await resize(1280, 6000);
await send("Page.navigate", { url });
await until("the page", () => evaluate(`location.href === ${JSON.stringify(url)} && document.readyState === "complete"`));
const count = await evaluate("document.querySelectorAll('parallax-island').length");
check("the page has islands", count > 0, `${count}`);

await until(
  "every island live",
  () => evaluate("[...document.querySelectorAll('parallax-island')].every((i) => i.dataset.island === 'live')"),
  120_000,
).catch((error) => console.log(String(error)));
const islands = await evaluate(`[...document.querySelectorAll('parallax-island')].map((island) => ({
  demo: island.getAttribute("demo"),
  state: island.dataset.island,
  window: island.querySelector("canvas")?.dataset.gpuiWindow ?? null,
}))`);
check("every island is live", islands.every((island) => island.state === "live"), JSON.stringify(islands));
const windows = new Set(islands.map((island) => island.window).filter(Boolean));
check("each island is its own window", windows.size === count, `${windows.size} windows for ${count} islands`);
check("no canvas waits in <body>", (await evaluate("document.querySelectorAll('body > canvas').length")) === 0);
// Each window's semantics tree is in the DOM, with ids unique across windows (parallax-web's DomIds).
const ids = await evaluate(`(() => {
  const ids = [...document.querySelectorAll("px-semantics-host [id]")].map((e) => e.id);
  return { count: ids.length, unique: new Set(ids).size, hosts: document.querySelectorAll("parallax-island > px-semantics-host").length };
})()`);
check("a semantics tree in each island, ids unique", ids.hosts === count && ids.count > 0 && ids.unique === ids.count, JSON.stringify(ids));
// A vertical swipe scrolls the page, except over islands with touch="demo".
const touch = await evaluate(`[...document.querySelectorAll("parallax-island")].map((island) => [
  island.getAttribute("touch") === "demo" ? "none" : "pan-y pinch-zoom",
  getComputedStyle(island.querySelector("canvas")).touchAction,
])`);
check("touch-action per island", touch.every(([want, got]) => want === got), JSON.stringify(touch));

// All in view: a resize redraws every window in the same moment.
await evaluate("window.islandsCheck.reset()");
await resize(1200, 6000);
await sleep(1500);
const together = await evaluate("window.islandsCheck.frames()");
check("every island draws at once", Object.values(together).every((frames) => frames > 0), JSON.stringify(together));
console.log(`backend: ${await evaluate("window.islandsCheck.backend()")}`);

if (animating) {
  const phone = { width: 412, height: 915 };
  await resize(phone.width, phone.height);
  await evaluate(`document.querySelector('parallax-island[demo="${animating}"]').scrollIntoView({ block: "center" })`);
  await sleep(1500);
  await evaluate("window.islandsCheck.reset()");
  await sleep(3000);
  const inView = (await evaluate("window.islandsCheck.frames()"))[animating];
  check(`${animating} draws in view`, inView > 0, `${(inView / 3).toFixed(1)} frames/s`);

  // Every island out of view (64 px wake margin included): the top of the page, else past the last one.
  const scroll = await evaluate(`(() => {
    const margin = 64 + 8;
    const rects = [...document.querySelectorAll("parallax-island")].map((i) => i.getBoundingClientRect());
    const top = Math.min(...rects.map((r) => r.top + scrollY));
    if (top > innerHeight + margin) return 0;
    return Math.max(...rects.map((r) => r.bottom + scrollY)) + margin;
  })()`);
  await evaluate(`document.body.style.minHeight = "${scroll + 2 * phone.height}px"; scrollTo(0, ${scroll})`);
  await sleep(1500);
  const metric = async (name) => (await send("Performance.getMetrics")).metrics.find((m) => m.name === name).value;
  await evaluate("window.islandsCheck.reset()");
  const [taskBefore, scriptBefore] = [await metric("TaskDuration"), await metric("ScriptDuration")];
  const idle = 5;
  await sleep(idle * 1000);
  const [taskAfter, scriptAfter] = [await metric("TaskDuration"), await metric("ScriptDuration")];
  const asleep = await evaluate("window.islandsCheck.frames()");
  const rafs = await evaluate("window.islandsCheck.rafs()");
  check("out of view, no island draws", Object.values(asleep).every((frames) => frames === 0), JSON.stringify(asleep));
  check("out of view, no animation frames", rafs === 0, `${rafs} rAF callbacks in ${idle} s`);
  const busy = ((taskAfter - taskBefore) / idle) * 100;
  console.log(`main thread with every island out of view: ${busy.toFixed(2)}% busy (script ${(((scriptAfter - scriptBefore) / idle) * 100).toFixed(2)}%)`);

  await evaluate(`document.querySelector('parallax-island[demo="${animating}"]').scrollIntoView({ block: "center" })`);
  await sleep(1000);
  const awake = (await evaluate("window.islandsCheck.frames()"))[animating];
  check(`${animating} wakes in view`, awake > 0, `${awake} frames`);
}

close();
process.exit(results.every(Boolean) ? 0 : 1);
