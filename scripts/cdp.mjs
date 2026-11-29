// The Chrome DevTools Protocol client shared by cdp-touch.mjs, web-checks.mjs and web-a11y-checks.mjs: attaches to the
// first page of a Chromium started with --remote-debugging-port=<port>, over Node 22's built-in WebSocket, no deps.
// connect(port, onConsole) resolves to { page, send, close }: `page` is the DevTools target (its `id` activates the
// tab), `send(method, params)` resolves to the command's result or rejects with its error, and `onConsole`, if given,
// gets each console line the page logs (after the caller sends Runtime.enable) as its arguments joined by spaces.
export const connect = async (port, onConsole = () => {}) => {
  const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const page = targets.find((target) => target.type === "page");
  if (!page) throw new Error("cdp: no page in the browser");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
  let nextId = 0;
  const pending = new Map();
  socket.onmessage = (message) => {
    const reply = JSON.parse(message.data);
    if (reply.method === "Runtime.consoleAPICalled") onConsole(reply.params.args.map((a) => a.value ?? "").join(" "));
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
  return { page, send, close: () => socket.close() };
};
