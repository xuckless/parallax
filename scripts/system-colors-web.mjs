// The web half of scripts/system-colors-checks.sh (docs/system-colors.md): loads examples/widgets in Playwright's
// Chromium, then switches the page's `prefers-color-scheme` and `prefers-contrast` live (as the OS settings do) and,
// after each, waits for the demo to log a snapshot showing it and screenshots the page. Browsers fire no event for an
// OS accent change, so the accent is read again on each switch instead.
// Usage: node scripts/system-colors-web.mjs <widgets url> <output dir>   (PLAYWRIGHT_DIR: the folder holding
// node_modules/playwright)
import { createRequire } from "node:module";

const [url, out] = process.argv.slice(2);
const playwright = createRequire(`${process.env.PLAYWRIGHT_DIR}/`)("playwright");
const browser = await playwright.chromium.launch();
const page = await browser.newPage({ viewport: { width: 420, height: 760 } });
const snapshots = [];
page.on("console", (message) => {
  const text = message.text();
  if (text.includes("system colours")) snapshots.push(text.replace(/.*widgets: /, ""));
});

// Waits (10 s at most) for a snapshot matching `pattern`, then screenshots to `name`.
async function expectSnapshot(pattern, name) {
  const latest = () => snapshots[snapshots.length - 1] ?? "";
  for (let i = 0; i < 100 && !pattern.test(latest()); i++) await page.waitForTimeout(100);
  if (!pattern.test(latest())) throw new Error(`${name}: no snapshot matching ${pattern}; last: ${latest()}`);
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${out}/${name}` });
  console.log(`  ${name}: ${latest()}`);
}

// (row name, media the page emulates, what the snapshot must show)
const rows = [
  ["web-light.png", { colorScheme: "light", contrast: "no-preference" }, /Background #FFFFFF,.*contrast standard/],
  ["web-dark.png", { colorScheme: "dark", contrast: "no-preference" }, /Background #(?!FFFFFF)\w+,.*contrast standard/],
  ["web-dark-contrast.png", { colorScheme: "dark", contrast: "more" }, /Background #(?!FFFFFF)\w+,.*contrast more/],
];
for (const [index, [name, media, pattern]] of rows.entries()) {
  await page.emulateMedia(media);
  if (index === 0) await page.goto(url);
  await expectSnapshot(pattern, name);
}
await browser.close();
console.log("system-colors-web: passed");
