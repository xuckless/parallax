# Known gaps: Windows

Up: [known-gaps.md](known-gaps.md)

From the first pass by hand, in a Windows 11 VM without a GPU (2026-12-16). Fix one, then delete its line.

## Not checked

- Real hardware: the VM draws with WARP (Direct3D in software), so speed and frame pacing are unmeasured, and so are
  vendor drivers. A D3D12 texture shared into D3D11 opens there; pixels through it are not yet tried.
- A finger on an app's own `window_control_area(Drag)` did not move the window when last tried in the VM (2026-12-30, before the
  sync to GPUI 8033604); a [`WindowDragArea`](widgets-scaffold-chrome.md#moving-the-window-by-your-own-area) did. Not tried again since.
- Direct3D 11's live images (patch 0216) ran under Wine only.
- Windows Hello, the media overlay with a real player, and a Microsoft Store submission (needs Partner Center).
- A touchscreen: touch was injected (`InjectTouchInput`).

## Open

- ZoomView's zoomed picture spills about 4 px past its frame at the top and left.
  Seen on Windows; other targets unchecked.
- With Windows' three- and four-finger gestures off, injected two-finger pinches go unrecognised (taps work).
- An MSIX installs only signed, and needs `[windows] publisher` in parallax.toml.

---
*Last updated: 2026-12-30 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
