# Accessibility in core: live regions, scrolling, native views, text fields

Upstream GPUI builds an AccessKit tree from every element with an id and a role
([`window/a11y.rs`](../upstream/gpui-pre/src/window/a11y.rs), its `_accessibility` guide). Patches 0074–0076 and
`parallax-ext`'s [`text_field_a11y`](../crates/ext/src/text_field_a11y.rs) fill four gaps. Platform adapters (Android,
iOS, web, desktop) read the same tree; their docs say how each platform shows it. Activation's answer (patch 0094)
and the heading level rule (patch 0091): [a11y-activation.md](a11y-activation.md). The plan: [ROADMAP.md](../ROADMAP.md) Phase 6.

## Live regions and announcements (patch 0074)

- `.aria_live(Live::Polite | Live::Assertive)` on an element: screen readers read its label or value whenever it
  changes, without moving focus (`aria-live`). Use it for text that stays and changes (a counter, a status line).
- `window.announce(message, Assertiveness::Polite | Assertive, cx)`: a one-off message, ported from Flutter's web
  `AccessibilityAnnouncements` ([announce.rs](../patches/0074-a11y-live-regions.patch)). It shows for 300 ms as a
  live `Label` node under the root, or under the topmost modal node so a screen reader in a dialog still hears it.
  A repeated message alternates a trailing no-break space (VoiceOver skips an unchanged one, flutter#142250): core
  adds it once for every platform. `gpui::LIVE_MESSAGE_DURATION` and `gpui::Assertiveness` are public for hosts that
  write announcements out themselves (the web's DOM).

## Scroll containers (patch 0075)

A scroll container with an id and a role (`div().id(…).role(Role::ScrollView).overflow_y_scroll()`,
`uniform_list(id, …).role(…)`, `list(state, …).id(…).role(…)`) reports `scroll_x/y`, `_min`, `_max` in physical
pixels, and only the scroll actions it can do (Flutter's `_updateSemanticActions`): a container whose content fits
offers none, and only one that scrolls gets `SetScrollOffset` and `clips_children`. GPUI then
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

## Native views (patch 0076)

Each `NativeView`'s element is a placeholder node: id `("native-view", n)` under its parents, its bounds,
`Role::Group` or `view.set_accessibility_role(role)`, `view.set_accessibility_label(label)`, and `Focus`. Two ways
the view's content gets in:

- **Graft:** `view.set_accessibility_tree(Some(tree_update), cx)?` with the view's whole tree (CEF's accessibility
  handler, say); a tree AccessKit could not take (no `tree`, a root, focus or child it lacks) is refused with
  `InvalidGraft`. The placeholder becomes a graft node and the tree goes to the adapter after the window's, whenever
  it changes or its node comes back; `view.on_accessibility_action(|request, window, cx| …)` gets its actions. A
  focused view's graft node is the tree's focus only once the adapter holds its tree (AccessKit's consumer panics
  otherwise): until then the root is, and a focus-only update follows the tree.
- **Platform stitching:** before each tree update the platform window gets
  `PlatformWindow::a11y_native_views(&[NativeViewA11yNode { node_id, view }])`, the placeholders without a graft
  (a grafted one is never passed: its graft is its content); an adapter puts the platform view at `node_id` (Android `addChild`, iOS `accessibilityElements`, web `aria-owns`, macOS and
  Windows: [desktop-a11y-native-views.md](desktop-a11y-native-views.md)).
  `window.a11y_native_view_nodes()` returns the same list.

## Properties, relations, modal (patches 0108–0110)

Setters for ARIA's popup, autocomplete, invalid, required, disabled, busy, modal and hidden states; `aria_controls`
(by `accessibility_id`) and `aria_active_descendant_for(&FocusHandle)` (a relation on the focused node, resolved at
the frame's end, so a deferred popup's option counts; two claims in one frame log a warning and the last drawn wins);
the topmost modal node hides what is painted under it on every adapter. Which widget sets what, and what each platform shows: [widgets-a11y-props.md](widgets-a11y-props.md).

## Text fields (`parallax-ext`)

`div().id(…).track_focus(…).aria_label(…).text_field_a11y(self, Lines::Single, Editing::Editable, window, cx)` in the render of a view
that implements `EntityInputHandler` makes it a `TextInput` (`MultilineTextInput`, or `PasswordInput` when
`TextInputConfiguration::secure`) with its value, a `TextRun` per line and the selection. `SetValue`,
`ReplaceSelectedText` and `SetTextSelection` go through the input handler. A password reads as one U+2022 per
character, always: GPUI masks every tree before it leaves, the window's at the frame's end and each grafted tree when
it is set ([patch 0081](../patches/0081-a11y-password-mask.patch)). `Editing::ReadOnly` marks the node `read_only` and
offers only `SetTextSelection`; `Editing::Disabled` marks it `disabled` with no editing action. parallax-widgets'
[text field](widgets-text-field.md) uses it.

## Tests

Host tests drive a test window through 0073's test screen reader (`cx.simulate_a11y_activation()`,
`simulate_a11y_action`, `a11y_tree_updates()`): `announce::tests`, `scroll::tests`, `set_value::tests`, `native_view::a11y::tests`
(which play the updates through `accesskit_consumer`, as every adapter does), `form_tests`, `relations::tests`, `modal::tests` run with [patch-test.sh](patch-tests.md); `text_field_a11y::tests` with `cargo test -p parallax-ext`.
`Window::debug_a11y_tree_json` shows `live`, `modal`, the scroll keys and `tree_id`.
