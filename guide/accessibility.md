# Accessibility

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

GPUI builds an AccessKit tree from every element with an id and a role. Parallax reads it with a screen-reader
adapter on every target.

| Target | Adapter |
|---|---|
| Android | AccessKit's Android adapter, ported (TalkBack, Switch Access) |
| iOS | `accesskit_ios`, ported to objc2 0.6 in `parallax-ios` (VoiceOver) |
| Web | a hidden ARIA DOM over the canvas (`parallax-web`), after Flutter's web semantics |
| macOS, Windows, Linux | AccessKit's adapters |

Widgets set their own roles, states and actions. For your own elements:

```rust
div().id("status").role(Role::Status).aria_live(Live::Polite).aria_label("Saved 3 times").child("Saved 3 times")
```

| Call | Does |
|---|---|
| `.role(Role::…)`, `.aria_label(text)` | name an element |
| `.aria_live(Live::Polite \| Live::Assertive)` | read text that changes in place |
| `window.announce(message, Assertiveness::Polite, cx)` | a one-off message |
| `Widget::accessibility_label(text)` | a widget's name |
| `.focusable().tab_stop(true)` | reachable by keyboard |

Scroll containers with an id and a role report their scroll position and take scroll actions from the reader.
Text size follows the OS text scale on Android, iOS and the web. Native views appear in the tree as a placeholder
node or a grafted tree.

Reference: [core](../docs/a11y-core.md), [Android](../docs/android-a11y.md), [iOS](../docs/ios-a11y.md),
[web](../docs/web-a11y.md), [desktop](../docs/desktop-a11y.md).

Next: [API stability](stability.md). Up: [Platforms](platforms.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
