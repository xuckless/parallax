# parallax-ios

VoiceOver for GPUI on iOS, part of [Parallax](https://github.com/xuckless/parallax), built on GPUI
(`parallax-gpui`: `zed-industries/gpui` plus Parallax patches). It is AccessKit's iOS adapter (`accesskit_ios`) moved
to objc2 0.6, the objc2 `gpui_ios` uses, on the AccessKit 0.25 line upstream GPUI pins (`accesskit_ios` 0.3.0), with
the iOS fixes from AccessKit's `main` ported in. It turns an AccessKit `TreeUpdate` into UIKit accessibility elements on a `UIView` and
VoiceOver's actions back into AccessKit `ActionRequest`s. It is `gpui_ios`'s accessibility host (`host_factory`),
which `parallax-platform` installs, and adds Flutter's iOS text field semantics, native views at their tree position
and show-on-screen.

Off iOS the crate is empty, so apps build for every target. Pre-alpha, verified on the iOS simulator. How it works:
[docs/ios-a11y.md](https://github.com/xuckless/parallax/blob/main/docs/ios-a11y.md).

Copyright 2026 Syed Ali (xuckless). Licensed `Apache-2.0 AND (MIT OR Apache-2.0) AND BSD-3-Clause`: code ported from
AccessKit (MIT OR Apache-2.0, `LICENSE-ACCESSKIT-MIT`, `LICENSE`), which derives parts from Flutter's engine under the
Chromium BSD licence (`LICENSE-CHROMIUM`), and from Flutter's iOS engine (BSD 3-Clause, `LICENSE-FLUTTER`). See
[PORTED.md](https://github.com/xuckless/parallax/blob/main/third_party/accesskit/PORTED.md) and `NOTICE`.
