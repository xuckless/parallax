// The Chrome DevTools Protocol client shared by cdp-touch.mjs, web-checks.mjs, web-a11y-checks.mjs and
// web-back-check.mjs: attaches to a page of a Chromium started with --remote-debugging-port=<port>, over Node 22's
// built-in WebSocket, no deps.
// connect(port, onConsole, targetId) resolves to { page, send, close, evaluate, tap }: `page` is the DevTools target
// (the one with `targetId`, else the first page; its `id` activates the tab), `send(method, params)` resolves to the
// command's result or rejects with its error, `evaluate(expression)` to the expression's value (promises awaited),
// `tap(x, y)` presses and releases the left mouse button there (CSS pixels). `onConsole`, if given, gets each console
// line the page logs (after the caller sends Runtime.enable) as its arguments joined by spaces, and each message
// the browser logs about the page (after Log.enable: "Too many active WebGL contexts", …) as its text.
// sleep(ms) waits; until(what, test, ms) polls `test` every 100 ms until it resolves truthy, a throw counting as not
// yet (the page may be navigating), and rejects with "timed out waiting for <what>" after `ms`.
// RAF_COUNTER is a page script (for Page.addScriptToEvaluateOnNewDocument) counting the page's requestAnimationFrame
// callbacks: `window.rafCount.ran()` reads the count, `window.rafCount.reset()` zeroes it.
export const RAF_COUNTER = `(() => {
  let ran = 0;
  const request = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) => request((time) => { ran += 1; callback(time); });
  window.rafCount = { ran: () => ran, reset: () => { ran = 0; } };
})();`;
export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export const until = async (what, test, ms = 30000) => {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) {
    if (await test().catch(() => false)) return;
  }
  throw new Error(`timed out waiting for ${what}`);
};

export const connect = async (port, onConsole = () => {}, targetId = undefined) => {
  const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const page = targets.find((target) => target.type === "page" && (targetId ?? target.id) === target.id);
  if (!page) throw new Error("cdp: no page in the browser");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
  let nextId = 0;
  const pending = new Map();
  socket.onmessage = (message) => {
    const reply = JSON.parse(message.data);
    if (reply.method === "Runtime.consoleAPICalled") onConsole(reply.params.args.map((a) => a.value ?? "").join(" "));
    if (reply.method === "Log.entryAdded") onConsole(reply.params.entry.text);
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
  const evaluate = async (expression) =>
    (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result.value;
  const tap = async (x, y) => {
    for (const type of ["mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
    }
  };
  return { page, send, close: () => socket.close(), evaluate, tap };
};
