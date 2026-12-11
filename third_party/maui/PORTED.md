# Ported from .NET MAUI

.NET MAUI ([dotnet/maui](https://github.com/dotnet/maui)) is MIT (see `LICENSE` here). cargo-parallax ports its
single-project resources (MauiIcon, MauiSplashScreen: the Resizetizer MSBuild tasks) for `[app.icon]` and
`[app.splash]` ([cli-icon-splash.md](../../docs/cli-icon-splash.md)); the crate declares `MIT` and ships `LICENSE-MAUI`.
Rows follow AGENTS.md porting rules 4 and 10 so later MAUI changes can be compared. Pinned commit:
`59f63308a5f2b84c64ef3ec7ecdd6d6caf11264f` (`main`, read 2026-12-10).

Sync rule: when a MAUI release changes a source path below, read its diff for new metadata, sizes or Android/iOS
resource changes worth adopting.

| MAUI path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `src/SingleProject/Resizetizer/src/SkiaSharpAppIconTools.cs` | `59f6330` | `crates/cli/src/icon.rs` (`Layers::background`, `foreground`, `full`) | port (behaviour) | SkiaSharp (resvg/tiny-skia draw the same layers); `ClipShape.Circle` (no round icons); `BaseSize` for icons (every icon size is fixed); `Stream` output |
| `src/SingleProject/Resizetizer/src/AndroidAdaptiveIconGenerator.cs` | `59f6330` | `crates/cli/src/icon.rs` (`Layers::launcher_icon`, `LAYERED_ADAPTIVE_ICON`) | port (behaviour, template) | `MonochromeFile` (the foreground is the monochrome layer, MAUI's default); `_round.xml`; up-to-date checks and retry policy; MAUI's `{name}` file names (Parallax keeps `ic_launcher`) |
| `src/SingleProject/Resizetizer/src/SkiaSharpTools.cs` | `59f6330` | `crates/cli/src/icon.rs` (`Svg::draw`), `crates/cli/src/splash.rs` (`Splash::read` fit, `image`) | port (behaviour) | raster inputs, `ResizeQuality` sampling, lossless WebP, file retry; the splash canvas is `BaseSize` (GetCanvasSize's BaseSize branch), not `Resize`'s fitted size, so the drawable-v31 `fill` never stretches it |
| `src/SingleProject/Resizetizer/src/DpiPath.cs` | `59f6330` | `crates/cli/src/icon.rs` (`WEB_ICON_PX` from `Generic.AppIcon`; `DENSITIES` comment), `crates/cli/src/splash.rs` (`IOS_SCALES`) | port (data) | Windows, WPF and `night` tables; `Ios.AppIcon` (Flutter's AppIcon set is a superset and stays); `Android.AppIcon` `_round` rows |
| `src/SingleProject/Resizetizer/src/ResizeImageInfo.cs` | `59f6330` | `crates/cli/src/config.rs` (`IconLayers`, `Splash`, `APP_DEFAULTS`) | port (behaviour) | `Link`/alias, `Resize`, `DarkFile`, `DarkColor`, `DarkTintColor`, `MonochromeFile`, `ResizeQuality` |
| `src/SingleProject/Resizetizer/src/Utils.cs`, `ColorTable.cs` | `59f6330` | `crates/cli/src/config.rs` (`hex_rgb`) | pattern | `#argb`/`#aarrggbb` and SkiaSharp's named colours: colours are CSS `#rgb`/`#rrggbb`, as `web.background` |
| `src/SingleProject/Resizetizer/src/GenerateSplashAndroidResources.cs` | `59f6330` | `crates/cli/src/splash.rs` (`Splash::android`) | port (behaviour, templates) | night (dark) resources; copying non-resized images; `maui_` names (→ `parallax_`) |
| `src/SingleProject/Resizetizer/src/GenerateSplashStoryboard.cs` | `59f6330` | `crates/cli/src/splash.rs` (`Splash::ios`) | port (behaviour) | `MauiNoSplash.storyboard` (no `[app.splash]` keeps Flutter's plain storyboard); the image as a bundle resource (→ asset catalog) |
| `src/SingleProject/Resizetizer/src/Resources/MauiSplash.storyboard` | `59f6330` | `crates/cli/templates/ios/SplashScreen.storyboard` | port (template) | placeholders renamed to `{{…}}`; alpha fixed at 1 |
| `src/SingleProject/Resizetizer/src/GenerateSplashAssetCatalog.cs` | `59f6330` | `crates/cli/src/splash.rs` (the image set's `Contents.json`) | port (template) | the dark appearance images and `MauiSplashColor` colour set |
| `src/Core/src/Platform/Android/Resources/values/styles.xml` (`Maui.SplashTheme`) | `59f6330` | `crates/cli/src/splash.rs` (`ANDROID_THEME_START`, `ANDROID_SPLASH_SCREEN_ITEMS`) | port (template) | parent `Maui.MainTheme.NoActionBar` (→ `android:Theme.DeviceDefault.Light.NoActionBar`); the `maui_splash` attribute MAUI's Activity reads to swap themes; Android 12 items when `compileSdk` < 31 |
| `src/Core/src/Platform/Android/Resources/drawable/maui_splash.xml` | `59f6330` | `crates/cli/src/splash.rs` (`ANDROID_SPLASH`) | port (template) | none |
| `GenerateSplashAssets.cs`, `WindowsIconGenerator.cs`, `GeneratePackageAppxManifest.cs` | `59f6330` | none | not ported | Windows (MSIX) splash and tiles: Parallax's Windows build is `cargo build` |
