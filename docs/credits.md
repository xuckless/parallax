# Credits

Parallax ports proven code instead of reinventing it ("port before write", [AGENTS.md](../AGENTS.md)). Every
ported file carries a header naming its source and commit; every port has a row in a ledger; every licence is in
[NOTICE](../NOTICE). This page is the map.

## GPUI (Zed Industries), the base

Parallax is built on [GPUI](https://github.com/zed-industries/gpui) (Apache-2.0), taken from the official
zed-industries/gpui repository at a pinned commit ([upstream.md](upstream.md)) and shipped with Parallax's patches as the `parallax-gpui*`
crates ([gpui-fork-crates.md](gpui-fork-crates.md)). Not affiliated with or endorsed by Zed Industries.

## Ported code

| Source (licence) | What Parallax took | Ledger |
|---|---|---|
| [Flutter](https://github.com/flutter/flutter) (BSD-3-Clause), the second source of truth | The Android embedding's touch, keyboard, text input, autofill and clipboard (Java, near-verbatim); velocity trackers, scroll simulations and physics, gesture constants, scale (pinch) recognizer, overscroll; the per-platform behaviour table; animation curves and tweens; haptics; iOS keyboard keys and inset; web text input and lifecycle mapping; the browser's history; go_router's rules; saved state; text selection; touch time stamps; `flutter_tools`' iOS, macOS, web and Android app templates and build logic for `cargo parallax`; test cases as the spec for all of it | [third_party/flutter/PORTED.md](../third_party/flutter/PORTED.md), how: [flutter.md](flutter.md) |
| [Flutter's website](https://github.com/flutter/website) (code samples, BSD-3-Clause) | The Android release-signing sample (`signingConfigs`, `keytool -genkey`) | [third_party/flutter-website/PORTED.md](../third_party/flutter-website/PORTED.md) |
| The owner's glass shader (private) @ 8bba8d9 (the owner's own code, contributed under Apache-2.0) | Backdrop material parameter rows and the house glass finish (patch 0150); the glass shader and blur pyramid on wgpu (patch 0151), Metal (patch 0152) and Direct3D 11 (patch 0153); the finish, light and union of liquid glass (patches 0290 to 0293) and the ink on stained glass (`parallax-widgets`) | [third_party/owner-glass/PORTED.md](../third_party/owner-glass/PORTED.md), how: [material.md](material.md), [material-metal.md](material-metal.md), [material-directx.md](material-directx.md) |
| [Liquid Glass UI](https://github.com/bilalgursen/liquid-glass) @ 64e8148 and [GPUI-Glass](https://github.com/unzoid/GPUI-Glass) @ d061267 (MIT) | Liquid glass: its edge, its busy state and its springs (patches 0290 to 0293, `parallax-widgets`) | [third_party/liquid-glass-ui/PORTED.md](../third_party/liquid-glass-ui/PORTED.md), how: [liquid-glass.md](liquid-glass.md) |
| [Lucide](https://github.com/lucide-icons/lucide) (ISC, parts MIT) 1.89.0 | The icons, and the drawings its filled forms and morphs start from (`parallax-icons`) | [third_party/lucide/PORTED.md](../third_party/lucide/PORTED.md), how: [icons.md](icons.md) |
| [flubber](https://github.com/veltman/flubber) (MIT) @ 0cadadf3 | How two drawings that do not match are paired, point by point (`parallax-icons`) | [third_party/flubber/PORTED.md](../third_party/flubber/PORTED.md), how: [icon-morph.md](icon-morph.md) |
| [AndroidX](https://github.com/androidx/androidx) (Apache-2.0) @ 5086ec67 | Rounded polygons and their morphs (`parallax-widgets`), the pairing of features in icon morphs (`parallax-icons`), Material 3's loading indicator, button group, toolbar and rail | [third_party/androidx/PORTED.md](../third_party/androidx/PORTED.md) |
| [microsoft-ui-xaml](https://github.com/microsoft/microsoft-ui-xaml) (MIT) @ d953343 | The acrylic recipe's values as a backdrop material row (patch 0153's tests) | [third_party/winui/PORTED.md](../third_party/winui/PORTED.md), how: [material-directx.md](material-directx.md#acrylic-as-a-parameter-row) |
| [Chromium](https://chromium.googlesource.com/chromium/src) (BSD-3-Clause) | Wayland subsurfaces for native views; Windows DirectComposition overlay tree and underlay hole | [third_party/chromium/PORTED.md](../third_party/chromium/PORTED.md) |
| [AccessKit](https://github.com/AccessKit/accesskit) (MIT OR Apache-2.0; parts derived from Flutter's engine under the Chromium BSD licence) | The iOS adapter (`accesskit_ios` 0.1.2 with fixes from `main`), in `parallax-ios` | [third_party/accesskit/PORTED.md](../third_party/accesskit/PORTED.md), how: [ios-a11y.md](ios-a11y.md) |
| [Android's frameworks/base](https://android.googlesource.com/platform/frameworks/base) (Apache-2.0) | `MotionEvent.split`: fingers on several native views at once | [third_party/android-frameworks-base/PORTED.md](../third_party/android-frameworks-base/PORTED.md) |
| [React Native](https://github.com/facebook/react-native) (MIT) | The iOS keyboard's spring curve (via Flutter); reduce-motion and reduce-transparency reading on iOS and Android; Android native views' touch dispatch | [third_party/react-native/PORTED.md](../third_party/react-native/PORTED.md) |
| [React Native Reanimated](https://github.com/software-mansion/react-native-reanimated) 4.8.0 (MIT) | `withSpring` config, presets and end rules, `withDecay` config and clamp, `ReduceMotion`, in `parallax-motion` | [third_party/reanimated/PORTED.md](../third_party/reanimated/PORTED.md), how: [motion-values.md](motion-values.md) |
| [Dart SDK](https://github.com/dart-lang/sdk) (BSD-3-Clause) | The VM's seeded `Random`, so Catmull-Rom curves sample as Flutter's do (`parallax-motion`) | [third_party/dart/PORTED.md](../third_party/dart/PORTED.md) |
| [winit](https://github.com/rust-windowing/winit) v0.30.13 (Apache-2.0) | Windows touch and pen (`WM_POINTER`), Wayland `wl_touch`, X11 XInput 2 touch | patches [0021](../patches/0021-touch-windows.patch), [0022](../patches/0022-touch-wayland.patch), [0023](../patches/0023-touch-x11.patch) and [NOTICE](../NOTICE) |
| [wgpu](https://github.com/gfx-rs/wgpu) wgpu-hal v30.0.2 (MIT OR Apache-2.0, used under Apache-2.0) | The DXGI display HDR query (peak nits, SDR white level) for Direct3D 11 headroom; the Vulkan dmabuf import of live images | patches [0163](../patches/0163-hdr-d3d11.patch) and [0214](../patches/0214-live-images.patch), [third_party/wgpu/PORTED.md](../third_party/wgpu/PORTED.md) |
| [wgpu](https://github.com/gfx-rs/wgpu)'s shadow and skybox examples v31.0.1 (MIT OR Apache-2.0, used under Apache-2.0) | `parallax-3d`'s model scene: the shadow pass and the sky | [third_party/wgpu/PORTED.md](../third_party/wgpu/PORTED.md), how: [plugin-3d-models.md](plugin-3d-models.md) |
| [bevy_panorbit_camera](https://github.com/Plonq/bevy_panorbit_camera) 0.36.0 (MIT OR Apache-2.0, used under Apache-2.0) | `parallax-3d`'s orbit camera (its maths) | [third_party/bevy_panorbit_camera/PORTED.md](../third_party/bevy_panorbit_camera/PORTED.md), how: [plugin-3d-models.md](plugin-3d-models.md#the-orbit-camera) |
| [async-task](https://github.com/smol-rs/async-task) 4.8.0 with `WeakWaker` ([Veykril's fork](https://github.com/Veykril/async-task) @ e91a66c; Apache-2.0 OR MIT, used under Apache-2.0) | The tasks of GPUI's scheduler, until a release has `WeakWaker` | patch [0239](../patches/0239-scheduler-async-task.patch), [third_party/async-task/PORTED.md](../third_party/async-task/PORTED.md) |
| [page-lifecycle](https://github.com/GoogleChromeLabs/page-lifecycle) 0.1.2 (Apache-2.0) | The web page lifecycle state machine | patch [0035](../patches/0035-web-lifecycle-and-keyboard-inset.patch), [web-lifecycle.md](web-lifecycle.md) and [NOTICE](../NOTICE) |
| [Quill](https://github.com/shinycake/quill)'s vendored GPUI (Apache-2.0) @ b821a22 | Content masks with rounded corners ([rounded-clipping.md](rounded-clipping.md)) | [third_party/quill/PORTED.md](../third_party/quill/PORTED.md), patch [0244](../patches/0244-rounded-content-masks.patch) and [NOTICE](../NOTICE) |
| [Prism](https://github.com/0xtlt/prismsdk) (MIT OR Apache-2.0, used under MIT) @ d8dad48 | Surfaces drawn by the OS (SwiftUI and RemoteViews renderers, their JSON keys), Live Activities, settings files and Android secrets | [third_party/prism/PORTED.md](../third_party/prism/PORTED.md) |
| [flutter_local_notifications](https://github.com/MaikuB/flutter_local_notifications) (BSD-3-Clause) @ 3a81a42 | Android 16's progress-track notifications (`ProgressStyle`) | [third_party/flutter-local-notifications/PORTED.md](../third_party/flutter-local-notifications/PORTED.md) |
| [cargo-edit](https://github.com/killercup/cargo-edit) (MIT OR Apache-2.0, used under Apache-2.0) | `cargo parallax upgrade`'s walk over a manifest's dependency tables ([cli-upgrade.md](cli-upgrade.md)) | [third_party/cargo-edit/PORTED.md](../third_party/cargo-edit/PORTED.md) |
| [audio_service](https://github.com/ryanheise/audio_service) (MIT) @ 19a4bbb | Android's media session, its notification and playback service (`parallax-media-keys`) | [third_party/audio_service/PORTED.md](../third_party/audio_service/PORTED.md) |
| [browser-fs-access](https://github.com/GoogleChromeLabs/browser-fs-access) v0.40.0 and [idb-keyval](https://github.com/jakearchibald/idb-keyval) v6.3.0 (Apache-2.0) | Picking files in a browser and keeping their handles (`parallax-picked-files`) | [third_party/browser-fs-access/PORTED.md](../third_party/browser-fs-access/PORTED.md), [third_party/idb-keyval/PORTED.md](../third_party/idb-keyval/PORTED.md) |
| [Native Shell](https://github.com/longbridge/nsh) (Apache-2.0) | Number, date, plural, relative time and list formatting and the per-language data files ([i18n.md](i18n.md)) | [third_party/nsh/PORTED.md](../third_party/nsh/PORTED.md) |
| [GPUI Kit](https://github.com/longbridge/gpui-kit) (Apache-2.0) | The facade-path module of its GPUI staging script, so GPUI's macros resolve through `parallax::gpui` (`facade_paths.rs`, patch 0123, fork crate `parallax-gpui-macros`) | [third_party/gpui-kit/PORTED.md](../third_party/gpui-kit/PORTED.md) |

## Read as references

Read, not copied: Expo's module autolinking, Flutter's plugin pubspec and Tauri's mobile plugin folders shaped
`[package.metadata.parallax]` ([plugins.md](plugins.md); rows in [third_party/expo](../third_party/expo/PORTED.md),
flutter and tauri PORTED.md). [gpui-component](https://github.com/longbridge/gpui-component) (Apache-2.0) for touch selection
([text-selection-tests.md](text-selection-tests.md)) and its `gpui-webview` crate for native views
([native-view.md](native-view.md)); its widgets, now GPUI Kit's `gpui-base`, are ported into [parallax-widgets](widgets.md). Flutter's `AccessibilityBridge.java`
and `SemanticsObject.mm` are the oracle for accessibility. Copyleft code (Zed's editor and text crates,
GPL) is never copied.

## Bundled files

| File | From | Licence |
|---|---|---|
| `gradle-wrapper.jar` in cargo-parallax | [Gradle](https://github.com/gradle/gradle) 9.8.2 | Apache-2.0 |
| [examples/hello/fonts](../examples/hello/fonts/) | Noto Sans, Noto Sans Arabic (Google) | SIL OFL 1.1 |
| WebView2 loader in the native-view example's Windows build | Microsoft's WebView2 SDK, via [webview2-com](https://github.com/wravery/webview2-rs) (MIT) | [its README](../examples/native-view/README.md#credits) |
| [assets/brand](../assets/brand/) | the Parallax mark, the owner's own | not Apache-2.0: [README](../assets/brand/README.md) |

## Licence files

Crates with ported code are `Apache-2.0 AND BSD-3-Clause` (or name the MIT term) and ship the source's licence
beside their own: `LICENSE-FLUTTER`, `LICENSE-CHROMIUM`, `LICENSE-REACT-NATIVE`, `LICENSE-EXPO`, `LICENSE-EXACT`, `LICENSE-FLUTTER-WEBSITE`, `LICENSE-WINUI`. Which crate
carries which is in [NOTICE](../NOTICE). "Flutter" and Google marks never appear in a crate or product name; Parallax
is not affiliated with or endorsed by Google or the Flutter project.

---
*Last updated: 2026-12-27 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
