# GPU textures

**In short:** draw with wgpu on the GPU device GPUI itself uses, and show the result as a [live image](live-images.md), with
no copy: a game, a chart, a shader. It lies in the page like any element: rounded, clipped, turned, under text and glass.

**Which window shows it:** on macOS, iOS and WebGL2 a frame shows **only in the window its share came from**. Each window
there has a queue (or a context) of its own, and the GPU keeps order within one only. In another window the frame draws
nothing, and the log says so once: make a ring and a picture for each window. On Linux, Android and WebGPU every window
draws with the same device. Windows shares nothing yet: `gpu_share` is `None`.

A device of your own can't do this: its textures are strangers to GPUI's, and only a native view behind a hole would show
them. Here both draw on one device and one queue, so your commands run before the window's that read them.

```rust
// Cargo.toml: parallax = { version = "0.11", features = ["gpu-textures"] }
use parallax::gpu_textures::{GpuRing, gpu_share, wgpu};
use parallax::gpui::{LiveImage, LiveImageTexels, live_image};

let picture = LiveImage::new();                       // in render: live_image(&picture).size_full()
let Some(share) = gpu_share(window) else { return };  // no device now, or never: show something else
let mut ring = GpuRing::new(share.clone(), picture.clone(), LiveImageTexels::Encoded)?;
let pipeline = my_pipeline(share.device(), ring.format());
ring.show([640, 400], |target| [encode(share.device(), &pipeline, target.view)])?;   // for each new frame
let again = window.on_gpu_share_changed(|window, cx| { /* drop ring and pipeline, ask gpu_share again */ });
```

## The maker's rules

- **Who submits when.** `show` submits the commands your closure returns, then hands the frame over. It may run on any
  thread. Work outside `show` (uploads, pipelines) goes to `share.queue()` whenever you like.
- **The textures are the ring's.** It has 3 and writes one again only when no window holds it. If all are in use, `show`
  returns `NoTextureFree` at once: leave the frame out. A picture shown in several windows takes one more for each.
- **The device can go.** After a GPU reset, or on Android with its surface, `gpu_share` is `None` for a while.
  `on_gpu_share_changed` calls when a device appears, goes or is another one: make everything anew from the new share.
- **It is GPUI's device.** Never call `destroy`, `on_uncaptured_error` or `set_device_lost_callback` on it, and never wait
  for the GPU on the window's thread.
- **Colour** is premultiplied by alpha. With `Encoded` write linear light as usual; `takes_linear_light()` is false on
  WebGL2, where the shader encodes sRGB itself. `Linear { peak }` is a half-float target, tone mapped as HDR images are.
- Nothing pauses a maker whose window is hidden: stop your timer.

## What can go wrong for the whole app

- What wgpu refuses inside `show` is `GpuTextureError::Gpu` and leaves GPUI alone. **Outside `show` it counts as GPUI's own
  error**, and after more than ten frames in a row with errors the renderer gives up with a panic.
- **A shader that hangs resets the GPU for the whole window**, not only for your picture. Never run shaders you don't trust.
- **In a browser's WebGPU errors arrive later:** `show` returns `Ok`, the log has the error, and the frame shows what the
  texture held before.

## What it costs

A lit cube of 640 × 400, a new frame every 16.7 ms, on Wayland with an RTX 5060, release build, two runs on a loaded
machine:

| | This | [`parallax-3d`](plugin-3d.md)'s native view |
|---|---|---|
| process CPU a frame | 1.43, 1.16 ms | 2.30, 2.42 ms |
| GPUI's own GPU time a frame | 0.017, 0.017 ms | 0.013, 0.013 ms |
| frames shown in 10 s | 574, 583 | 298, 295 |

The two didn't run at the same rate, so compare the rows with care. `show` was 0.44 and 0.36 ms of the CPU time. GPUI draws
no frame of its own for a new picture. An app that doesn't use this pays one check of an empty field a draw. The size it adds on
Apple: [release-size.md](release-size.md#gpu-textures-on-apple).

## See it

`cargo run -p native-view -- --gpu` ([gpu.rs](../examples/native-view/src/gpu.rs)); `?gpu` on the web, `--ez gpu true` on
Android. Fork patches [0247](../patches/0247-gpu-textures.patch) (core, wgpu) and
[0248](../patches/0248-metal-gpu-textures.patch) (Metal); open ends: [known gaps](known-gaps.md#live-images).

---
*Last updated: 2026-12-26 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
