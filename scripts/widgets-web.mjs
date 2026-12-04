// The web side of scripts/widgets-checks.py (docs/widgets-checks.md): holds one page of examples/widgets in a
// browser through Playwright and answers the driver's commands, one JSON array a line on stdin, one JSON reply a line
// on stdout ({"ok": true, "result": …} or {"ok": false, "error": "…"}).
// Usage: node scripts/widgets-web.mjs <widgets url> <chromium:<debugging port> | firefox | firefox-touch>
//   chromium: a Chromium started as web-checks.mjs's is (--headless=new --remote-debugging-port=<port>
//   --touch-events=enabled), attached over CDP; firefox (a mouse) and firefox-touch (a touchscreen): Playwright's
//   build, launched here. Playwright comes from
//   PLAYWRIGHT_DIR (a folder whose node_modules holds it), its browsers from PLAYWRIGHT_BROWSERS_PATH.
// Commands (coordinates in CSS px):
//   ["launch", query]          load the page afresh (with the query, if given: the demo's launch options), wait for
//                              "window open", turn semantics on (the placeholder a screen reader activates, web-a11y.md)
//   ["dump"]                   every semantics element with an id: [{id, role, name, value, toggled, focused: null, bounds}]
//   ["click", x, y]            a left mouse click    ["tap", x, y]   a touch tap; each returns once the page drew
//                              the frame after it
//   ["right-click", x, y]      a right mouse click   ["hold", x, y, ms]   a finger held still for ms (Chromium)
//   ["key", "Enter"]           a key press (Playwright's key names)    ["type", "Ada"]   text typed
//   ["a11y", id, "Click"]      a screen reader's activation of the element: a click on it
//   ["a11y", id, "SetValue", {"value": "Ada"}]   a screen reader user's entry: focus the field's input, select all, type
//   ["os-up", locator], ["os-button", which]   browser UI outside the page: a file chooser, a download, a spied
//                              showPicker, share or showSaveFilePicker call (docs/native-ui-web.md)
//   ["a11y", id, "CustomAction", {"label": "Move down"}]   a screen reader's custom action: its button's click (the
//                              buttons follow the node's element, web-a11y.md)
import { createRequire } from "node:module";
import { createInterface } from "node:readline";

const [url, browser] = process.argv.slice(2);
const playwright = createRequire(`${process.env.PLAYWRIGHT_DIR}/`)("playwright");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const logs = [];
// Resolves once the page has drawn the frame after an input: GPUI's web window takes the input on its DOM event and
// draws (parallax-web's semantics DOM with it) on the next animation frame, so two frames on that frame is done.
// A wait on a condition instead of a pause, as Playwright's auto-wait: its double rAF, ported from Playwright
// packages/playwright-core/src/server/frames.ts `rafrafTimeout` @ 031ea3ec9c405e52849267055b08b612bc456483,
// Copyright (c) Microsoft Corporation, Apache-2.0, see third_party/playwright/PORTED.md.
const drawn = () => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

// The page and how it touches: Chromium through CDP's touch events (the context Playwright attaches to has no touch),
// Firefox through a context with touch on. `hold` keeps a finger down for `ms`: Chromium only, as Playwright's
// touchscreen (Firefox's) only taps.
let page, touch, hold;
if (browser.startsWith("chromium:")) {
  const instance = await playwright.chromium.connectOverCDP(`http://127.0.0.1:${browser.split(":")[1]}`);
  const context = instance.contexts()[0];
  page = context.pages()[0] ?? (await context.newPage());
  const cdp = await context.newCDPSession(page);
  hold = async (x, y, ms) => {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
    await sleep(ms);
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  };
  touch = (x, y) => hold(x, y, 60);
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
// The browser UI no driver reaches (docs/native-ui-web.md): `showPicker()`, `navigator.share` and
// `showSaveFilePicker` open nothing Playwright can see, so an init script (Playwright's `addInitScript`) puts spies in
// their place before the page runs. Each records its call and whether the page had user activation then; `settle`
// answers it as the person would. Chromium gets all three (headless Chromium on Linux has no share); Firefox only
// showPicker, so its share takes the fallback and its save the `<a download>`.
const SPIES = (shareToo) => `(() => {
  const spy = (window.__nativeUi = { calls: [], settle: null });
  const record = (kind, detail) => spy.calls.push({ kind, ...detail,
    active: navigator.userActivation ? navigator.userActivation.isActive : null });
  const abort = () => new DOMException("The person dismissed it", "AbortError");
  HTMLInputElement.prototype.showPicker = function () {
    record("showPicker", { type: this.type, value: this.value, min: this.min, max: this.max, step: this.step });
    const input = this;
    spy.settle = (value) => {
      if (value === null) return window.dispatchEvent(new PointerEvent("pointerdown"));
      input.value = value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new Event("change", { bubbles: true }));
      // The press outside that closes the picker: a time ends there (Chromium sends \`change\` per column).
      window.dispatchEvent(new PointerEvent("pointerdown"));
    };
  };
  if (!${shareToo}) {
    // Playwright's Firefox intercepts a file chooser by closing it, which fires a \`cancel\` before \`setFiles\` fires
    // \`change\` (an empty \`change\` for none): keep that \`cancel\` from the page, as no person dismissed anything.
    window.addEventListener("cancel", (event) => {
      if (event.target instanceof HTMLInputElement && event.target.type === "file") event.stopImmediatePropagation();
    }, true);
    return;
  }
  navigator.canShare = () => true;
  navigator.share = (data) => new Promise((resolve, reject) => {
    record("share", { text: data.text, url: data.url });
    spy.settle = (value) => (value === null ? reject(abort()) : resolve());
  });
  window.showSaveFilePicker = (options) => new Promise((resolve, reject) => {
    record("showSaveFilePicker", { name: options.suggestedName });
    const name = options.suggestedName;
    const writable = { write: async (data) => record("write", { size: data.byteLength ?? data.size }),
      close: async () => record("close", {}) };
    spy.settle = (value) => (value === null ? reject(abort()) : resolve({ name, createWritable: async () => writable }));
  });
})()`;
await page.context().addInitScript(SPIES(browser.startsWith("chromium:")));
// The file inputs and downloads the page opens: Playwright's own events (its filechooser interception).
let chooser = null;
const downloads = [];
page.on("filechooser", (opened) => (chooser = opened));
page.on("download", (download) => downloads.push(download.suggestedFilename()));
page.on("console", (message) => logs.push(message.text()));
page.on("pageerror", (error) => logs.push(`page error: ${error.message}`));

// The element a screen reader reads for a node: the node's own, or the input inside it (text fields, sliders).
const element = (id) => `(() => {
  const e = document.querySelector('[px-semantics-identifier="${id}"]');
  return e?.querySelector(":scope > input, :scope > textarea") ?? e;
})()`;

const commands = {
  // Whether the browser UI `locator` names is up: `filechooser:<accept>` (a file input opened with that accept),
  // `download:<name>`, `spy:<call>[:<input type>]` (a spied call, made with user activation where the browser
  // reports it).
  "os-up": async (locator) => {
    const [kind, ...rest] = locator.split(":");
    const want = rest.join(":");
    if (kind === "filechooser") return chooser !== null && (await chooser.element().getAttribute("accept")) === want;
    if (kind === "download") return downloads.includes(want);
    if (kind !== "spy") throw new Error(`os: no ${kind} UI on the web`);
    const [call, type] = rest;
    const calls = await page.evaluate(() => window.__nativeUi?.calls ?? []);
    const made = calls.find((c) => c.kind === call && (type === undefined || c.type === type));
    if (made && made.active === false) throw new Error(`${call} was called without user activation`);
    return made !== undefined;
  },
  // Answers the open browser UI: `accept` (a file chooser gets picked.txt; a share or save goes through) or
  // `dismiss`; any other text is the value a picker's input takes.
  "os-button": async (which) => {
    if (chooser !== null) {
      const fixture = { name: "picked.txt", mimeType: "text/plain", buffer: Buffer.from("picked\n") };
      await chooser.setFiles(which === "dismiss" ? [] : [fixture]);
      chooser = null;
      return;
    }
    const value = which === "dismiss" ? null : which;
    await page.evaluate((value) => window.__nativeUi.settle(value), value);
  },
  launch: async (query = "") => {
    logs.length = 0;
    chooser = null;
    downloads.length = 0;
    // The demo's launch options as the page's query ("?look=neutral&appearance=dark", examples/widgets options.rs).
    const open = page.waitForEvent("console", { predicate: (m) => m.text().includes("window open"), timeout: 30000 });
    // A navigation that throws must not leave the wait to reject unhandled 30 s later and kill the helper.
    open.catch(() => {});
    await page.goto(url + query);
    await open.catch(() => {
      throw new Error(`no "window open": ${logs.slice(-10).join(" | ")}`);
    });
    await page.waitForSelector("px-semantics-placeholder", { state: "attached", timeout: 20000 });
    await page.evaluate(() => document.querySelector("px-semantics-placeholder").click());
    // The first node with an id: the tree is in the DOM; the driver then waits for the node it needs.
    await page.waitForSelector("px-semantics-host [px-semantics-identifier]", { state: "attached", timeout: 20000 });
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
    await drawn();
  },
  tap: async (x, y) => {
    await touch(x, y);
    await drawn();
  },
  // Playwright's Mouse.click with the right button: move, down, the delay, up (server/input.ts).
  "right-click": async (x, y) => {
    await page.mouse.move(x, y);
    await page.mouse.click(x, y, { button: "right", delay: 50 });
    await drawn();
  },
  hold: async (x, y, ms) => {
    if (!hold) throw new Error("widgets-web: no touch hold in Firefox (Playwright's touchscreen only taps)");
    await hold(x, y, ms);
    await drawn();
  },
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
// The checker closed stdin (it is done or gone): leave, and Playwright closes the browser it launched with us.
process.exit(0);
