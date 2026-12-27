# cargo parallax: app assets

`app.assets = "assets"` in `parallax.toml` names a directory, relative to `parallax.toml`, that cargo parallax copies
as-is into every build: videos, pictures, data files the app opens at run time. Unset: nothing is copied. Source:
`copy_assets` in [template.rs](../crates/cli/src/template.rs), called by each target's command. The copy is cleared
and redone every run, so a file removed from the directory leaves the build too. Shared keys: [cli.md](cli.md).

## Where the directory lands

| Target | Copied to | The app finds it at |
|---|---|---|
| iOS | `assets/` next to the generated Xcode project; the Run Script build phase ([project.pbxproj](../crates/cli/templates/ios/Runner.xcodeproj/project.pbxproj)) copies it into the `.app` before Xcode signs it | `[[NSBundle mainBundle] resourcePath]/assets/` |
| Android | the Gradle project's `src/main/assets/` | the APK's `assets/`: `AssetManager` paths with no prefix (`getAssets().openFd("video/x.mp4")`); AAPT leaves `.mp4`, `.jpg`, `.png` uncompressed, so `openFd` works on them |
| Web | `assets/` in the site, next to `index.html` | the relative URL `assets/…` |
| macOS | `<app>.app/Contents/Resources/assets/` | `[[NSBundle mainBundle] resourcePath]/assets/` |
| Linux, Windows | `assets/` next to the binary (`<target dir>/<debug or release>/`) | the executable's directory `/assets/` |

Linux and Windows share that directory between the apps of one target directory: the last run's assets are there.

## Opening one

- A picture: `img(parallax::asset_image("photos/hill.webp"))` on every target ([asset.rs](../crates/parallax/src/asset.rs)). It is
  read and decoded off the main thread when first drawn (on Android through the `AssetManager`, [apk.rs](../crates/parallax/src/asset/apk.rs)),
  and changes in the running app when its file is saved under [`cargo parallax dev`](cli-dev.md).
- Any other file: `parallax::asset_address("video/x.mp4")`, its path on the desktop and iOS and its URL on the web. On Android
  it is `asset:///video/x.mp4`, which inlays and Media3 read and `std::fs` does not: open it with the `AssetManager`.
  `parallax_inlay::bundled_asset_address` is the same function.

A plain `cargo run`, which copies nothing, finds the crate's own `assets/`.

## Serving media on the web

`run web`'s server answers `Range: bytes=…` requests with `206 Partial Content` (and says `Accept-Ranges: bytes`),
because Safari plays no video without them and HLS byte-range playlists need them. It serves `.m3u8` as
`application/vnd.apple.mpegurl` and `.avif`, `.m4s`, `.mp4` with their media types (`MIME_TYPES` in
[web.rs](../crates/cli/src/web.rs)). Any static host does the same.

## Example

```toml
[app]
name = "Paraphrase"
id = "io.github.xuckless.parallax.paraphrase"
assets = "assets"
```

[examples/demo](../examples/demo/parallax.toml) ships its video ladder and poster this way.

---
*Last updated: 2026-12-26 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
