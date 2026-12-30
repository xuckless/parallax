# Pen input

Up: [docs index](README.md) · See also: [pointer source](pointer-source.md), [touch time stamps](touch-time-stamps.md), [gesture recognizers](gesture-recognizers.md)

A stylus is a [`TouchEvent`](../patches/0260-pen-input.patch) with `device: PointerDevice::Pen`, so taps click and drags
scroll as a finger's do. An element that draws takes it raw with `on_touch` ([core patches](core-patches.md#0004-touch-opt-out))
and reads:

| Field | Meaning |
|---|---|
| `force` | pressure, 0 to 1 |
| `altitude` | radians up from the surface: π/2 upright, 0 flat |
| `azimuth` | radians from +x clockwise (+y down), `0..2π`: where the pen's far end leans |
| `twist` | radians clockwise about the pen's axis, `0..2π` |

The angles are the web's `PointerEvent` and Apple's; each is `None` for a finger and where the platform does not say.
Every sample the system takes between frames is its own event ([every sample](touch-time-stamps.md#every-sample)).

## Hover

A pen near the surface sends `PenHoverEvent`: `Started`, `Moved`, then `Ended` when it leaves range or touches down.
It carries `position`, the angles and `height` (0 at the surface to 1 as far as it is sensed). Listen with
`window.on_mouse_event(|event: &PenHoverEvent, phase, window, cx| …)`. It presses nothing; where a pen's hover already
moved the mouse (Windows, the web), it still does.

## Platforms

| | Angles from | Hover | `height` |
|---|---|---|---|
| iPad | `UITouch.altitudeAngle`, `azimuthAngleInView:`, `rollAngle` (17.5) | `UIHoverGestureRecognizer`; a Pencil is one with a `zOffset` (16.1), its angles from 16.4 | yes |
| Android | `AXIS_TILT`, `AXIS_ORIENTATION`; no twist | hover moves and exit ([pointer.rs](../crates/android/src/pointer.rs)) | `AXIS_DISTANCE` over its range |
| Windows | `POINTER_PEN_INFO` tilt and rotation, by `pen_angles_from_tilt` (W3C) | `WM_POINTER` without contact, `WM_POINTERLEAVE` | no |
| Web | `altitudeAngle`, `azimuthAngle` (else from `tiltX`, `tiltY`), `twist` | a pen `pointermove` with no contact | no |

On the web a pen's tip and eraser are touches; its barrel button, pressed as the pen hovers, stays a right mouse button.
Checked with simulated pens only: Chromium (tilt, twist, pressure, hover, tap, scroll) and the Android emulator (pressure, tap,
scroll). iPad and Windows are compiled, not tried; no real pen has been.

No platform tells an app the eraser from the tip. Desktop Linux and macOS tablets are not read ([known gaps](known-gaps.md)).

---
*Last updated: 2026-12-27 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
