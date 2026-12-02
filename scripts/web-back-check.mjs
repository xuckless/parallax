// The browser's back button in the motion demo (docs/web-history.md), on a Chromium started with
// --remote-debugging-port=<port>: sizes the page to 500x600, loads <url> on top of about:blank, opens Pages, pushes a
// page, then goes back by script (history.back(), as the back button does) twice. The first back must pop the page
// (the demo logs `motion: navigator DidPop`) and leave the page on its flutter entry; the second, on the first route,
// must leave the app for about:blank. Taps go to the demo's buttons by position (the layout at 500x600).
//
// Usage: node scripts/web-back-check.mjs <url> <port>
import { connect } from "./cdp.mjs";

const [url, port] = process.argv.slice(2);
if (!url || !port) {
  console.error("usage: node scripts/web-back-check.mjs <url> <port>");
  process.exit(2);
}

// Where the demo's buttons are at 500x600, in CSS pixels (Push under the transition picker). To add one: a row.
const BUTTONS = { pages: [416, 29], push: [42, 205] };

const lines = [];
const { send, close } = await connect(port, (text) => {
  if (text.includes("motion:")) lines.push(text);
});
await send("Page.enable");
await send("Runtime.enable");
const evaluate = async (expression) =>
  (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result.value;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// A test that throws (the page is navigating away) counts as not yet.
const until = async (what, test, ms = 30000) => {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) {
    if (await test().catch(() => false)) return;
  }
  throw new Error(`timed out waiting for ${what}`);
};
const tap = async ([x, y]) => {
  for (const type of ["mousePressed", "mouseReleased"]) {
    await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  }
  await sleep(600);
};
const fail = (message) => {
  console.error(`web-back-check: FAIL: ${message}\n${lines.join("\n")}`);
  close();
  process.exit(1);
};

await send("Emulation.setDeviceMetricsOverride", { width: 500, height: 600, deviceScaleFactor: 1, mobile: false });
await send("Page.navigate", { url: "about:blank" });
await sleep(300);
await send("Page.navigate", { url });
lines.length = 0;
await until("the window", async () => lines.some((line) => line.includes("motion: window open")));
await sleep(1000);
await tap(BUTTONS.pages);
await tap(BUTTONS.push);
if (!lines.some((line) => line.includes("DidPush"))) fail("the push did not reach the navigator");
const pushed = await evaluate("[history.length, JSON.stringify(history.state)]");
console.log(`web-back-check: pushed; history ${pushed}`);
if (pushed[1] !== '{"flutter":true}') fail(`expected the flutter entry on top, got ${pushed[1]}`);

await evaluate("history.back()");
await until("the pop", async () => lines.some((line) => line.includes("DidPop")), 5000).catch((e) => fail(e.message));
await sleep(500);
const popped = await evaluate("[history.length, JSON.stringify(history.state), location.href]");
console.log(`web-back-check: popped; history ${popped}`);
if (popped[1] !== '{"flutter":true}' || popped[2] !== url) fail("the back did not stay on the app's flutter entry");

// The page goes away during this call, which may then fail.
await evaluate("history.back()").catch(() => {});
await until("leaving the app", async () => (await evaluate("location.href")) === "about:blank", 5000).catch((e) =>
  fail(e.message),
);
console.log("web-back-check: the second back left the app");
close();
