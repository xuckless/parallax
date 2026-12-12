# Media inlays: web, video, map, camera, PDF, pay

What each OS does behind the kinds of the media plugins. The props, events and commands are in each plugin's `inlays/`
specs ([inlay-specs.md](inlay-specs.md)); how the Swift side works is in [inlay-apple.md](inlay-apple.md).
Windows' own facts are in [inlay-windows.md](inlay-windows.md), Linux's in [inlay-linux.md](inlay-linux.md).

**An object owns the state, a view shows it.** `WebSession`, `Player` and `Camera` live as long as their handle. Their
views come and go: a list recycles a video's view, and the video plays on. What goes wrong with the content (no network,
a wrong password, no permission) is the kind's `failed` event and leaves the inlay's poster up; the app can fix it and
go on. An inlay breaks for good only when its view can't exist.

The tables are Apple's. Android: [inlay-media-android.md](inlay-media-android.md). The browser:
[inlay-media-web.md](inlay-media-web.md).

## Web

| | iOS and macOS |
|---|---|
| Made of | `WKWebView`: [WebSession.swift](../plugins/inlay-web/apple/WebSession.swift), [WebView.swift](../plugins/inlay-web/apple/WebView.swift), [WebDialogs.swift](../plugins/inlay-web/apple/WebDialogs.swift) |
| Two views of one session | The last one made has the page; the one before gets it back |
| `evaluate` before the first page | Waits for it; answered with `ok: false` if none comes |
| `message` | `window.parallax.postMessage(text)`, from the page itself, not from frames in it |
| New windows, `external_schemes` | Not opened: `opened` has the URL |
| `alert`, `confirm`, `prompt`, file inputs | The OS's own |
| `insets` | iOS: the scroll view's. macOS 26 and later; nothing before |
| Not there | Downloads (cancelled), `inspectable` before macOS 13.3 |

## Video

| | iOS and macOS |
|---|---|
| Made of | `AVPlayer`: [Player.swift](../plugins/inlay-video/apple/Player.swift), [Video.swift](../plugins/inlay-video/apple/Video.swift); `VideoControls` is `AVPlayerViewController` or `AVPlayerView` |
| Plays | Files and HLS; no DASH. FairPlay ([ContentKeys.swift](../plugins/inlay-video/apple/ContentKeys.swift)); other schemes fail |
| `playing` set again | An ended video starts over; a failed one is tried again where it stood |
| `title`, `artist` | Either one puts the player on the lock screen and in Control Center ([MediaCenter.swift](../plugins/inlay-video/apple/MediaCenter.swift)); the player that began last has the controls |
| Sound | iOS: other apps' sound plays on until a player is heard. A session that records is left alone |
| Picture in picture, full screen | Go on when the view is recycled; the player's next view takes them back |
| `auto_picture_in_picture` | iOS only |
| `background` | iOS: needs `UIBackgroundModes` ([README](../plugins/inlay-video/README.md)). A Mac app always plays on |

## Map

| | iOS and macOS |
|---|---|
| Made of | `MKMapView`: [MapView.swift](../plugins/inlay-map/apple/MapView.swift) |
| `zoom` | Web map zoom, turned into the camera's distance (MapKit sees 30° from top to bottom) |
| `moved` | Once at rest, if the person left the place the app asked for. Not for `camera`, `fly_to` or a resize, which keeps the centre and zoom |
| `insets` | MapKit centres in what is left and keeps its legal line there |
| `marker_tapped` | The pin is let go at once, so it can be tapped again |
| `maplibre_style` | Unused |

## Camera

| | iOS and macOS |
|---|---|
| Made of | `AVCaptureSession` on a queue of its own: [CameraRig.swift](../plugins/inlay-camera/apple/CameraRig.swift), [Camera.swift](../plugins/inlay-camera/apple/Camera.swift) |
| `facing` | iOS. A Mac uses the camera the person chose |
| `zoom`, `torch` | iOS; 1 is the wide lens, also on phones whose camera can go wider. A Mac has neither |
| `scan` | iOS, macOS 13 and later. A code is told once while it stays in view |
| `photo` | HEIC where the camera has it, else JPEG, turned upright, a front camera's not mirrored |
| Permission | Asked for at the first use, with the app's sentence ([README](../plugins/inlay-camera/README.md)); refused, `failed` |

## PDF

| | iOS and macOS |
|---|---|
| Made of | PDFKit: [PdfView.swift](../plugins/inlay-pdf/apple/PdfView.swift) |
| `page` | Told when the person turns to another |
| Links | `link` has the URL; links within the document work by themselves |

## Pay

| | iOS and macOS |
|---|---|
| Made of | `PKPaymentButton` and PassKit's sheet: [PayButton.swift](../plugins/inlay-pay/apple/PayButton.swift) |
| Needs | The app's merchant ID ([README](../plugins/inlay-pay/README.md)) |
| `authorized` | Apple Pay's token as on the web: `paymentData`, `paymentMethod`, `transactionIdentifier` |
| `complete(false)` | The sheet stays for another card |
| `google_gateway`, `test` | Unused |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
