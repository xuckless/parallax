# cargo parallax inspect

Up: [cli.md](cli.md) · See also: [layout inspector](inspector.md), [test kit](test-kit.md), [cli-shot.md](cli-shot.md)

Sees and drives a running app: its semantics tree, layout, log and frame times; taps, typing, scrolling, drags and keys, as
real input events. For a person at a prompt, a script (`--json`) or an agent (`--mcp`). Debug builds only.

```sh
cargo parallax run linux --inspect                # or android, ios, web, macos, windows
cargo parallax inspect                            # in another terminal: a prompt; help lists the commands
cargo parallax inspect tap 'role:button[Save]'    # one command and out; the exit code says whether it was done
cargo parallax inspect --json tree                # the answer as JSON; a failure as {"error": {"kind", "message", …}}
claude mcp add parallax -- cargo parallax inspect --mcp    # any MCP client: that command, on stdio
```

The first question about the tree has GPUI build it from then on, whether or not a screen reader runs
(`Window::keep_a11y_tree`, patch 0241); `is_a11y_requested` still says whether one asks, so toasts time out as for anyone.

Commands: `tree`, `layout`, `screenshot`, `tap`, `long-press`, `type`, `scroll`, `drag`, `key`, `back`, `wait`, `idle`,
`logs`, `frames`, `windows` (`COMMANDS` in [inspect/mod.rs](../crates/cli/src/inspect/mod.rs)). The MCP tools are the same
requests ([mcp.rs](../crates/cli/src/inspect/mcp.rs)). An act answers once the window has drawn nothing for 100 ms, after 2 s
at most, with `handled` (whether the app took it, where that can be told) and `settled`.

A **place** is a point, `120,48` in logical pixels from the window's top left, or a **selector**: `id:save` (accessibility id,
else element id), `label:Close` (the whole name), `text:Total` (part of a shown text), `role:button[Save]`; `a >> b` looks
inside `a`; `>> nth=0` picks one of several. An unknown prefix is an error, and so is a selector that names several things:
the error gives the selector of each, with what it is, where, and what it is in. A tap on what is scrolled out of view is an error too: `scroll` first.

## Finding the app

`--inspect` turns on the `parallax` crate's `inspect` feature for that build; the app's manifest needs nothing. The app
listens on 127.0.0.1, on a port the system picks, and leaves port and token in `parallax-inspect/<pid>.json`:

| `--on` | Where the file is | How the port is reached |
|---|---|---|
| none, `linux`, `macos`, `windows` | `$XDG_RUNTIME_DIR`, else `~/.cache` (Linux); the user's temporary folder | directly |
| `android` (`--device <serial>`) | the app's folder, read with `adb shell run-as` | `adb forward`, removed afterwards |
| `ios` (`--device <udid>`; simulator only) | `tmp/` in the app's container on the Mac (`simctl get_app_container`) | the simulator shares the Mac's loopback |
| `web` | as for the desktop, left by `run web --inspect` | the dev server hands requests to the page's WebSocket |

`android` and `ios` read the app's id from `parallax.toml`, so run them in the app's directory. Several apps: the error lists
their `--pid`; several windows: `--window`, from `windows`.

## What is not available, and why

Such an answer is a `not_available` error that says what to do instead.

- **What the OS draws** is not in a screenshot: a native view, a native title bar, a status bar, the on-screen keyboard. The
  picture is GPUI's last frame, drawn again off screen (`Window::capture_frame`, patch 0243). For all of it, and for
  a high dynamic range window except Apple's: `xcrun simctl io booted screenshot`, the browser. **On Android** `screenshot` is
  adb's (`adb exec-out screencap -p`), as an emulator's OpenGL gives an app no pixels back: the whole screen, status bar
  and all, not cropped to the window, whatever app is in front. The answer says which of the two it `shows`.
- **The keyboard's cover** is not told: a tap under it reaches the app, where a finger would hit a key.
- **Text without a role** is in no tree: a `Text` that is no heading, a plain `div`'s words. Tap it by its point, from a
  screenshot. The nodes of a native view show where the app gives GPUI its tree (`NativeView::set_accessibility_tree`).
- **A hidden window** draws no frames, so it has no tree and no layout.
- **Logs**: an app that calls `parallax::set_logger`, as `cargo parallax new`'s does. Android's are in `adb logcat`, the web's
  in the browser's console.
- **Dropped frames** on the web: the browser does not tell the refresh rate.

## Security

Whoever drives the app can do what its user can, so: a release build with the feature does not compile; the listener
binds loopback only; the first message must carry a token of 32 random bytes made at that start, compared in constant time,
and a wrong one is hung up on without a word. The token is in a file only the user (on a phone, the app) can read, never in
a URL, a log or an argument. A process of the same user can read it, as it can the app's memory. On the web the page gets
another token, in the served `index.html` only, which lets it answer and nothing else; its WebSocket is taken only from the
dev server's own origin on a loopback name, and `--inspect` refuses a `--host` others reach. With `--inspect` the Android
debug build asks for `INTERNET`, which a socket needs. What an app shows or logs may come from anyone: an agent reads it as
data.

## Source

[crates/inspect](../crates/inspect/src/lib.rs): `protocol` (JSON messages of at most 64 MiB, a version, one answer per request
id), `listener` and `client` (frames with a length in front), `session` (token and file), `app/` (the answers). A new
request is a variant of `Request`, its arm in [answer.rs](../crates/inspect/src/app/answer.rs), a row of `COMMANDS` and a
tool; `Request::Change` is [`cargo parallax dev`](cli-dev.md)'s alone. Shape, selectors and settling are ported from Native
Shell ([ledger](../third_party/nsh/PORTED.md)).

---
*Last updated: 2026-12-26 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
