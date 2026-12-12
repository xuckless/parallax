# parallax-inlay-video

Video in a Parallax app: AVPlayer, Media3, Media Foundation, GStreamer. On
[`parallax-inlay`](https://docs.rs/parallax-inlay).

Sound that goes on in the background (`plays_in_background`), and picture in picture, need `UIBackgroundModes` with
`audio` in an iOS app's Info.plist: `[package.metadata.parallax.ios.info_plist]` in its `Cargo.toml`. The app declares
it, not this crate, because App Review asks the app why it plays there.

On Android `plays_in_background` needs three permissions of the app's own, for the same reason, under
`[package.metadata.parallax.android]` `permissions`: `android.permission.WAKE_LOCK`,
`android.permission.FOREGROUND_SERVICE` and `android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK`.

A file the app ships ([cli-assets.md](https://github.com/xuckless/parallax/blob/main/docs/cli-assets.md)) is a path on
every target but two: `asset:///video/clip.mp4` in an APK, and on the web a URL beside the page. A `VideoPlayer` takes
one source, so the app picks a codec the target decodes.
