# Patch list: hardening, shadows and liquid glass (0260 on)

Earlier patches: [patch-list-native-views.md](patch-list-native-views.md). How they work: [upstream.md](upstream.md).

| Patch | What it does |
|---|---|
| [0260](../patches/0260-pen-input.patch) | `TouchEvent` `altitude`, `azimuth`, `twist` and `PenHoverEvent`; iOS, Windows and web backends fill them, and web pens are touches ([pen-input.md](pen-input.md)) |
| [0261](../patches/0261-ios-key-repeat-timer-on-close.patch) | Closing an iPhone or iPad window while a key repeats stops the repeat timer (needs 0031) |
| [0262](../patches/0262-hdr-decode-limits.patch) | HDR and AVIF decoding keeps to the caller's `ImageDecodeLimits`, and rav1d refuses an oversized frame before allocating it (needs 0162) |
| [0263](../patches/0263-scale-early-accept.patch) | `ScaleGestureRecognizer::accept_gesture` before the pointer's first event starts the gesture once (needs 0015) |
| [0264](../patches/0264-pen-flat-tilt.patch) | `pen_angles_from_tilt`: a pen lying flat keeps its direction (needs 0260) |
| [0265](../patches/0265-backdrop-drawn-shape.patch) | Glass in a group or morphing from outside its element captures all it draws, and later glass sees it change (needs 0156, 0158, 0169) |
| [0266](../patches/0266-web-clipboard-write-insecure.patch) | Copying on a page served over plain HTTP logs a warning instead of aborting |
| [0267](../patches/0267-windows-register-app-identity.patch) | An unpackaged app registers its AppUserModelID in `set_app_identity`, so scheduled toasts show |
| [0268](../patches/0268-reveal-above-keyboard.patch) | Scroll views and lists reaching under the on-screen keyboard reveal above it (needs 0111) |
| [0269](../patches/0269-governor-recovers-from-solid.patch) | The frame-time governor also judges frames at Solid, so a window gets its glass back (needs 0156) |
| [0270](../patches/0270-shadow-shape-snapped.patch) | A shadow's shape starts from the device pixels its element is drawn to, and a sharp shadow keeps to whole pixels, so a ring is as wide on every side at fractional scales |
| [0271](../patches/0271-dithered-shadows.patch) | Blurred shadows are dithered with the gradients' noise, on every renderer, so a soft shadow shows no bands |
| [0272](../patches/0272-hollow-ring-round-glass.patch) | A sharp shadow ring round an element with a backdrop is painted hollow, after the glass, so the pane does not show it as a fill |
| [0273](../patches/0273-hollow-shadow-round-glass.patch) | A blurred shadow of an element with a backdrop is drawn only around the element, so glass does not show its own shadow (`Primitive::HollowShadow`; every renderer) |
| [0280](../patches/0280-press-ends-without-listeners.patch) | An element disabled or hidden while pressed is not pressed any more: its `active` and `group_active` styles and its coming click go |
| [0281](../patches/0281-a11y-password-mask-graphemes.patch) | A password's accessibility mask has one bullet per grapheme, a text run's as many as its own characters (belongs to 0081) |
| [0282](../patches/0282-end-composition-on-app-edit.patch) | `Window::end_text_composition`: an app's own edit ends the input method's composition; `end_composition` on Wayland, X11 and Windows |
| [0283](../patches/0283-window-display-own-scale.patch) | `Window::display` is the platform window's own answer: on Wayland its bounds use the window's fractional scale, not the output's whole one |
| [0290](../patches/0290-liquid-glass-record.patch) | `BackdropMaterial` carries liquid glass, built by `clear_glass`, `stained_glass`, `frosted_glass`, `frosted_stained_glass`, `lens` and `busy` ([liquid-glass.md](liquid-glass.md); needs 0150, 0169) |
| [0291](../patches/0291-liquid-glass-wgpu.patch), [0292](../patches/0292-liquid-glass-metal.patch), [0293](../patches/0293-liquid-glass-d3d11.patch) | Liquid glass on wgpu and WebGL2, Metal and Direct3D 11 (need 0151, 0152, 0153, and 0290) |
| [0294](../patches/0294-opaque-custom-materials-at-solid.patch) | A custom material whose shader reads nothing behind it is drawn at every tier (needs 0154, 0269) |
| [0295](../patches/0295-d3d11-digest-every-shader-file.patch) | Direct3D 11: the shader build runs again when any `.hlsl` file changes, not only the first |
| [0296](../patches/0296-text-scale-read-once.patch) | `App::text_scale_factor` asks the platform once and again after a change, which redraws every window ([os-settings.md](os-settings.md)) |
| [0297](../patches/0297-backdrop-group-by-element.patch) | Two glass groups with the same bounds stay two when each is inside an element with an id of its own ([material-groups.md](material-groups.md); needs 0158) |
| [0298](../patches/0298-macos-window-move-refused.patch) | macOS: `Window::start_window_move` moves the window itself when the window server drops AppKit's move, as macOS 27.3 can while a program taps the mouse events |
| [0299](../patches/0299-macos-double-click-fill-returns.patch) | macOS: with the "Fill" setting, a second double click on the title bar puts the window back where it was (needs 0298) |
| [0300](../patches/0300-ios-clipboard-images-files.patch) | iOS: `ClipboardItem`'s images and files are read from and written to `UIPasteboard`, files with their contents, so other apps can open them |
| [0301](../patches/0301-web-clipboard-write-images.patch) | Web: copying an image writes it to the clipboard as PNG, with the text beside it |
| [0302](../patches/0302-macos-lib-tests-compile.patch) | macOS: the fork crate's lib tests compile again: the dev-dependencies vendoring drops, and test fixes after 0160 and 0184. Run inside `build/parallax-gpui/` |
| [0303](../patches/0303-clipboard-has-text.patch) | `App::clipboard_has_text`: whether there is text to paste, asked of the OS without reading the clipboard (iOS shows its paste notice for a read) |
| [0304](../patches/0304-press-taken.patch) | `Window::press_taken`, `click_taken` and `take_press`: whether an element in front took the press ([widgets-scaffold-chrome.md](widgets-scaffold-chrome.md)) |
| [0305](../patches/0305-press-given-to-system.patch) | A press given to the window system (move, resize, window menu) ends for GPUI, and the pointer counts as outside until it moves in the window again (needs 0304) |
| [0306](../patches/0306-titlebar-double-click-everywhere.patch) | `Window::titlebar_double_click` on Linux (GNOME's setting) and Windows |
| [0307](../patches/0307-x11-window-move.patch) | X11: a window move without a window manager's help, for a finger too, and never one that starts late |
| [0308](../patches/0308-windows-drag-area-content.patch) | Windows: what lies on a drag area gets its clicks; a caption press ends for GPUI (needs 0304) |
| [0309](../patches/0309-windows-touch-window-move.patch) | Windows: a finger or a pen can move the window |
| [0310](../patches/0310-macos-window-move-guards.patch) | macOS: guards round our own window move (needs 0298) |
| [0311](../patches/0311-half-size-backdrop-pyramid.patch) | Metal: a frosted region whose blur never reads the full-size level keeps a half-size pyramid and copies nothing |

---
*Last updated: 2026-12-30 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
