// The web half of scripts/speed-numbers.py (docs/speed.md), on a Chromium started with --remote-debugging-port=<port>:
// loads <url> and prints the app's `speed:` console lines, after one of its own with the time the load was asked for.
// It runs until the caller stops it, so the page is still there to have its memory read.
//
// Usage: node scripts/speed-web.mjs <url> <port>
import { connect } from "./cdp.mjs";

const [url, port] = process.argv.slice(2);
if (!url || !port) {
  console.error("usage: node scripts/speed-web.mjs <url> <port>");
  process.exit(2);
}
const { send } = await connect(port, (text) => {
  if (text.includes("speed: ")) console.log(text);
});
await send("Page.enable");
await send("Runtime.enable");
console.log(`speed: launch unix_ms=${Date.now()}`);
await send("Page.navigate", { url });
