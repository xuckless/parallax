// Checks the web semantics tree (parallax-web, docs/web-a11y.md) in a headless Chromium over the DevTools Protocol:
// the enabler's placeholder, turning semantics on through it, the tree Chromium's accessibility layer reads
// (Accessibility.getFullAXTree) against an expected table, an action going back to GPUI, and the host following the
// canvas at the page's scale. Needs hello served (docs/examples-run.md) and a Chromium started as web-checks.mjs's
// is (--headless=new --remote-debugging-port=<port>). No deps: Node 22's built-in WebSocket.
// Usage: node scripts/web-a11y-checks.mjs <hello url> <chromium debugging port> [--dump | native-view]
// --dump prints the reduced tree (role, name, properties) to stdout instead of checking it. native-view checks the
// native-view example (its url) instead of hello: each view's placeholder owns the view's element.
// Prints each check; exits 1 if any fails.

const [url, port, flag] = process.argv.slice(2);
// An Android phone: touch input, and the user agent that makes gpui_web treat the browser as mobile (web-checks.mjs).
const ANDROID = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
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

// GPUI's canvas, which the host follows (it sits right after it): a native view may be a canvas too.
const GPUI_CANVAS = `document.querySelector("px-semantics-host").previousElementSibling`;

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

// What a screen reader does to the placeholder: activates it (a click on the element itself; on a phone, at its centre).
const activate = async () => {
  await js(`(() => {
    const p = document.querySelector("px-semantics-placeholder"), r = p.getBoundingClientRect();
    p.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 }));
  })()`);
  return waitFor(`!!document.querySelector("px-semantics-host px-semantics")`);
};
check("placeholder activation turns semantics on", await activate());
check("placeholder removed", !(await js(`!!document.querySelector("px-semantics-placeholder")`)));
await sleep(1500);

// The root takes the window's size (GPUI's root node has none): the canvas's box.
const root = await js(`(() => {
  const r = document.querySelector("px-semantics-host > px-semantics").getBoundingClientRect();
  const c = ${GPUI_CANVAS}.getBoundingClientRect();
  return [Math.round(r.width - c.width), Math.round(r.height - c.height), Math.round(c.width)];
})()`);
check("the root element covers the canvas", root[0] === 0 && root[1] === 0 && root[2] > 0, JSON.stringify(root));

// The native-view example: each view's placeholder element owns the element hosting the view
// (platform_view.dart's `aria-owns`, patch 0086), so the view's own content reads under the placeholder.
if (flag === "native-view") {
  const owners = await js(`[...document.querySelectorAll("px-semantics-host [aria-owns]")]
    .map((e) => e.getAttribute("aria-owns")).filter((o) => o.startsWith("gpui-native-view-"))`);
  check("every native view has a placeholder that owns its element", owners.length === 4, JSON.stringify(owners));
  const hosted = await js(`${JSON.stringify(owners)}.map((id) => !!document.getElementById(id)?.firstElementChild)`);
  check("each owned element hosts its view", hosted.length > 0 && hosted.every(Boolean), JSON.stringify(hosted));
  const { result } = await send("Runtime.evaluate", {
    expression: `document.querySelector('[aria-owns^="gpui-native-view-"]')`,
  });
  const { nodes } = await send("Accessibility.getPartialAXTree", { objectId: result.objectId, fetchRelatives: true });
  const placeholder = nodes.find((n) => n.backendDOMNodeId && !n.ignored && n.childIds?.length);
  check("the placeholder's accessibility node has the view under it", !!placeholder, JSON.stringify(nodes.map((n) => n.role?.value)));
  socket.close();
  console.log(failed ? `${failed} failed` : "all passed");
  process.exit(failed ? 1 : 0);
}

const tree = await axTree();
if (flag === "--dump") {
  console.log(print(tree).join("\n"));
  socket.close();
  process.exit(0);
}

// The host: over the canvas's box, scaled by 1/devicePixelRatio, taking no pointer events.
const host = await js(`(() => {
  const h = document.querySelector("px-semantics-host"), c = ${GPUI_CANVAS};
  const hr = h.getBoundingClientRect(), cr = c.getBoundingClientRect();
  return { at: [hr.left - cr.left, hr.top - cr.top], transform: h.style.transform, pointer: getComputedStyle(h).pointerEvents,
           dpr: devicePixelRatio };
})()`);
check("host on the canvas's top left", JSON.stringify(host.at) === "[0,0]", JSON.stringify(host));
check("host scaled by 1/devicePixelRatio", host.transform === `scale(${1 / host.dpr})`, host.transform);
check("host takes no pointer events", host.pointer === "none", host.pointer);

// Every semantics element sits inside the canvas's box (bounds and DPR right).
const outside = await js(`(() => {
  const c = ${GPUI_CANVAS}.getBoundingClientRect();
  return [...document.querySelectorAll("px-semantics-host px-semantics")].filter((e) => {
    const r = e.getBoundingClientRect();
    return r.width > 0 && (r.left < c.left - 1 || r.top < c.top - 1 || r.right > c.right + 1 || r.bottom > c.bottom + 1);
  }).map((e) => e.id);
})()`);
check("every element inside the canvas", outside.length === 0, outside.join(" "));

// hello's shared expected table (examples/hello/a11y/expected.json, docs/examples-a11y.md): each node, found by its
// id (AccessKit's author_id, the element's px-semantics-identifier), must read with the Chromium role this table maps
// its AccessKit role to, and its name. Every role in the table needs a row (a missing one fails). Add a row when
// hello gains a role.
const WEB_ROLES = {
  Button: { role: "button" },
  CheckBox: { role: "checkbox", checked: (s) => (s.toggled === "True" ? "true" : "false") },
  Switch: { role: "switch", checked: (s) => (s.toggled === "True" ? "true" : "false") },
  Heading: { role: "heading" },
  Image: { role: "image" },
  // The slider's `<input type="range">` inside the node's element is what reads as the slider.
  Slider: { role: "slider", inner: "input" },
  ScrollView: { role: "group" },
  Status: { role: "status" },
  // The text field's `<input>` reads as the field until it has focus (then GPUI's IME mirror does).
  TextInput: { role: "textbox", inner: "input" },
  // AccessKit's list scrolls itself: a scrollable `role="list"`.
  List: { role: "list" },
  // ARIA counts from 1 (AccessKit from 0); the set's size is on the list (patch 0080).
  ListItem: { role: "listitem", set: true },
  Dialog: { role: "dialog" },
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
  return { role: node.role?.value, name: node.name?.value ?? "", checked: property("checked"), level: property("level"),
           modal: property("modal") };
};
// The `aria-posinset` and `aria-setsize` of the element with `id`.
const setOf = (id) => js(`(() => {
  const e = document.querySelector('[px-semantics-identifier="${id}"]');
  return e && [Number(e.getAttribute("aria-posinset")), Number(e.getAttribute("aria-setsize"))];
})()`);
// What has DOM focus: a semantics element's id, the IME mirror (`mirror`) or the tag.
const focused = () => js(`(() => {
  const a = document.activeElement;
  if (!a) return null;
  if (a.id === "px-text-editing-element") return "mirror";
  return a.closest("[px-semantics-identifier]")?.getAttribute("px-semantics-identifier") ?? a.tagName;
})()`);
const click = (id) => js(`document.querySelector('[px-semantics-identifier="${id}"]').click()`);
if (existsSync(table)) {
  const expected = JSON.parse(readFileSync(table, "utf8"));
  // A screen reader's activation of the entry button opens the screen (GPUI's Click fallback).
  check(`entry ${expected.entry.id} reads as a button`, (await axOf(expected.entry.id))?.role === "button");
  await click(expected.entry.id);
  check("the screen opens", await waitFor(`!!document.querySelector('[px-semantics-identifier="${expected.nodes[0].id}"]')`));
  await sleep(500);
  const readsAsRow = async (row) => {
    const web = WEB_ROLES[row.role];
    if (!web) return check(`${row.id}: ${row.role} has a web row`, false);
    const ax = await axOf(row.id, web.inner);
    let ok = ax && ax.role === web.role && ax.name === row.name &&
      (!web.checked || ax.checked === web.checked(row.states)) &&
      (row.states.level === undefined || ax.level === row.states.level + 1) &&
      (row.states.modal === undefined || ax.modal === row.states.modal);
    let detail = JSON.stringify(ax);
    if (web.set) {
      const set = await setOf(row.id);
      const size = expected.nodes.find((n) => n.id === row.parent)?.states.size_of_set;
      ok = ok && set?.[0] === row.states.position_in_set + 1 && set?.[1] === size;
      detail += ` set ${JSON.stringify(set)}`;
    }
    check(`${row.id} reads as ${web.role} "${row.name}"`, ok, detail);
  };
  for (const row of expected.nodes) await readsAsRow(row);
  // Actions: a screen reader's click reaches GPUI, and GPUI's next tree reaches the DOM.
  const counterName = async () => (await axOf("a11y-counter"))?.name;
  await click("a11y-increment");
  await sleep(500);
  check("clicking Add one counts", (await counterName()) === "Count: 1", await counterName());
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

  // The text field (text_field.dart): focusing its `<input>` focuses the field in GPUI, which edits it in its IME
  // mirror: the mirror takes DOM focus, labelled as the field, and the field's element owns it (patch 0085).
  await js(`document.querySelector('[px-semantics-identifier="Name"] input').focus()`);
  check("focusing the text field hands DOM focus to the IME mirror", await waitFor(`document.activeElement?.id === "px-text-editing-element"`, 3000), await focused());
  const mirror = await js(`(() => {
    const m = document.getElementById("px-text-editing-element");
    return m && { label: m.getAttribute("aria-label"), owner: document.querySelector('[aria-owns="px-text-editing-element"]')?.getAttribute("px-semantics-identifier") };
  })()`);
  check("the mirror reads as the field, owned by its element", mirror?.label === "Name" && mirror?.owner === "Name", JSON.stringify(mirror));
  await send("Input.insertText", { text: "Ada" });
  await sleep(500);
  // Focus moves on (a screen reader focusing Add one): the field's own `<input>` is back, with GPUI's new value.
  await js(`document.querySelector('[px-semantics-identifier="a11y-increment"]').focus()`);
  await sleep(500);
  const typed = await js(`document.querySelector('[px-semantics-identifier="Name"] input').value`);
  check("typing in the mirror reaches the field", typed === "Ada", typed);
  check("a semantics element focused after the field keeps DOM focus", (await focused()) === "a11y-increment", await focused());

  // The modal dialog (route.dart): it reads as a modal dialog, and its Close button (which GPUI focuses) has focus.
  // The button is below the list: a screen reader moving to it scrolls the screen's element, which scrolls GPUI.
  await js(`document.querySelector('[px-semantics-identifier="a11y-open-dialog"]').scrollIntoView({ block: "center" })`);
  await sleep(800);
  await click("a11y-open-dialog");
  await waitFor(`!!document.querySelector('[px-semantics-identifier="a11y-dialog"]')`, 3000);
  await sleep(300);
  const dialogRows = expected.actions.find((a) => a.id === "a11y-open-dialog").expect;
  for (const row of dialogRows) await readsAsRow(row);
  check("the dialog's Close button has focus", (await focused()) === "a11y-dialog-close", await focused());
  await click("a11y-dialog-close");
  check("closing the dialog removes it", await waitFor(`!document.querySelector('[px-semantics-identifier="a11y-dialog"]')`, 3000));
  await js(`document.querySelector('[px-semantics-identifier="a11y-back"]').scrollIntoView({ block: "center" })`);
  await sleep(800);
  await click("a11y-back");
  check("Back returns to the main screen", await waitFor(`!!document.querySelector('[px-semantics-identifier="${expected.entry.id}"]')`, 3000));
} else {
  console.log("skip the expected table: examples/hello/a11y/expected.json is not here yet");
}

// Text scale (patch 0078): the browser's font size setting is the root font size; 24 px over 16 is 1.5.
await js(`document.documentElement.style.fontSize = "24px"`);
const scaled = async () => logs.some((line) => line.includes("text scale factor 1.5"));
for (const start = Date.now(); Date.now() - start < 5000 && !(await scaled()); ) await sleep(100);
check("a 24 px root font size is text scale 1.5", await scaled());
await js(`document.documentElement.style.fontSize = ""`);

// On a touch browser (TalkBack in Chrome): a semantics element a screen reader focuses after a text field keeps DOM
// focus (gpui_web's keyboard-hide path used to take it back for its IME mirror: patch 0085).
await send("Emulation.setUserAgentOverride", { userAgent: ANDROID });
await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
await send("Page.navigate", { url });
await waitFor(`!!document.querySelector("px-semantics-placeholder")`);
check("touch: placeholder activation turns semantics on", await activate());
await sleep(1000);
await click("a11y-open");
await waitFor(`!!document.querySelector('[px-semantics-identifier="Name"]')`, 5000);
await sleep(500);
await js(`document.querySelector('[px-semantics-identifier="Name"] input').focus()`);
check("touch: focusing the text field hands DOM focus to the IME mirror", await waitFor(`document.activeElement?.id === "px-text-editing-element"`, 3000), await focused());
await js(`document.querySelector('[px-semantics-identifier="a11y-increment"]').focus()`);
await sleep(800);
check("touch: a semantics element focused after the field keeps DOM focus", (await focused()) === "a11y-increment", await focused());

socket.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
