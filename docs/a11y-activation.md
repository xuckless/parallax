# Accessibility activation and heading levels

Two core rules every platform adapter reads the same way; the rest of core accessibility is in
[a11y-core.md](a11y-core.md).

## Activation's answer (patch 0094)

On Android, the web and the test platform, activation answers with the whole tree, drawn on the spot on the
window's thread ([patch 0094](../patches/0094-a11y-activation-whole-tree.patch)), so a one-shot client
(uiautomator without TalkBack) reads every node; the native views go with it and the grafted trees follow in a task
before the next frame. `DRAWS_ON_ACTIVATION` in `activation.rs` lists those targets: macOS, Windows and iOS ask from
inside their adapter's borrow, which a frame takes again, and Linux from AccessKit's thread, so there, or
mid-update, the root answers and the next frame brings the rest.
A question that arrives while parallax-ios builds its first tree (UIKit re-entering) gets a root-only placeholder
that is not kept, so the outer call still commits the whole tree ([adapter.rs](../crates/ios/src/adapter.rs)).

To let another target draw on activation, check that its adapter's activation path holds no borrow a frame's
`a11y_native_views` or tree update takes again, then add it to `DRAWS_ON_ACTIVATION`. A nested activation while the
answer draws is a bug: a debug assertion in `Window::a11y_tree_now` says so.

## Heading levels (patch 0091)

One level rule: `aria_level(1)` is an h1 (ARIA); AccessKit stores it as 0 ([patch 0091](../patches/0091-a11y-level-from-one.patch)),
and an adapter that speaks a level adds 1 (web `<h1>`, UIA `HeadingLevel`). Android, iOS and AT-SPI have no level
API, only "heading"; each platform's tests pin AccessKit's 0 as the first level.

