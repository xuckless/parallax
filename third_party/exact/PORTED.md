# Code ported from Expo Exact

Exact ([expo/exact](https://github.com/expo/exact)) is MIT (`LICENSE` here). The inlay engine's Swift runtime takes its
material table. Pinned commit: `dab971559dfb6d46160f9fb068a512146c95b8cc` (`main`, 2026-12-11). Every file that ports it
gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: Exact is pre-1.0 and changes daily; diff each row's source path when a new iOS or macOS ships materials.

| Exact path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `kernel/tables/schema.json` (`materials`), `host/apple/Sources/ExactKit/Backdrop.swift` (`materialEffect`: glass before iOS 26 is ultra-thin) and `Mac/MaterialMac.swift` (before macOS 26, popover) | `dab9715` | `plugins/inlay/apple/Material.swift` | port (JSON → Swift) | the web and Linux columns (blur, saturation, tints), the `~` marks of stand-ins (the stand-in itself is the row), lookup by string with a logged fallback (names are checked by the compiler) |
| `packages/maps/apple/Maps.swift` (`PartedMap`, `move`, `reconcileMarkers`, `configurePin`, `configuration`) | `dab9715` | `plugins/inlay-map/apple/MapView.swift` | port | badge and image markers, `selected`, plain tiles, parts for its test driver, the hatch, accessibility labels. Changed: a camera with a bearing and a pitch instead of a map rectangle; a marker is let go of at once. Added: lines, areas, insets, taps, flights, styles before macOS 13 |
| `packages/camera/apple/Camera.swift` (`PhotoOutput.capture`: the turn and mirroring) | `dab9715` | `plugins/inlay-camera/apple/CameraRig.swift` (`capture`) | port | flash, red eye, sizes, quality, the shutter sound, photos handed over as bytes |
| `packages/payments/apple/PaymentButton.swift` and `Payments.swift` (`show`, `decimal`, `methodJSON`, `entitled`, the delegate) | `dab9715` | `plugins/inlay-pay-button/apple/PayButton.swift` | port | shipping, billing and contact fields, pending items, retries with field errors, its time budget, the W3C request and status words, other networks and capabilities, the hatch. Changed: the sheet is one enum |
| `host/android/canvas/src/main/java/dev/exact/canvas/NativeViewSizing.kt` | `dab9715` | `plugins/inlay/android/kotlin/io/github/xuckless/parallax/inlay/ComposeInlayView.kt`, `Runtime.kt` (`InlayView.requestSize`) | port | Exact's canvas nodes, its preferred-size cache (the engine's, per props and constraint), XML views. Kept: the preferred size at the width the view got, one merged report a frame |
| `host/linux/web/src/api.rs` (the library table and its loader) | `dab9715` | `plugins/inlay/src/linux/library.rs`, `plugins/inlay-web-view/src/linux/api.rs` | port | functions the kinds don't call. Added: a macro, shared with GStreamer; the input method, clipboard and session functions |
| `host/linux/web/src/platform.rs` | `dab9715` | `plugins/inlay-web-view/src/linux/platform.rs` | port | copying damaged parts into Exact's canvas. Added: dmabufs of the compositor's formats, the input method |
| `host/linux/web/src/engine.rs` | `dab9715` | `plugins/inlay-web-view/src/linux/engine.rs` | port | the document and its wrapper frame, the page scheme, the `sandbox` attribute, its test driver. Added: a session that outlives its view, scripts, messages and `evaluate`, external schemes, insets, the clipboard |
| `host/linux/web/src/keys.rs` | `dab9715` | `plugins/inlay-web-view/src/linux/keys.rs` | port | Exact's key names (GPUI's here) |
| `packages/maps/android/Maps.kt` (the key check, the touch claim, the idle listener, markers by id) | `dab9715` | `plugins/inlay-map/android/kotlin/io/github/xuckless/parallax/map/MapViewInlay.kt` | port | badges and image markers, `selected`, parts for its test driver, the hatch |
| `packages/maps/web/index.js` (markers by id, moves told once at rest) | `dab9715` | `plugins/inlay-map/src/web.rs` | port (JavaScript → Rust) | its tile renderer (MapLibre's), badges and image markers, zoom buttons, plain tiles |
| `host/linux/web/src/api.rs` (its `api!` macro) | `dab9715` | `plugins/audio-playback/src/linux.rs` (`system_library!`) | port (copied from `plugins/inlay`) | nothing of the macro |
| `host/linux/web/src/api.rs` (its `api!` macro) | `dab9715` | `plugins/microphone/src/gstreamer.rs` (`system_library!`) | port (copied from `plugins/audio-playback`) | nothing of the macro |
