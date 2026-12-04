# Code ported from wgpu

wgpu ([gfx-rs/wgpu](https://github.com/gfx-rs/wgpu)) is `MIT OR Apache-2.0` (see `LICENSE-APACHE` and `LICENSE-MIT`
here, wgpu-hal's licence files). Parallax uses it under Apache-2.0, the fork crates' own licence, so their licence
expression is unchanged; the credit is in `NOTICE`. Every file that ports wgpu code gets one row (AGENTS.md porting
rules 3, 4 and 10 apply as for Flutter). Pinned: wgpu-hal `30.0.2` from crates.io, the wgpu version the fork's
`gpui_wgpu` builds on.

Sync rule: when the fork moves to a new wgpu, diff the source paths below between the two versions and port the fixes.

| wgpu path | Version | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `wgpu-hal/src/auxil/dxgi/hdr.rs` | wgpu-hal `30.0.2` | `patches/0161-hdr-wgpu-d3d11.patch` (`gpui-pre-windows/src/directx_renderer/hdr_display.rs`) | port | `classify_gamut` and the chromaticity, gamut, `bits_per_color`, min and full-frame nits of `display_hdr_info_from_desc1` (Parallax reads only HDR on/off, peak nits and SDR white, into `hdr_plan::DisplayLevels`); `DxgiHdrSource`'s cached factory and its `Mutex` (the renderer's factory is used while `IsCurrent`, a fresh one otherwise). Kept as is: the adapter and output walk, `sdr_white_nits_for_monitor` |
