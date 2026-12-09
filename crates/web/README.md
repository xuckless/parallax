# parallax-web

The gaps on top of upstream `gpui_web`. Today: the semantics DOM, a hidden ARIA tree over GPUI's canvas built from
GPUI's AccessKit tree, so screen readers (VoiceOver, NVDA, JAWS, TalkBack, Orca) read and drive a GPUI app in the
browser. Ported from Flutter's web engine (`lib/web_ui/lib/src/engine/semantics/`). Part of
[Parallax](https://github.com/xuckless/parallax), built on GPUI (`parallax-gpui`: `zed-industries/gpui` plus Parallax
patches).

`parallax::run` installs it on the web. It turns on when a screen reader activates its "Enable accessibility"
placeholder, as Flutter web does; `parallax::web::set_semantics_mode(cx, SemanticsMode::On)` forces it on (or `Off`).

How it works: [docs/web-a11y.md](https://github.com/xuckless/parallax/blob/main/docs/web-a11y.md).
Copyright 2026 Syed Ali (xuckless). Licensed Apache-2.0 AND BSD-3-Clause: the semantics tree ports code from Flutter
(Copyright 2014 The Flutter Authors, LICENSE-FLUTTER).
