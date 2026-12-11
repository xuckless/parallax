# Code ported from OKLab

Björn Ottosson's OKLab reference code ([A perceptual color space for image processing](https://bottosson.github.io/posts/oklab/),
2020) is public domain, or MIT where that can't apply (see `LICENSE` here). Every file that ports it gets one row,
with what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned: the post as published
in 2020 (no repository commit; its matrices have not changed since). If the post's constants change, port them.

| Source | Version | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| post, "Converting from linear sRGB to Oklab" (`linear_srgb_to_oklab`, `oklab_to_linear_srgb`) | 2020 | `crates/motion/src/motion/components.rs` (`Oklab`, its `From` impls) | port (maths) | the `struct Lab` / `struct RGB` types (GPUI's `Rgba` instead). Added: the sRGB transfer function (GPUI colours are sRGB-encoded), premultiplied alpha, clamping out-of-gamut results to sRGB |
