# Code ported from Microsoft's Media Foundation samples

[microsoft/media-foundation](https://github.com/microsoft/media-foundation) is MIT (`LICENSE` here, shipped as
`LICENSE-MEDIA-FOUNDATION`). One row per file that ports it, with what it left out (AGENTS.md porting rules 3, 4, 10).

Pinned commit: `3939189dd0d02df746f9011d8ec0380ba343083b`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `samples/MediaEngineDCompWin32Sample/src/media/MediaEngineWrapper.cpp`, `src/ui/DirectCompositionLayer.cpp` | `3939189` | `plugins/inlay-video/src/windows/engine.rs`, `windows.rs` (`View::show`) | port (C++ to Rust) | the media extension and source resolver (the engine opens URLs and paths itself), protected content, the window. Changed: a thread with a queue in place of locks, `RunSyncInMTA` and work items; a device manager per player. Added: lost devices, buffered ranges, status events, WARP |
| `samples/MediaEngineDCompWin32Sample/src/media/MediaEngineWrapper.cpp` (engine creation, its events) | `3939189` | `plugins/audio-playback/src/windows.rs` (`Engine`, `Callback`) | port (C++ to Rust) | all of the video, the media extension, the window |
