// The web side of scripts/widgets-checks.py (docs/widgets-checks.md): holds one page of examples/widgets in a
// browser through Playwright and answers the driver's commands, one JSON array a line on stdin, one JSON reply a line
// on stdout ({"ok": true, "result": …} or {"ok": false, "error": "…"}).
// Usage: node scripts/widgets-web.mjs <widgets url> <chromium:<debugging port> | firefox | firefox-touch>
//   chromium: a Chromium started as web-checks.mjs's is (--headless=new --remote-debugging-port=<port>
//   --touch-events=enabled), attached over CDP; firefox (a mouse) and firefox-touch (a touchscreen): Playwright's
//   build, launched here. Playwright comes from
//   PLAYWRIGHT_DIR (a folder whose node_modules holds it), its browsers from PLAYWRIGHT_BROWSERS_PATH.
// Commands (coordinates in CSS px):
//   ["launch"]                 load the page afresh, wait for "window open", turn semantics on (the placeholder a
//                              screen reader activates, web-a11y.md)
//   ["dump"]                   every semantics element with an id: [{id, role, name, value, toggled, focused: null, bounds}]
//   ["click", x, y]            a left mouse click    ["tap", x, y]   a touch tap
//   ["key", "Enter"]           a key press (Playwright's key names)    ["type", "Ada"]   text typed
//   ["a11y", id, "Click"]      a screen reader's activation of the element: a click on it
//   ["a11y", id, "SetValue", {"value": "Ada"}]   a screen reader user's entry: focus the field's input, select all, type
//   ["a11y", id, "CustomAction", {"label": "Move down"}]   a screen reader's custom action: its button's click (the
//                              buttons follow the node's element, web-a11y.md)
import { createRequire } from "node:module";
import { createInterface } from "node:readline";

const [url, browser] = process.argv.slice(2);
const playwright = createRequire(`${process.env.PLAYWRIGHT_DIR}/`)("playwright");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const logs = [];

// The page and how it touches: Chromium through CDP's touch events (the context Playwright attaches to has no touch),
// Firefox through a context with touch on.
let page, touch;
if (browser.startsWith("chromium:")) {
  const instance = await playwright.chromium.connectOverCDP(`http://127.0.0.1:${browser.split(":")[1]}`);
  const context = instance.contexts()[0];
  page = context.pages()[0] ?? (await context.newPage());
  const cdp = await context.newCDPSession(page);
  touch = async (x, y) => {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
    await sleep(60);
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  };
} else if (browser === "firefox" || browser === "firefox-touch") {
  // Firefox refuses WebGL on a software GL (a GPU-less CI runner's llvmpipe) unless forced; GPUI needs WebGL2 there.
  // A page with touch on gets no pointer events from Playwright's mouse, so touch is its own mode.
  const instance = await playwright.firefox.launch({ firefoxUserPrefs: { "webgl.force-enabled": true } });
  const hasTouch = browser === "firefox-touch";
  const context = await instance.newContext({ viewport: { width: 412, height: 915 }, hasTouch });
  page = await context.newPage();
  touch = (x, y) => page.touchscreen.tap(x, y);
} else {
  throw new Error(`widgets-web: unknown browser ${browser}`);
}
page.on("console", (message) => logs.push(message.text()));
page.on("pageerror", (error) => logs.push(`page error: ${error.message}`));

// The element a screen reader reads for a node: the node's own, or the input inside it (text fields, sliders).
const element = (id) => `(() => {
  const e = document.querySelector('[px-semantics-identifier="${id}"]');
  return e?.querySelector(":scope > input, :scope > textarea") ?? e;
})()`;

const commands = {
  launch: async () => {
    logs.length = 0;
    await page.goto(url);
    for (let i = 0; i < 150 && !logs.some((line) => line.includes("window open")); i++) await sleep(200);
    if (!logs.some((line) => line.includes("window open"))) throw new Error(`no "window open": ${logs.slice(-10).join(" | ")}`);
    await page.waitForSelector("px-semantics-placeholder", { state: "attached", timeout: 20000 });
    await page.evaluate(() => document.querySelector("px-semantics-placeholder").click());
    await page.waitForSelector("px-semantics-host px-semantics", { state: "attached", timeout: 20000 });
    await sleep(500);
  },
  // Names and values as a screen reader gets them (Chromium's accessibility layer reads the same, web-a11y.md):
  // the name is aria-label, else the element's text (parallax-web writes a leaf's label as text). Focus is not
  // reported: GPUI's focus reaches the DOM only for text fields (their IME mirror).
  dump: () =>
    page.evaluate(() => {
      const ownText = (element) =>
        [...element.childNodes].filter((child) => child.nodeType === Node.TEXT_NODE).map((child) => child.data).join("");
      // Role → where ARIA reads its value from; a role without a row has none (a button's value is in its name, as
      // Flutter writes it). Add a row when a role gains a value.
      const VALUE = {
        textbox: (input) => input.value,
        // A range reads its aria-valuetext, else its number.
        slider: (read) => read.getAttribute("aria-valuetext") ?? read.getAttribute("aria-valuenow"),
        spinbutton: (read) => read.getAttribute("aria-valuetext") ?? read.getAttribute("aria-valuenow"),
        progressbar: (read) => read.getAttribute("aria-valuetext") ?? read.getAttribute("aria-valuenow"),
        // An editable combo box is its field (an input): its value. APG's select-only combo box: its content is its
        // value, its label its name; one with children (a Clear button) joins the value to its name, as Flutter.
        combobox: (read) => ("value" in read ? read.value : ownText(read) || null),
      };
      return [...document.querySelectorAll("[px-semantics-identifier]")].map((node) => {
        const input = node.querySelector(":scope > input, :scope > textarea");
        const read = input ?? node;
        const box = node.getBoundingClientRect();
        // An explicit role, else the element's own: a text field's input, a heading's <h1>…<h6>.
        const role =
          read.getAttribute("role") ?? (input ? "textbox" : /^H[1-6]$/.test(read.tagName) ? "heading" : null);
        const label = read.getAttribute("aria-label") ?? node.getAttribute("aria-label");
        return {
          id: node.getAttribute("px-semantics-identifier"),
          role,
          name: label ?? (role === "combobox" ? null : node.textContent.trim() || null),
          value: VALUE[role]?.(read) ?? (input ? input.value : null),
          toggled: read.getAttribute("aria-checked"),
          focused: null,
          bounds: [box.left, box.top, box.width, box.height],
        };
      });
    }),
  // Moved there first and held a moment, as a hand does: Firefox drops a press with no move before it.
  click: async (x, y) => {
    await page.mouse.move(x, y);
    await page.mouse.click(x, y, { delay: 50 });
  },
  tap: (x, y) => touch(x, y),
  key: (key) => page.keyboard.press(key),
  type: (text) => page.keyboard.type(text),
  a11y: async (id, action, data) => {
    if (action === "Click") return page.evaluate(`${element(id)}.click()`);
    if (action === "SetValue") {
      await page.evaluate(`${element(id)}.focus()`);
      await sleep(200);
      // SetValue replaces the value, as AccessKit's and Android's ACTION_SET_TEXT do: select what is there first.
      await page.keyboard.press("ControlOrMeta+a");
      return page.keyboard.insertText(data.value);
    }
    if (action === "CustomAction") {
      // A custom action is a labelled button among the ones right after the node's element (patch 0120, web-a11y.md).
      return page.evaluate(([id, label]) => {
        let next = document.querySelector(`[px-semantics-identifier="${id}"]`).nextElementSibling;
        while (next?.tagName === "BUTTON" && next.getAttribute("aria-label") !== label) next = next.nextElementSibling;
        if (next?.tagName !== "BUTTON") throw new Error(`no custom action ${label} on ${id}`);
        next.click();
      }, [id, data.label]);
    }
    throw new Error(`widgets-web: no screen reader action ${action}`);
  },
  quit: async () => {
    process.stdout.write(`${JSON.stringify({ ok: true })}\n`);
    process.exit(0);
  },
};

for await (const line of createInterface({ input: process.stdin })) {
  const [command, ...args] = JSON.parse(line);
  let reply;
  try {
    reply = { ok: true, result: (await commands[command](...args)) ?? null };
  } catch (error) {
    reply = { ok: false, error: String(error?.message ?? error) };
  }
  process.stdout.write(`${JSON.stringify(reply)}\n`);
}
