# Code ported from Microsoft's Windows classic samples

[microsoft/Windows-classic-samples](https://github.com/microsoft/Windows-classic-samples) is MIT (`LICENSE` here, shipped
as `LICENSE-WINDOWS-SAMPLES`). One row per file that ports it, with what it left out (AGENTS.md porting rules 3, 4, 10).

Pinned commit: `434f6002bdf9cf9829406c3ff2b33387982d6168`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `Samples/Win7Samples/multimedia/mediafoundation/MFCaptureD3D/`: `preview.cpp`, `device.cpp` (`GetDefaultStride`), `BufferLock.h` | `434f600` | `plugins/inlay-camera/src/windows/capture.rs` | port (C++ to Rust) | the Direct3D 9 device, the pixel converters (Media Foundation's own video processor converts), `CheckDeviceLost` (a lost camera ends the stream), the dialog. Changed: a thread that waits for each sample in place of the callback and its lock. Added: which side a camera is on, the choice of its picture size |
