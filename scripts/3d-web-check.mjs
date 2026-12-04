// Runtime checks of parallax-3d in a browser (docs/plugin-3d.md): plugins/3d/example's web build in a headless
// Chromium, over the DevTools Protocol (cdp.mjs, no deps), as scripts/3d-checks.sh checks it on Wayland: the 3D shows
// at its element's size with no gap, the cube is drawn and turns, 3D frames keep pace with GPUI's, and a viewport
// resized every frame (`?animate`) stays in step. Screenshots are read back with scripts/pixels.py.
// Usage: node scripts/3d-web-check.mjs <example url> <chromium debugging port> <out dir>
// Chromium as docs/plugin-3d.md says (--headless=new --remote-debugging-port --window-size=900,600, and for WebGPU
// --enable-unsafe-webgpu). Prints each check; exits 1 if any fails.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { connect, sleep, until } from "./cdp.mjs";

const [url, port, out] = process.argv.slice(2);
const scripts = new URL(".", import.meta.url).pathname;
// The cube's clear colour (wgpu's cube example's 0.1, 0.2, 0.3 through an sRGB view). The example logs the rest of
// what is checked once at startup (plugins/3d/example/src/lib.rs): the viewport's size, its narrowest while
// animating, the div's and the gap's colours.
const CLEAR = "597c95";
const GEOMETRY_LINE = /3d: geometry viewport ([0-9.]+)x([0-9.]+) narrowest ([0-9.]+) cover ([0-9a-f]+) gap ([0-9a-f]+)/;
let [WIDTH, HEIGHT, NARROWEST, OVER, GAP] = [0, 0, 0, "", ""];
const FRAMES_LINE = /3d: gpui frames\/s ([0-9]+), 3d frames\/s ([0-9]+)/;
const SIZE_LINE = /3d: surface ([0-9]+)x([0-9]+)/;

mkdirSync(out, { recursive: true });
let logs = [];
const { send } = await connect(port, (line) => logs.push(line));
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", { width: 900, height: 600, deviceScaleFactor: 1, mobile: false });
let failures = 0;
const check = (ok, what) => {
  console.log(`${ok ? "pass" : "FAIL"}: ${what}`);
  failures += ok ? 0 : 1;
};
const px = (...args) => execFileSync("python3", ["-I", `${scripts}pixels.py`, ...args], { encoding: "utf8" }).trim();
const shot = async (name) => {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  const path = `${out}/${name}.png`;
  writeFileSync(path, Buffer.from(data, "base64"));
  return path;
};
// Pixels inside the box that differ between two shots by more than pixels.py's tolerance.
const changed = (a, b, box) =>
  Number(execFileSync("python3", ["-I", "-c", `
import sys
sys.path.insert(0, sys.argv[1])
import pixels
left, top, right, bottom = map(int, sys.argv[4:8])
width, _, one = pixels.read(sys.argv[2])
_, _, two = pixels.read(sys.argv[3])
print(sum(any(abs(one[at + c] - two[at + c]) > pixels.TOLERANCE for c in range(3))
          for y in range(top, bottom) for x in range(left, right) for at in [(y * width + x) * 4]))
`, scripts, a, b, ...box.map(String)], { encoding: "utf8" }));
const bbox = (path) => {
  try {
    return px(path, "bbox", CLEAR, OVER, GAP).split(" ").map(Number);
  } catch {
    return [0, 0, 0, 0];
  }
};
const load = async (query, seconds) => {
  logs = [];
  await send("Page.navigate", { url: url + query });
  await until(`${seconds} frame lines`, async () => logs.filter((line) => FRAMES_LINE.test(line)).length >= seconds, 60000);
};

// Still: the cube turns in the viewport under the div.
await load("", 4);
const geometry = logs.map((line) => line.match(GEOMETRY_LINE)).find(Boolean);
check(Boolean(geometry), "the example logged its geometry");
if (geometry) {
  [WIDTH, HEIGHT, NARROWEST] = geometry.slice(1, 4).map(Number);
  [OVER, GAP] = geometry.slice(4, 6);
}
const drawing = logs.find((line) => line.includes("3d: drawing with"));
check(Boolean(drawing), `a GPU adapter: ${drawing?.match(/backend: [A-Za-z]+/)?.[0] ?? "none"}`);
check(logs.some((line) => line.includes(`3d: surface ${WIDTH}x${HEIGHT}`)), `the surface is ${WIDTH}x${HEIGHT} device pixels`);
const one = await shot("still-1");
await sleep(500);
const two = await shot("still-2");
const [l, t, r, b] = bbox(one);
check(
  Math.abs(r - l - WIDTH) <= 2 && Math.abs(b - t - HEIGHT) <= 2,
  `the 3D shows at ${l} ${t} ${r} ${b}, ${WIDTH}x${HEIGHT}`,
);
check(Number(px(one, "inside", GAP, "0", CLEAR, OVER)) === 0, "no gap inside the view");
const [cleared, covered] = px(one, "counts", CLEAR, OVER).split(" ").map(Number);
const cube = (r - l) * (b - t) - cleared - covered;
check(cube >= 0.05 * (r - l) * (b - t), `the cube covers ${cube} pixels`);
check(covered > 1000, `the div shows over the 3D (${covered} pixels)`);
const turned = changed(one, two, [l, t, r, b]);
check(turned > 500, `the cube turns: ${turned} pixels changed in 0.5 s`);
await sleep(3000);
const paced = logs.map((line) => line.match(FRAMES_LINE)).filter(Boolean).slice(2);
console.log(paced.map((match) => match[0]).join("\n"));
check(
  paced.length > 0 && paced.every(([, gpui, frames]) => Number(frames) >= 20 && Number(frames) >= Number(gpui) - 2),
  "3D frames keep pace with GPUI's frames, 20 or more a second",
);

// Resized every frame: the surface follows the element (NARROWEST..WIDTH wide) and stays in step with the hole.
await load("?animate", 3);
const shots = [];
for (let i = 1; i <= 6; i++) shots.push(await shot(`resize-${i}`));
const sizes = new Set(logs.map((line) => line.match(SIZE_LINE)?.[0]).filter(Boolean));
check(sizes.size >= 20, `${sizes.size} surface sizes while resizing`);
const outOfStep = shots.filter((path) => {
  const [ml, mt, mr, mb] = bbox(path);
  const inner = Number(px(path, "inside", GAP, "1", CLEAR, OVER));
  const ok = inner === 0 && Math.abs(mb - mt - HEIGHT) <= 3 && mr - ml >= NARROWEST - 3 && mr - ml <= WIDTH + 3;
  if (!ok) console.log(`resize, ${path}: ${inner} gap pixels in ${ml} ${mt} ${mr} ${mb}`);
  return !ok;
});
check(outOfStep.length === 0, `resizing: the 3D fills its element with no gap in all ${shots.length} shots`);
const errors = logs.filter((line) => /panicked|ERROR|error/.test(line) && !line.includes("3d: surface"));
check(errors.length === 0, `no error logged${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
process.exit(failures > 0 ? 1 : 0);
