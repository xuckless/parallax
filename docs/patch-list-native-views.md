# Patch list: native views, input and focus (0180 on)

What the native view patches of the 0.9 line change. Earlier patches: [patch-list.md](patch-list.md) and
[patch-list-motion.md](patch-list-motion.md); how patches work: [upstream.md](upstream.md).

| Patch | What it does |
|---|---|
| [0180](../patches/0180-native-view-style.patch) | `NativeViewStyle`: a native view's corners, its side of the content and who gets its pointer input (the page by default, on every target), plus scroll groups (`with_native_view_scroll_group`) and their pure placement ([native-view-style.md](native-view-style.md)) |
| [0181](../patches/0181-wgpu-rounded-native-view-holes.patch) | wgpu: antialiased rounded native-view holes ([native-view-hole.md](native-view-hole.md)) |
| [0182](../patches/0182-metal-rounded-native-view-holes.patch) | Metal: the same; the layer stays opaque while only views above the content show |
| [0183](../patches/0183-d3d11-rounded-native-view-holes.patch) | Direct3D 11: the same |
| [0184](../patches/0184-apple-native-views-over-and-in-groups.patch) | macOS and iOS: native views above GPUI's, clipped to their shape, and a clip view per scroll group ([native-view-style.md](native-view-style.md#above-gpuis-content)) |
| [0185](../patches/0185-d3d11-native-view-groups.patch) | Windows: a visual per scroll group ([native-view-windows.md](native-view-windows.md)) |
| [0186](../patches/0186-native-view-touch-arena.patch) | Touches shared with a native view (`TouchEvent::also_given_to_native_view`): the view's taps and the drags it keeps against GPUI's scrolls and touch drags ([native-view-style.md](native-view-shared-input.md#touches-a-view-shares-with-gpui)) |
| [0187](../patches/0187-ios-native-view-touches.patch) | iOS: touches on such a view reach it, Flutter's forwarding recognizer gives them to GPUI too; edge swipe over native views ([native-view-apple.md](native-view-ios.md#touches)) |
| [0188](../patches/0188-wayland-native-view-part.patch) | Wayland: a native view shows a part of its picture (`NativeViewBuffers::set_part`), for a video or camera that fills its place ([inlay-linux.md](inlay-linux.md)) |
| [0189](../patches/0189-ios-embedded-app.patch) | iOS: GPUI inside an app someone else wrote: `IosPlatform::set_runs_inside_host_app`, windows as view controllers the host places ([native-islands.md](native-islands.md)) |
| [0195](../patches/0195-list-scroll-chain.patch) | A `list` inside a scrolling page: a scroll moves the list, and at its edge the page, as `Div` and `uniform_list` do (patch 0111's chain) |
| [0196](../patches/0196-wheel-scroll-decision.patch) | `gpui::wheel_scroll_decision`: who a wheel scroll goes to, decided once and held to its end (Chromium's `MouseWheelPhaseHandler`) |
| [0197](../patches/0197-native-view-scroll-to-who-can.patch) | A scroll or drag over a shared native view goes to whoever can scroll that way (`ScrollTowards`, `NativeView::set_can_scroll_towards`, `owns_current_scroll`) ([native-view-style.md](native-view-shared-input.md#scrolls-over-a-shared-view)) |
| [0198](../patches/0198-apple-native-view-scroll.patch) | macOS, iOS: the view's scrollers answer 0197, and macOS gives each scroll-wheel event to the side that has the scroll |
| [0199](../patches/0199-macos-touches-over-native-views.patch) | macOS 27: a finger on a native view is the view's and GPUI's (0186's contest) ([desktop-touch-macos.md](desktop-touch-macos.md)) |
| [0200](../patches/0200-native-view-focus-protocol.patch) | One keyboard focus between a window and its native views: Tab goes in at an end and out at the other, and a view under a modal (`aria_modal`) takes no pointer, keyboard or screen reader ([native-view-focus.md](native-view-focus.md)) |
| [0201](../patches/0201-macos-native-view-focus.patch) | macOS: Tab through a native view's parts and out at either end, and a first press on a native view in a window without the keyboard acts ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0202](../patches/0202-ios-native-view-focus.patch) | iOS: first responder and GPUI's focus move together, for native views and a host app's fields; Tab through a view and out ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0203](../patches/0203-web-native-view-focus.patch) | Web: Tab through a native view's elements and out, a view under a modal `inert`, and a page's field takes GPUI's focus ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0204](../patches/0204-windows-native-view-focus.patch) | Windows: GPUI's window takes the keyboard back from a native view's own window (WebView2) when focus leaves the view ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0205](../patches/0205-vertical-drags-content-uses.patch) | A touch's start tells the platform which vertical drags the content uses (`VerticalDragsContentUses`, `PlatformWindow::set_vertical_drags_content_uses`), from the scroll views and drag competitors under it; `Window::compete_for_vertical_scroll` for a view that scrolls by touch drags itself ([web-islands-input.md](web-islands-input.md)) |
| [0206](../patches/0206-web-gestures-shared-with-page.patch) | Web: a canvas in a page shares the wheel and a finger's drags with the page (`data-gpui-pointer-input`, `gestures_shared_with_page.rs`; needs 0196) ([web-islands-input.md](web-islands-input.md)) |
| [0207](../patches/0207-native-view-having-drag.patch) | `PlatformWindow::on_native_view_having_drag`: whose a finger's drag over a native view is, before GPUI's slop (needs 0197) |
| [0208](../patches/0208-web-native-view-shared-input.patch) | Web: a DOM element shares the wheel and a finger's drags with GPUI's page around it (needs 0197, 0206, 0207) ([native-view-web-input.md](native-view-web-input.md)) |
| [0210](../patches/0210-native-view-gesture-owner.patch) | A gesture shared with a native view has one owner, however many fingers join it: two undecided fingers are the view's pinch, and an extra finger never flips a decided gesture; the touch keeps the view it started on ([native-view-shared-input.md](native-view-shared-input.md#touches-a-view-shares-with-gpui)) |
| [0211](../patches/0211-repeated-flings-speed-up.patch) | iOS: quick flings in a row speed up as `UIScrollView`'s do (it replaced 0209) ([scroll-physics.md](scroll-physics.md#repeated-flings)) |
| [0212](../patches/0212-lists-overscroll.patch) | `list` and `uniform_list` overscroll as `div` scroll containers do, and one of several nested scroll views moves with a pan ([overscroll-lists.md](overscroll-lists.md)) |
| [0213](../patches/0213-gestures-for-every-finger.patch) | Any number of fingers at once: a gesture, long press and fling for each, one pan per scroll view (`MultitouchDragStrategy`), a pinch per element ([many-fingers.md](many-fingers.md)); `Window::current_touch_id` and `is_touch_down` ([pointer-source.md](pointer-source.md#which-finger-patch-0213)) |
| [0214](../patches/0214-live-images.patch) | Live images (`LiveImage`, `live_image()`): pictures whose frames present the window without drawing it, and glass that refracts a native view given a picture of it (`NativeView::set_picture_for_glass`); wgpu first ([live-images.md](live-images.md)) |
| [0215](../patches/0215-metal-live-images.patch) | Metal (macOS, iOS): draws live images, and the pictures of native views under glass (needs 0214) ([material-metal.md](material-metal.md)) |
| [0216](../patches/0216-directx-live-images.patch) | Live images and the pictures of native views under glass on Direct3D 11: frames from memory, linear light toned onto the headroom, and Direct3D textures, also shared ones with a keyed mutex ([material-directx.md](material-directx.md)) |
| [0220](../patches/0220-web-lost-touch-ends.patch) | Web: a finger whose end never came is cancelled by the next start; every finger can tap a text field ([native-view-web-input.md](native-view-web-input.md)) |
| [0221](../patches/0221-macos-touches-on-several-views.patch) | macOS: fingers on the page and on several native views are gestures of their own ([desktop-touch-macos.md](desktop-touch-macos.md)) |
| [0222](../patches/0222-ios-native-view-touch-reset.patch) | iOS: a native view's touch recognizer counts each sequence from no fingers ([native-view-ios.md](native-view-ios.md)) |
| [0223](../patches/0223-ios-launch-without-scene.patch) | iOS: GPUI's launch runs when the app finishes launching, before a scene, so a background start runs the app ([run-without-a-window.md](run-without-a-window.md)) |
| [0224](../patches/0224-apple-app-delegate-hooks.patch) | Apple: GPUI's delegates call functions an app registers for a push token, a push and a home screen shortcut (`AppDelegateHook`), where plugins swizzled ([services-phone.md](services-phone.md)) |
| [0225](../patches/0225-apple-user-activity-hook.patch) | Apple: GPUI's delegates give an `NSUserActivity` that is not a web link (a Spotlight result) to a registered function ([services-opened.md](services-opened.md)); on macOS a web link goes to `open_urls`, as on iOS, and the function never sees it |
| [0226](../patches/0226-windows-new-window-on-work-area.patch) | Windows: a new window is kept on its monitor's work area: a frame larger than it shrinks to fit (never below the window's min size), then slides on, title bar first; windows that fit and fullscreen are untouched |
| [0227](../patches/0227-windows-menu-bar-press.patch) | Windows: a non-client press on an `HMENU` menu bar (`HTMENU`) is left to `DefWindowProc`, so the menu opens |
| [0228](../patches/0228-windows-redirection-bitmap-for-opaque-windows.patch) | Windows: `WindowParams` carries `window_background`; under DirectComposition only a see-through window (transparent, blurred, Mica) is created with `WS_EX_NOREDIRECTIONBITMAP`, so an opaque one draws its `HMENU` menu bar ([system-windows.md](system-windows.md)) |
| [0236](../patches/0236-dmabuf-ownership.patch) | wgpu: a frame takes its dmabuf live images (0214) over from their writer and gives them back, layout and queue family, as Vulkan asks of memory from another driver ([live-images.md](live-images.md#what-a-frame-can-be)) |
| [0231](../patches/0231-native-view-bounds-while-drawing.patch) | `NativeView::bounds` answers the last frame's place while the next one is drawn (since `b3503fc` it answered none then, and inlays heard that they show again on every frame) |
| [0240](../patches/0240-windows-menu-bar-key-command.patch) | Windows: `SC_KEYMENU` and `WM_SYSCHAR` are swallowed only in a window without an `HMENU` menu bar, so Alt with a letter and what sends the command open the bar again (GPUI swallows both in every window since `b3503fc`) |
| [0241](../patches/0241-keep-a11y-tree.patch) | `Window::keep_a11y_tree`, debug builds: the accessibility tree is built with no assistive technology asking, for a tool that reads it; `Window::is_a11y_requested`: whether the system asks ([cli-inspect.md](cli-inspect.md)) |
| [0242](../patches/0242-last-a11y-trees.patch) | `Window::a11y_tree_updates`, debug builds: the last frame's trees, the window's own and those grafted for native views |
| [0243](../patches/0243-capture-frame.patch) | `Window::capture_frame`, debug builds: the last frame as a picture on every platform; on the web once the GPU is done |
| [0244](../patches/0244-rounded-content-masks.patch) | Content masks with corner radii: a rounded element with hidden overflow clips its children to its shape, on every renderer ([rounded-clipping.md](rounded-clipping.md)) |
| [0245](../patches/0245-web-entry-per-page-history.patch) | `Window::follow_route_information` and `set_route_information`; on the web an entry and an address per page (Flutter's `MultiEntriesBrowserHistory`), for an app with a router ([web-history.md](web-history.md)) |
| [0246](../patches/0246-restoration-data.patch) | `Window::set_restoration_data` and `restoration_data`: a string the app gets back after the OS ended it; iOS through the scene's `stateRestorationActivity` ([router.md](router.md)) |
| [0247](../patches/0247-gpu-textures.patch) | `Window::gpu_share` and `on_gpu_share_changed`: the device a window draws with, for textures made outside GPUI; `LiveImagePixels::GpuTexture` shows one without a copy; core, wgpu ([gpu-textures.md](gpu-textures.md)) |
| [0248](../patches/0248-metal-gpu-textures.patch) | The same on Metal (macOS, iOS), for the window whose queue the texture was drawn on (needs 0215, 0247) |
| [0250](../patches/0250-inspector-stop-picking.patch) | `Inspector::stop_picking`, and GPUI's inspector panel at most half the window wide, debug builds ([inspector.md](inspector.md)) |
| [0251](../patches/0251-android-gl-rgba-atlas.patch) | Android on OpenGL ES: the colour atlas is RGBA, as on WebGL2, so images, colour emoji and live images draw (GL ES refuses BGRA bytes for wgpu's RGBA8 texture) |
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

---
*Last updated: 2026-12-27 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
