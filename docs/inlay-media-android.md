# Media inlays on Android

What is behind the kinds of [inlay-media.md](inlay-media.md) here. The runtime they build on:
[inlay-android.md](inlay-android.md). Versions are the newest that compile against API 35.

**Objects outlive the Activity.** A `WebSession`, `Player` or `Camera` is made with the application's context; only its
views are the Activity's. Of two views of one object the last made shows it, and the one before gets it back.

**The whole screen is another window.** GPUI's surface lies above everything in the Activity's window, so a page's or a
video's full screen is a `Dialog`. Picture in picture hides the Activity's content and puts the video in its place.

## Web

| | |
|---|---|
| Made of | Android's `WebView` and androidx.webkit: [WebSessionInlay.kt](../plugins/inlay-web/android/kotlin/io/github/xuckless/parallax/web/WebSessionInlay.kt), [WebChrome.kt](../plugins/inlay-web/android/kotlin/io/github/xuckless/parallax/web/WebChrome.kt), [FileChooser.kt](../plugins/inlay-web/android/kotlin/io/github/xuckless/parallax/web/FileChooser.kt) |
| `private` | A WebView profile of its own, deleted afterwards |
| Permissions | A page's camera, microphone and place: the person is asked per site, then Android asks if it must. The app declares them ([README](../plugins/inlay-web/README.md)) |
| Downloads | Android's `DownloadManager`, into Downloads (Android 9: the app's own folder); not `blob:` links |
| `insets` | Padding of the page's root |
| `swipe_navigation` | Nothing: Android's back is the app's, which sends `back` |
| `inspectable` | Once on, on for every WebView of the app |

## Video

| | |
|---|---|
| Made of | Media3's ExoPlayer: [PlayerInlay.kt](../plugins/inlay-video/android/kotlin/io/github/xuckless/parallax/video/PlayerInlay.kt), [VideoInlay.kt](../plugins/inlay-video/android/kotlin/io/github/xuckless/parallax/video/VideoInlay.kt), [VideoControlsInlay.kt](../plugins/inlay-video/android/kotlin/io/github/xuckless/parallax/video/VideoControlsInlay.kt) |
| Plays | Files, HLS, DASH. Widevine, and PlayReady where the device has it |
| `playing` set again | An ended video starts over; a failed one is tried again where it stood. Both said `playing(false)` first |
| `background` | [PlaybackService.kt](../plugins/inlay-video/android/kotlin/io/github/xuckless/parallax/video/PlaybackService.kt), with the OS's media notification; needs the app's permissions ([README](../plugins/inlay-video/README.md)). Without it the player pauses while the app is off screen |
| Picture in picture | [PictureInPicture.kt](../plugins/inlay-video/android/kotlin/io/github/xuckless/parallax/video/PictureInPicture.kt). `auto_picture_in_picture` from Android 12; before, when the person goes home |
| Cast | In `VideoControls`, for `http` sources: [CastButton.kt](../plugins/inlay-video/android/kotlin/io/github/xuckless/parallax/video/CastButton.kt) |

## Map

| | |
|---|---|
| Made of | Google Maps: [MapViewInlay.kt](../plugins/inlay-map/android/kotlin/io/github/xuckless/parallax/map/MapViewInlay.kt). Needs Google Play services and the app's key ([README](../plugins/inlay-map/README.md)); without either it breaks |
| No network | The poster goes after 4 s, for the empty map. Google never says it, so there is no `failed` |
| Marker colours | Google's pin takes a hue only |

## Camera

| | |
|---|---|
| Made of | CameraX and ML Kit's bundled scanner: [CameraInlay.kt](../plugins/inlay-camera/android/kotlin/io/github/xuckless/parallax/camera/CameraInlay.kt), [BarcodeAnalyzer.kt](../plugins/inlay-camera/android/kotlin/io/github/xuckless/parallax/camera/BarcodeAnalyzer.kt) |
| `zoom` | 1 is the main lens; below it the wide one, where CameraX joins them |
| `photo` | A JPEG in the cache directory |
| Permission | Asked for by the app; granted later, the camera starts when the app is back in front |

## PDF

| | |
|---|---|
| Made of | The OS's `PdfRenderer` in a list that zooms: [Document.kt](../plugins/inlay-pdf/android/kotlin/io/github/xuckless/parallax/pdf/Document.kt), [PagesView.kt](../plugins/inlay-pdf/android/kotlin/io/github/xuckless/parallax/pdf/PagesView.kt). androidx.pdf has no release yet, and its betas need API 36 to compile |
| Links, selection, passwords, pages read aloud | Android 15, and 12 to 14 with the system update that brought them. Before: pictures only, and a file with a password fails |
| Selection | A long press and a drag, on one page, with Copy; no handles |

## Pay

| | |
|---|---|
| Made of | Google's `PayButton` and sheet: [PayButtonInlay.kt](../plugins/inlay-pay/android/kotlin/io/github/xuckless/parallax/pay/PayButtonInlay.kt) |
| `authorized` | Google's `PaymentData` as JSON. The sheet waits for `complete` ([PayCallbacks.kt](../plugins/inlay-pay/android/kotlin/io/github/xuckless/parallax/pay/PayCallbacks.kt)) |
| `complete(false)` | The sheet stays for another card |
| `unavailable` | No Play services, or no card saved |
| `merchant` | Google's merchant ID; may be empty with `test` |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
