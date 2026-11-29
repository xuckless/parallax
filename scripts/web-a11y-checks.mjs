// Checks the web semantics tree (parallax-web, docs/web-a11y.md) in a headless Chromium over the DevTools Protocol:
// the enabler's placeholder, turning semantics on through it, the tree Chromium's accessibility layer reads
// (Accessibility.getFullAXTree) against an expected table, an action going back to GPUI, and the host following the
// canvas at the page's scale. Needs hello served (docs/examples-run.md) and a Chromium started as web-checks.mjs's
// is (--headless=new --remote-debugging-port=<port>). No deps: Node 22's built-in WebSocket.
// Usage: node scripts/web-a11y-checks.mjs <hello url> <chromium debugging port> [--dump]
// --dump prints the reduced tree (role, name, properties) to stdout instead of checking it.
// Prints each check; exits 1 if any fails.

const [url, port, flag] = process.argv.slice(2);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const logs = [];

const page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page");
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
let nextId = 0;
const pending = new Map();
socket.onmessage = (message) => {
  const reply = JSON.parse(message.data);
  if (reply.method === "Runtime.consoleAPICalled") logs.push(reply.params.args.map((a) => a.value ?? "").join(" "));
  if (!pending.has(reply.id)) return;
  const { resolve, reject } = pending.get(reply.id);
  pending.delete(reply.id);
  reply.error ? reject(new Error(reply.error.message)) : resolve(reply.result);
};
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++nextId;
  pending.set(id, { resolve, reject });
  socket.send(JSON.stringify({ id, method, params }));
});
const js = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result.value;
const waitFor = async (expression, ms = 20000) => {
  for (const start = Date.now(); Date.now() - start < ms; await sleep(100)) if (await js(expression)) return true;
  return false;
};

let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`);
  if (!ok) failed++;
};

// Chromium's tree, reduced to what a screen reader reads: unignored nodes, their role, name and states, children
// nested. The page around GPUI (the root web area, the canvas's generic parents) is collapsed.
const axTree = async () => {
  await send("Accessibility.enable");
  const { nodes } = await send("Accessibility.getFullAXTree");
  const byId = new Map(nodes.map((node) => [node.nodeId, node]));
  const reduce = (node) => {
    const children = (node.childIds ?? []).map((id) => byId.get(id)).filter(Boolean).flatMap(reduce);
    if (node.ignored) return children;
    const role = node.role?.value;
    const name = node.name?.value ?? "";
    const states = (node.properties ?? [])
      .filter((p) => ["checked", "pressed", "focusable", "focused", "level", "valuetext", "disabled", "expanded", "live"].includes(p.name))
      .map((p) => `${p.name}=${p.value.value}`);
    // Text runs repeat their parent's text: StaticText under a node already named by it.
    if (["StaticText", "InlineTextBox"].includes(role)) return name ? [{ role: "text", name, states: [], children: [] }] : [];
    if (["generic", "none"].includes(role) && !name && !states.length) return children;
    return [{ role, name, states, children }];
  };
  return reduce(nodes[0]);
};
const print = (tree, depth = 0) =>
  tree.flatMap((node) => [
    `${"  ".repeat(depth)}${node.role} "${node.name}"${node.states.length ? ` [${node.states.join(" ")}]` : ""}`,
    ...print(node.children, depth + 1),
  ]);
const flat = (tree) => tree.flatMap((node) => [node, ...flat(node.children)]);

await send("Runtime.enable");
await send("Page.enable");
await send("Emulation.setFocusEmulationEnabled", { enabled: true });
await send("Page.navigate", { url });
check("window open", await waitFor(`!!document.querySelector("canvas")`) && (await sleep(3000), true));

// The enabler (semantics_helper.dart's desktop placeholder): AT-only, 1x1 just outside the page.
const placeholder = await js(`(() => {
  const p = document.querySelector("px-semantics-placeholder");
  if (!p) return null;
  const r = p.getBoundingClientRect();
  return { role: p.getAttribute("role"), label: p.getAttribute("aria-label"), tabindex: p.getAttribute("tabindex"),
           live: p.getAttribute("aria-live"), rect: [r.left, r.top, r.width, r.height] };
})()`);
check("placeholder shown", placeholder?.role === "button" && placeholder?.label === "Enable accessibility" &&
  placeholder?.tabindex === "0" && placeholder?.live === "polite", JSON.stringify(placeholder));
check("placeholder is 1x1 at -1,-1", JSON.stringify(placeholder?.rect) === "[-1,-1,1,1]", JSON.stringify(placeholder?.rect));
check("no semantics tree before activation", !(await js(`!!document.querySelector("px-semantics-host")`)));

// What a screen reader does to the placeholder: activates it (a click on the element itself).
await js(`document.querySelector("px-semantics-placeholder").click()`);
check("placeholder activation turns semantics on", await waitFor(`!!document.querySelector("px-semantics-host px-semantics")`));
check("placeholder removed", !(await js(`!!document.querySelector("px-semantics-placeholder")`)));
await sleep(1500);

const tree = await axTree();
if (flag === "--dump") {
  console.log(print(tree).join("\n"));
  socket.close();
  process.exit(0);
}

// The host: over the canvas's box, scaled by 1/devicePixelRatio, taking no pointer events.
const host = await js(`(() => {
  const h = document.querySelector("px-semantics-host"), c = document.querySelector("canvas");
  const hr = h.getBoundingClientRect(), cr = c.getBoundingClientRect();
  return { at: [hr.left - cr.left, hr.top - cr.top], transform: h.style.transform, pointer: getComputedStyle(h).pointerEvents,
           dpr: devicePixelRatio };
})()`);
check("host on the canvas's top left", JSON.stringify(host.at) === "[0,0]", JSON.stringify(host));
check("host scaled by 1/devicePixelRatio", host.transform === `scale(${1 / host.dpr})`, host.transform);
check("host takes no pointer events", host.pointer === "none", host.pointer);

// Every semantics element sits inside the canvas's box (bounds and DPR right).
const outside = await js(`(() => {
  const c = document.querySelector("canvas").getBoundingClientRect();
  return [...document.querySelectorAll("px-semantics-host px-semantics")].filter((e) => {
    const r = e.getBoundingClientRect();
    return r.width > 0 && (r.left < c.left - 1 || r.top < c.top - 1 || r.right > c.right + 1 || r.bottom > c.bottom + 1);
  }).map((e) => e.id);
})()`);
check("every element inside the canvas", outside.length === 0, outside.join(" "));

// hello's shared expected table (examples/hello/a11y/expected.json, docs/examples-a11y.md): each node, found by its
// id (AccessKit's author_id, the element's px-semantics-identifier), must read with the Chromium role this table maps
// its AccessKit role to, and its name. A role with no row is a later batch's (docs/web-a11y.md), and is skipped.
// Add a row when parallax-web gains a role.
const WEB_ROLES = {
  Button: { role: "button" },
  CheckBox: { role: "checkbox", checked: (s) => (s.toggled === "True" ? "true" : "false") },
  Switch: { role: "switch", checked: (s) => (s.toggled === "True" ? "true" : "false") },
  Heading: { role: "heading" },
  Image: { role: "image" },
  // The slider's `<input type="range">` inside the node's element is what reads as the slider.
  Slider: { role: "slider", inner: "input" },
  ScrollView: { role: "group" },
};
const { readFileSync, existsSync } = await import("node:fs");
const table = new URL("../examples/hello/a11y/expected.json", import.meta.url);
// The AX node of the element with `id` (or of its `inner` element).
const axOf = async (id, inner) => {
  const { result } = await send("Runtime.evaluate", {
    expression: `document.querySelector('[px-semantics-identifier="${id}"]')${inner ? `?.querySelector("${inner}")` : ""}`,
  });
  if (!result.objectId) return null;
  const { nodes } = await send("Accessibility.getPartialAXTree", { objectId: result.objectId, fetchRelatives: false });
  const node = nodes.find((n) => !n.ignored) ?? nodes[0];
  const property = (name) => node.properties?.find((p) => p.name === name)?.value.value;
  return { role: node.role?.value, name: node.name?.value ?? "", checked: property("checked"), level: property("level") };
};
const click = (id) => js(`document.querySelector('[px-semantics-identifier="${id}"]').click()`);
if (existsSync(table)) {
  const expected = JSON.parse(readFileSync(table, "utf8"));
  // A screen reader's activation of the entry button opens the screen (GPUI's Click fallback).
  check(`entry ${expected.entry.id} reads as a button`, (await axOf(expected.entry.id))?.role === "button");
  await click(expected.entry.id);
  check("the screen opens", await waitFor(`!!document.querySelector('[px-semantics-identifier="${expected.nodes[0].id}"]')`));
  await sleep(500);
  const skipped = {};
  for (const row of expected.nodes) {
    const web = WEB_ROLES[row.role];
    if (!web) {
      (skipped[row.role] ??= []).push(row.id);
      continue;
    }
    const ax = await axOf(row.id, web.inner);
    const ok = ax && ax.role === web.role && ax.name === row.name &&
      (!web.checked || ax.checked === web.checked(row.states)) &&
      // AccessKit counts a heading level from 0 (the table), ARIA from 1 (the browser).
      (row.states.level === undefined || ax.level === row.states.level + 1);
    check(`${row.id} reads as ${web.role} "${row.name}"`, ok, JSON.stringify(ax));
  }
  for (const [role, ids] of Object.entries(skipped)) console.log(`skip ${role} (a later batch's role): ${ids.length} nodes`);
  // Actions: a screen reader's click reaches GPUI, and GPUI's next tree reaches the DOM. The counter (a Status, a
  // later batch's role) is read as its element's text.
  const counterText = () => js(`document.querySelector('[px-semantics-identifier="a11y-counter"]')?.textContent`);
  await click("a11y-increment");
  await sleep(500);
  check("clicking Add one counts", (await counterText()) === "Count: 1", await counterText());
  await click("a11y-checkbox");
  await sleep(500);
  check("clicking the check box checks it", (await axOf("a11y-checkbox"))?.checked === "true");
  // A screen reader steps the slider's `<input type="range">` (incrementable.dart's `change`): GPUI's Increment.
  await js(`(() => {
    const input = document.querySelector('[px-semantics-identifier="a11y-slider"] input');
    input.value = String(Number(input.value) + 1);
    input.dispatchEvent(new Event("change"));
  })()`);
  await sleep(500);
  const valuetext = () => js(`document.querySelector('[px-semantics-identifier="a11y-slider"] input').getAttribute("aria-valuetext")`);
  check("stepping the slider up increments it", (await valuetext()) === "60", await valuetext());
} else {
  console.log("skip the expected table: examples/hello/a11y/expected.json is not here yet");
}

// Text scale (patch 0078): the browser's font size setting is the root font size; 24 px over 16 is 1.5.
await js(`document.documentElement.style.fontSize = "24px"`);
const scaled = async () => logs.some((line) => line.includes("text scale factor 1.5"));
for (const start = Date.now(); Date.now() - start < 5000 && !(await scaled()); ) await sleep(100);
check("a 24 px root font size is text scale 1.5", await scaled());
await js(`document.documentElement.style.fontSize = ""`);

socket.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
