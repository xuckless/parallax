// The motion demo's Glass screen in Playwright's Firefox, on WebGL2 (docs/material-wgpu.md, docs/ci-local.md): loads <url>,
// opens the Glass tab through the semantics DOM (as scripts/widgets-web.mjs does), and writes a PNG of the page to
// <png>. scripts/web-glass-check.sh reads it. Firefox refuses WebGL on a software GL (a GPU-less CI runner's llvmpipe)
// unless forced, as widgets-web.mjs does.
//
// Usage: PLAYWRIGHT_DIR=<folder with node_modules> node scripts/web-glass-check.mjs <url> <png>
import { createRequire } from "node:module";

const [url, png] = process.argv.slice(2);
if (!url || !png) {
  console.error("usage: node scripts/web-glass-check.mjs <url> <png>");
  process.exit(2);
}
const playwright = createRequire(`${process.env.PLAYWRIGHT_DIR}/`)("playwright");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const browser = await playwright.firefox.launch({ firefoxUserPrefs: { "webgl.force-enabled": true } });
const page = await (await browser.newContext({ viewport: { width: 412, height: 915 }, deviceScaleFactor: 1 })).newPage();
const logs = [];
page.on("console", (message) => logs.push(message.text()));
await page.goto(url);
for (let i = 0; i < 300 && !logs.some((line) => line.includes("window open")); i++) await sleep(200);
if (!logs.some((line) => line.includes("window open"))) {
  console.log(`web-glass-check: FAIL: no "window open": ${logs.slice(-10).join(" | ")}`);
  process.exit(1);
}
await page.waitForSelector("px-semantics-placeholder", { state: "attached", timeout: 20000 });
await page.evaluate(() => document.querySelector("px-semantics-placeholder").click());
// The demo's tabs carry no accessibility id (examples/motion/src/lib.rs): the Glass tab is found by its role and
// accessible name, as web-back-check.mjs finds the Pages tab.
const glassTab = '[role="tab"][aria-label="Glass"]';
await page.waitForSelector(glassTab, { state: "attached", timeout: 20000 });
const tab = await page.evaluate((selector) => {
  const box = document.querySelector(selector).getBoundingClientRect();
  return [box.left + box.width / 2, box.top + box.height / 2];
}, glassTab);
await page.mouse.move(...tab);
await page.mouse.click(...tab, { delay: 50 });
await sleep(1500); // the frames that capture and blur the stripes
await page.screenshot({ path: png });
console.log(`web-glass-check: ${logs.filter((line) => line.includes("gpu") || line.includes("WebGL")).join(" | ")}`);
await browser.close();
