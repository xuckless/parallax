# Code ported from iced_video_player

[iced_video_player](https://github.com/jazzfool/iced_video_player) is MIT or Apache-2.0; Parallax takes it under
Apache-2.0 (`LICENSE` here). The Linux video inlay takes how it drives GStreamer's `playbin`. Pinned commit:
`a822ce08757c949a5e49298e63c5ad2e16c2bd3c` (2026-12-11). Every file that ports it gets one row with what it left out
(AGENTS.md porting rules 3, 4, 10 and 11).

| iced_video_player path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/video.rs` (`seek`, `set_speed`, `restart_stream`, `set_volume`, the `appsink` pipeline) | `a822ce0` | `plugins/inlay-video/src/linux/engine.rs`, `plugins/inlay/src/linux/gst.rs` | port (gstreamer-rs → its C API, opened at run time) | frame numbers as positions, subtitles as text, thumbnails, the audio/video offset average (the view shows a frame when GStreamer says), polling for frames (callbacks), NV12 to RGB (the compositor or GStreamer converts) |
| `src/video.rs` (`seek`, `set_speed`, `set_volume`, the `playbin` use) | `a822ce0` | `plugins/audio-playback/src/linux.rs` | port (gstreamer-rs → its C API, opened at run time) | all of the video |
