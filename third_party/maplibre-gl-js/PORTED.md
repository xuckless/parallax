# Code ported from MapLibre GL JS

[maplibre/maplibre-gl-js](https://github.com/maplibre/maplibre-gl-js) is BSD-3-Clause (`LICENSE` here, shipped as
`LICENSE-MAPLIBRE-GL-JS`). One row per file that ports it, with what it left out (AGENTS.md porting rules 3, 4, 10).

Pinned commit: `7f8c5489e12a60171e63d2b6e505aec03a39c355`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `src/ui/handler/`: `scroll_zoom.ts` (the rates and the curve), `keyboard.ts` (the keys and their steps), `click_zoom.ts` | `7f8c548` | `plugins/inlay-map/src/hand.rs` | port (TypeScript to Rust) | telling a wheel from a touchpad by its numbers (GPUI knows), smoothing a wheel's steps over frames, zoom snapping, cooperative gestures |
| `src/ui/handler/mouse.ts` (degrees a px) | `7f8c548` | `plugins/inlay-map/src/map.rs` | port (TypeScript to Rust) | turning about the map's centre near it (`minPixelCenterThreshold`) |
