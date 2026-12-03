# Code ported from scikit-image

scikit-image ([scikit-image/scikit-image](https://github.com/scikit-image/scikit-image)) is BSD-3-Clause (`LICENSE`
here); crates/shot-diff ships it as `LICENSE-SCIKIT-IMAGE`. Copyright 2009-2022 the scikit-image team. Pinned tag:
`v0.26.0` (`ee0a7a3ebd9ac8c2602f40e55bc015a3c8a81ae8`). Every file that ports it gets one row, with what it left out
(AGENTS.md porting rules 3, 4, 10 and 11). Nothing here ships in a published crate (shot-diff is dev-only).

Sync rule: when scikit-image tags a release, diff each row's source between the pinned tag and the new one and port
the fixes; the rows' expected values are what that release computes (recompute them with it).

| scikit-image path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/skimage/color/delta_e.py` (`deltaE_ciede2000`), `src/skimage/color/colorconv.py` (`rgb2xyz`, `xyz2lab`, `_cart2polar_2pi`, `xyz_from_rgb`, the D65 2° white) | `ee0a7a3` | `crates/shot-diff/src/ciede2000.rs` | port (Python → Rust, per pixel) | the array plumbing (`channel_axis`, dtype promotion), `kL`/`kC`/`kH` other than 1, the other illuminants and observers |
| `src/skimage/metrics/_structural_similarity.py` (`structural_similarity`), `src/skimage/color/colorconv.py` (`rgb2gray`) | `ee0a7a3` | `crates/shot-diff/src/ssim.rs` | port (Python → Rust) | Gaussian weights, the gradient, the full SSIM image, window sizes other than 7, channel loops; `uniform_filter` replaced by summed-area tables over the windows wholly inside the image (the same mean, as skimage crops the window radius). Added: an ignore mask |
| `tests/skimage/color/ciede2000_test_data.txt` (Sharma, Wu and Dalal's 34 pairs) and values skimage 0.26.0 computes (`rgb2lab`, SSIM and mean ΔE00 of test patterns) | `ee0a7a3` | `crates/shot-diff/tests/rows.rs` | oracle (test rows) | the intermediate columns of the pairs (a′, C′, h′, …) |
