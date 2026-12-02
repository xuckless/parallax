// The browser's back button in the motion demo (docs/web-history.md), on a Chromium started with
// --remote-debugging-port=<port>. Each case runs in a fresh tab and prints PASS or FAIL:
//   back pops       on top of about:blank: push a page, history.back() pops it (`motion: navigator DidPop`) and stays
//                   on the flutter entry; a second back, on the first route, leaves the app for about:blank.
//   reload          push, back (pop), reload: the page comes back on the flutter entry at the root route, and one back
//                   leaves the app (no dead back press).
//   exit then push  the demo as the tab's first entry: push, back (pop), back (nothing to leave to: the page stays),
//                   push again: the flutter entry is back on top and the next back pops.
// Taps go to the Pages tab and the Push button found by accessible name in the web semantics tree (docs/web-a11y.md),
// at their boxes' centres.
//
// Usage: node scripts/web-back-check.mjs <url> <port>; exits 1 if a case fails.
import { connect, sleep, until } from "./cdp.mjs";

const [url, port] = process.argv.slice(2);
if (!url || !port) {
  console.error("usage: node scripts/web-back-check.mjs <url> <port>");
  process.exit(2);
}

const FLUTTER = '{"flutter":true}';
const devtools = (path) => fetch(`http://127.0.0.1:${port}/json/${path}`, { method: "PUT" });
const check = (ok, message) => {
  if (!ok) throw new Error(message);
};

// A fresh, active tab on `first` (its first history entry), attached, its `motion:` lines in `lines`.
const open = async (first) => {
  const { id } = await (await devtools(`new?${encodeURIComponent(first)}`)).json();
  await devtools(`activate/${id}`);
  const lines = [];
  const tab = await connect(port, (text) => text.includes("motion:") && lines.push(text), id);
  await tab.send("Page.enable");
  await tab.send("Runtime.enable");
  const count = (event) => lines.filter((line) => line.includes(event)).length;
  const state = () => tab.evaluate("JSON.stringify(history.state)");
  const href = () => tab.evaluate("location.href");
  // The elements named `name` with Chromium role `role`, once semantics are on (the enabler's placeholder is
  // activated once per page load).
  const named = async (role, name) => {
    await tab.evaluate(`document.querySelector("px-semantics-placeholder")?.click()`);
    const { root } = await tab.send("DOM.getDocument");
    return (await tab.send("Accessibility.queryAXTree", { nodeId: root.nodeId, accessibleName: name, role })).nodes;
  };
  const press = async (role, name) => {
    let centre;
    await until(`the ${name} ${role}`, async () => {
      const [node] = await named(role, name);
      const [x1, y1, , , x3, y3] = (await tab.send("DOM.getBoxModel", { backendNodeId: node.backendDOMNodeId })).model
        .border;
      centre = [(x1 + x3) / 2, (y1 + y3) / 2];
      return true;
    });
    await tab.tap(...centre);
  };
  const push = async () => {
    const pushes = count("DidPush");
    await press("tab", "Pages");
    await press("button", "Push");
    await until("the push and the flutter entry on top", async () => count("DidPush") > pushes && (await state()) === FLUTTER, 5000);
  };
  const pop = async () => {
    const pops = count("DidPop");
    await tab.evaluate("history.back()");
    await until("the pop", async () => count("DidPop") > pops, 5000);
    await sleep(500);
    check((await state()) === FLUTTER, `after the pop: history.state ${await state()}, not the flutter entry`);
    check(new URL(await href()).href === new URL(url).href, `after the pop: on ${await href()}`);
  };
  const leave = async () => {
    // The page goes away during this call, which may then fail.
    await tab.evaluate("history.back()").catch(() => {});
    await until("leaving the app for about:blank", async () => (await href()) === "about:blank", 5000);
  };
  return { ...tab, id, lines, count, state, href, named, press, push, pop, leave };
};

// Each case: its name, where its tab starts (about:blank when a back may leave the app, else the demo itself) and its
// steps. To add a case: a row.
const CASES = [
  ["back pops", "about:blank", async (tab) => {
    await tab.send("Page.navigate", { url });
    await tab.push();
    await tab.pop();
    await tab.leave();
  }],
  ["reload", "about:blank", async (tab) => {
    await tab.send("Page.navigate", { url });
    await tab.push();
    await tab.pop();
    await tab.send("Page.reload");
    await tab.press("tab", "Pages");
    await until("the root route after the reload", async () =>
      (await tab.named("button", "Push")).length > 0 && (await tab.named("button", "Back")).length === 0);
    check((await tab.state()) === FLUTTER, `after the reload: history.state ${await tab.state()}`);
    await tab.leave();
  }],
  ["exit then push", url, async (tab) => {
    await tab.push();
    await tab.pop();
    await tab.evaluate("history.back()");
    await sleep(1000);
    check(new URL(await tab.href()).href === new URL(url).href, `the exit left the app for ${await tab.href()}`);
    check(tab.count("DidPop") === 1, "the exit popped a page");
    await tab.push();
    await tab.pop();
  }],
];

let failed = 0;
for (const [name, first, run] of CASES) {
  const tab = await open(first);
  try {
    await run(tab);
    console.log(`web-back-check: PASS ${name}`);
  } catch (error) {
    failed++;
    console.log(`web-back-check: FAIL ${name}: ${error.message}\n${tab.lines.join("\n")}`);
  }
  tab.close();
  await devtools(`close/${tab.id}`);
}
process.exit(failed ? 1 : 0);
