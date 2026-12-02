// The motion demo's no-idle-frames check in a browser (docs/motion-idle-check.md), on a Chromium started with
// --remote-debugging-port=<port>: loads <url>, waits for the demo's idle line and checks it said 0 frames, then checks
// the browser ran no requestAnimationFrame callback in that idle window either. gpui_web draws only from its rAF
// callback and asks for one only when there is work, so 0 callbacks means the page cost nothing while idle.
//
// Usage: node scripts/motion-idle-check.mjs <url> <port>   (motion-idle-check.sh web runs it)
import { connect } from "./cdp.mjs";

const [url, port] = process.argv.slice(2);
if (!url || !port) {
  console.error("usage: node scripts/motion-idle-check.mjs <url> <port>");
  process.exit(2);
}

// Counts rAF callbacks, and notes the count when the app logs the idle window's start and end (the log calls run
// in the page, so the marks are exact).
const counter = `(() => {
  let ran = 0;
  const request = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) => request((time) => { ran += 1; callback(time); });
  const marks = { start: null, end: null };
  window.motionIdleMarks = marks;
  for (const level of ["debug", "info", "log", "warn"]) {
    const write = console[level].bind(console);
    console[level] = (...args) => {
      const text = args.join(" ");
      if (text.includes("motion: idle window starts")) marks.start = ran;
      if (text.includes("motion: idle frames")) marks.end = ran;
      write(...args);
    };
  }
})();`;

let line = null;
const { send, close } = await connect(port, (text) => {
  if (text.includes("motion:")) console.log(`page: ${text}`);
  if (text.includes("motion: idle frames")) line = text;
});
await send("Page.enable");
await send("Runtime.enable");
await send("Page.addScriptToEvaluateOnNewDocument", { source: counter });
await send("Page.navigate", { url });

// A cold page compiles the wasm first; the demo logs its line SETTLE + IDLE (5 s) after the window opens.
const deadline = Date.now() + 120_000;
while (!line && Date.now() < deadline) await new Promise((resolve) => setTimeout(resolve, 250));
let failed = !line;
if (line) {
  const { result } = await send("Runtime.evaluate", { expression: "JSON.stringify(window.motionIdleMarks)" });
  const marks = JSON.parse(result.value);
  const frames = Number(/idle frames (\d+)/.exec(line)?.[1]);
  const callbacks = marks.end - marks.start;
  console.log(`motion-idle-check web: ${frames} GPUI frames, ${callbacks} rAF callbacks in the idle window (${marks.start} before)`);
  failed = frames !== 0 || callbacks !== 0 || !(marks.start > 1);
} else {
  console.log("motion-idle-check web: FAIL: no idle line within 120 s");
}
close();
process.exit(failed ? 1 : 0);
