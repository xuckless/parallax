# Loadable: what an app loads, and the widget that shows it

Up: [widgets.md](widgets.md) · See also: [feedback widgets](widgets-feedback.md), [motion](motion.md), [languages](i18n.md)

[`loadable.rs`](../crates/widgets/src/loadable.rs): a value that takes time, may fail, and loads again.

```rust
// Once, kept in your view. It loads at once.
let feed = cx.new(|cx| Loader::new(|cx| cx.background_spawn(fetch_feed()), cx));

// Where it shows: a spinner, a message with "Try again", or your content.
LoadableView::new("feed", &self.feed, |posts, _window, _cx| PostList::new(posts))
    .error_message(|error| error.in_plain_words())
    .size_full()                                        // for a list that scrolls; without it, it hugs the content

self.feed.update(cx, |feed, cx| feed.reload(cx));       // pull to refresh
self.feed.update(cx, |feed, cx| feed.set(posts, cx));   // show a change ahead of the server's answer
```

## The states

`Loadable<T, E>` is `Waiting`, `Failed(E)` or `Ready(T)`. `Loader::state` answers it, and a view that reads the loader
draws again when it changes.

| From | `reload` or `load_with` | The load gives a value | The load fails | `set(value)` |
|---|---|---|---|---|
| `Waiting` | `Waiting` | `Ready`, the new value | `Failed` | `Ready` |
| `Ready` | `Ready`, the old value | `Ready`, the new value | `Failed`; `value()` still has the old one | `Ready` |
| `Failed` | `Ready` with the value from before, else `Waiting` | – | – | `Ready` |

- `is_loading()` tells whether a load runs: with `Ready`, that is a refresh, which the app may show as it likes.
- **Only the latest load counts.** A new one drops the task before it, and so does dropping the loader; that ends what the
  task awaited, a background task or a timer included.
- `set` leaves a running load alone: its answer replaces the value.
- `load_with` loads something else from now on (another search), and keeps the old value until it is there.
- The load's future runs on GPUI's foreground executor. Work for the processor goes to `cx.background_spawn`.

## The widget

| | |
|---|---|
| `.waiting(..)` | in place of the spinner: [skeletons](widgets-feedback.md) in the content's shape |
| `.error_message(..)` | the failure in the person's words; else "Couldn't load", in the app's language |
| `.part(LoadablePart::…)` | `Waiting`, `Failed`, `Message`, `Retry`; for a whole app `theme.styles.loadable` |
| `.motion(..)` | `LoadableMotion { show, hide }`: `theme.motion.open` and `close` |

One state fades into the next while the height goes from the one's to the other's; it can turn round midway. A view given a
height (`.h`, `.size_full`, `.flex_1`) keeps it. Content that grows by itself is followed at once.

Screen readers: a group, busy while a load runs; the failure is an alert announced politely, with the button after it;
what fades out is hidden from them. The content's closure gets the window and the app to read. What must change them goes
into a view or component it returns.

To see it: `cargo run -p widgets -- --page loadable` ([examples-widgets.md](examples-widgets.md)). The loading rules follow
Native Shell's `Resource` ([ledger](../third_party/nsh/PORTED.md)), the three states Flutter's `AsyncSnapshot`
([ledger](../third_party/flutter/PORTED.md)).

---
*Last updated: 2026-12-26 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
