# Accessibility in core: live regions, scrolling, native views, text fields

Upstream GPUI builds an AccessKit tree from every element with an id and a role
([`window/a11y.rs`](../upstream/gpui-pre/src/window/a11y.rs), its `_accessibility` guide). Patches 0074–0076 and
`parallax-ext`'s [`text_field_a11y`](../crates/ext/src/text_field_a11y.rs) fill four gaps. Platform adapters (Android,
iOS, web, desktop) read the same tree; their docs say how each platform shows it. The plan is in
[ROADMAP.md](../ROADMAP.md) Phase 6.

## Live regions and announcements (patch 0074)

- `.aria_live(Live::Polite | Live::Assertive)` on an element: screen readers read its label or value whenever it
  changes, without moving focus (`aria-live`). Use it for text that stays and changes (a counter, a status line).
- `window.announce(message, Assertiveness::Polite | Assertive, cx)`: a one-off message, ported from Flutter's web
  `AccessibilityAnnouncements` ([announce.rs](../patches/0074-a11y-live-regions.patch)). It shows for 300 ms as a
  live `Label` node under the root, or under the topmost modal node so a screen reader in a dialog still hears it.
  A repeated message alternates a trailing no-break space (VoiceOver skips an unchanged one, flutter#142250).

## Scroll containers (patch 0075)

A scroll container with an id and a role (`div().id(…).role(Role::ScrollView).overflow_y_scroll()`,
`uniform_list(id, …).role(…)`, `list(state, …).id(…).role(…)`) reports `scroll_x/y`, `_min`, `_max` in physical
pixels, `clips_children`, and only the scroll actions it can do (Flutter's `_updateSemanticActions`). GPUI then
handles, unless the app's own `on_a11y_action` takes them:

| Action | Moves |
|---|---|
| `ScrollUp` / `Down` / `Left` / `Right` | 0.8 of the viewport (Flutter's `scrollFactor`); `ScrollUnit::Item`: one line |
| `SetScrollOffset` | to the point given (physical pixels), clamped |
| `ScrollIntoView` (on any node) | every container around it, innermost first: no move if shown, else the nearer edge (Flutter's `showInViewport`); a `ScrollHint` aligns that edge |

Node bounds, and the `Click` fallback that clicks a node's centre, already follow scrolling; tests pin both. Virtual
lists put only the rows they show in the tree, and AccessKit 0.24 has no child count, so rows carry
`aria_position_in_set` / `aria_size_of_set`; `ScrollIntoView` reaches only rows in the tree.

## SetValue on a stepper

Orca (AT-SPI's Value) and Narrator (UIA's RangeValue) change a range only with `SetValue`. When no listener takes a
node's numeric `SetValue`, GPUI sends it one `Increment` (a value above the current one) or `Decrement` (below), as
Flutter's web engine does for its `<input type="range">` ([patch 0092](../patches/0092-a11y-set-value-steps.patch),
`window/a11y/set_value.rs`). A widget that registers `SetValue` itself gets it unchanged.

## Activation and heading levels

- Activation answers with the whole tree, drawn on the spot on the window's thread
  ([patch 0094](../patches/0094-a11y-activation-whole-tree.patch)), so a one-shot client (uiautomator without
  TalkBack) reads every node. Off that thread (Linux's AccessKit thread) or mid-update the root answers, the next frame the rest.
  A question that arrives while that frame draws (UIKit re-entering parallax-ios) gets a root-only placeholder that
  is not kept, so the drawing call still commits the whole tree ([adapter.rs](../crates/ios/src/adapter.rs)).
- One level rule: `aria_level(1)` is an h1 (ARIA); AccessKit stores it as 0 ([patch 0091](../patches/0091-a11y-level-from-one.patch)),
  and an adapter that speaks a level adds 1 (web `<h1>`, UIA `HeadingLevel`). Android, iOS and AT-SPI have no level
  API, only "heading"; each platform's tests pin AccessKit's 0 as the first level.

## Native views (patch 0076)

Each `NativeView`'s element is a placeholder node: id `("native-view", n)` under its parents, its bounds,
`Role::Group` or `view.set_accessibility_role(role)`, `view.set_accessibility_label(label)`, and `Focus`. Two ways
the view's content gets in:

- **Graft:** `view.set_accessibility_tree(Some(tree_update), cx)` with the view's whole tree (CEF's accessibility
  handler, say). The placeholder becomes a graft node and the tree goes to the adapter after the window's, whenever
  it changes or its node comes back; `view.on_accessibility_action(|request, window, cx| …)` gets its actions.
- **Platform stitching:** before each tree update the platform window gets
  `PlatformWindow::a11y_native_views(&[NativeViewA11yNode { node_id, view, tree_id }])`; an adapter puts the
  platform view at `node_id` (Android `addChild`, iOS `accessibilityElements`, web `aria-owns`, macOS and
  Windows: [desktop-a11y-native-views.md](desktop-a11y-native-views.md)).
  `window.a11y_native_view_nodes()` returns the same list.

## Text fields (`parallax-ext`)

`div().id(…).track_focus(…).aria_label(…).text_field_a11y(self, Lines::Single, window, cx)` in the render of a view
that implements `EntityInputHandler` makes it a `TextInput` (`MultilineTextInput`, or `PasswordInput` when
`TextInputConfiguration::secure`) with its value, a `TextRun` per line and the selection. `SetValue`,
`ReplaceSelectedText` and `SetTextSelection` go through the input handler. A password reads as one U+2022 per
character: GPUI's tree builder masks it ([patch 0081](../patches/0081-a11y-password-mask.patch)). hello's text fields
use it.

## Tests

Host tests drive a test window through 0073's test screen reader (`cx.simulate_a11y_activation()`,
`simulate_a11y_action`, `a11y_tree_updates()`): `announce::tests`, `scroll::tests`, `set_value::tests`, `native_view::a11y::tests`
run with [patch-test.sh](patch-tests.md); `text_field_a11y::tests` with `cargo test -p parallax-ext`.
`Window::debug_a11y_tree_json` shows `live`, `modal`, the scroll keys and `tree_id`.
