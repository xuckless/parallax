//! `[app.splash]`: .NET MAUI's MauiSplashScreen per target (docs/cli-icon-splash.md). The SVG fits `base_size` points,
//! is drawn on `color` and tinted, then becomes Android's splash theme and drawables, iOS's launch storyboard and
//! asset, and the web page's first paint (web.rs). macOS and the other desktops have none, as in MAUI.
//!
//! Ported from dotnet/maui @ 59f63308a5f2b84c64ef3ec7ecdd6d6caf11264f: src/SingleProject/Resizetizer/src/
//! GenerateSplashAndroidResources.cs (the colour, the two `_image` drawables, the PNGs), GenerateSplashStoryboard.cs
//! (templates/ios/SplashScreen.storyboard), GenerateSplashAssetCatalog.cs (the image set's Contents.json),
//! DpiPath.cs (`IOS_SCALES`), SkiaSharpTools.cs (the fit), and src/Core/src/Platform/Android/Resources/
//! values/styles.xml (`Maui.SplashTheme`) and drawable/maui_splash.xml. Copyright (c) .NET Foundation and
//! Contributors. MIT, see third_party/maui/LICENSE. MAUI's `maui_` resource names are `parallax_` here.

use std::path::Path;

use crate::config::{self, Rgb};
use crate::error::CliError;
use crate::icon::{DENSITIES, Svg};
use crate::template::render;

/// The parallax.toml key the splash SVG's errors name.
const SPLASH_KEY: &str = "app.splash.file";

/// MAUI's GenerateSplashAndroidResources.PreferredImageSize: the Android 12+ splash icon's side in dp.
const PREFERRED_IMAGE_SIZE: f32 = 108.0;

/// First API with `android:windowSplashScreen*` (Android 12). Below it as `compileSdk` the theme leaves them out, so
/// aapt2 still builds; MAUI always compiles against a newer SDK.
const SPLASH_SCREEN_API: u32 = 31;

/// MAUI's DpiPath.Ios.Image / SplashImageAsset: (file suffix, scale). To add a scale: add a row.
const IOS_SCALES: [(&str, f32); 3] = [("", 1.0), ("@2x", 2.0), ("@3x", 3.0)];

/// The asset catalog image the storyboard shows (MAUI's themed catalogue calls it MauiSplashImage).
const IOS_IMAGE: &str = "SplashImage";

const IOS_STORYBOARD: &str = include_str!("../templates/ios/SplashScreen.storyboard");

/// A read `[app.splash]`.
pub struct Splash {
    svg: Svg,
    /// `base_size`, else the SVG's size, in points: the PNGs' canvas, and what MAUI's CalculateScaledSize takes the
    /// aspect of.
    base: (f32, f32),
    /// The SVG fitted into `base`, in points: MAUI's SkiaSharpTools.GetScaledSize at scale 1. The web page's size.
    fitted: (f32, f32),
    color: Rgb,
    tint: Option<Rgb>,
}

impl Splash {
    /// Reads and parses the SVG, relative to `app_dir`, so a missing or bad file fails before the build.
    pub fn read(app_dir: &Path, splash: &config::Splash) -> Result<Splash, CliError> {
        let svg = Svg::load(SPLASH_KEY, &app_dir.join(&splash.file))?;
        let (width, height) = svg.size();
        let base = splash
            .base_size
            .map_or((width, height), |[w, h]| (w as f32, h as f32));
        let ratio = (base.0 / width).min(base.1 / height);
        Ok(Splash {
            svg,
            base,
            fitted: (width * ratio, height * ratio),
            color: splash.color,
            tint: splash.tint,
        })
    }

    /// The image's size in points (CSS px on the web).
    pub fn size(&self) -> (f32, f32) {
        self.fitted
    }

    /// The image at `scale`: `color` on a `base` canvas, then the SVG fitted inside it, centred and tinted (MAUI's
    /// SkiaSharpTools.Draw with the splash's Color as background). MAUI's Resize makes the canvas the fitted size
    /// while its drawable-v31 item takes `base`'s aspect with `gravity="fill"`, which stretches the image when the
    /// two aspects differ; a `base` canvas (GetCanvasSize's BaseSize branch) keeps every target's image undistorted.
    fn image(&self, scale: f32) -> Result<Vec<u8>, CliError> {
        let px = |side: f32| (side * scale).round() as u32;
        let mut pixmap = self
            .svg
            .canvas(px(self.base.0), px(self.base.1), Some(self.color))?;
        self.svg.draw(&mut pixmap, 1.0, self.tint)?;
        self.svg.png(pixmap)
    }

    /// Android's splash: (path under the Gradle project, bytes). The manifest gives the Activity
    /// `@style/Parallax.SplashTheme` (android.rs); `target_sdk` is the `compileSdk`.
    pub fn android(&self, target_sdk: u32) -> Result<Vec<(String, Vec<u8>)>, CliError> {
        let res = "src/main/res";
        let [r, g, b] = self.color;
        // MAUI's CalculateScaledSize: the base size's aspect inside PREFERRED_IMAGE_SIZE.
        let (w, h) = self.base;
        let (dp_w, dp_h) = match w > h {
            true => (PREFERRED_IMAGE_SIZE, h / w * PREFERRED_IMAGE_SIZE),
            false => (w / h * PREFERRED_IMAGE_SIZE, PREFERRED_IMAGE_SIZE),
        };
        let splash_screen = match target_sdk >= SPLASH_SCREEN_API {
            true => ANDROID_SPLASH_SCREEN_ITEMS,
            false => "",
        };
        let mut files = vec![
            (
                format!("{res}/values/parallax_splash.xml"),
                format!(
                    "{ANDROID_HEADER}<resources>\n    <color name=\"parallax_splash_color\">#{r:02X}{g:02X}{b:02X}</color>\n{ANDROID_THEME_START}{splash_screen}    </style>\n</resources>\n"
                ),
            ),
            (
                format!("{res}/drawable/parallax_splash.xml"),
                format!("{ANDROID_HEADER}{ANDROID_SPLASH}"),
            ),
            (
                format!("{res}/drawable/parallax_splash_image.xml"),
                format!("{ANDROID_HEADER}{ANDROID_IMAGE}"),
            ),
            (
                format!("{res}/drawable-v31/parallax_splash_image.xml"),
                format!(
                    "{ANDROID_HEADER}<layer-list xmlns:android=\"http://schemas.android.com/apk/res/android\">\n  <item android:width=\"{dp_w:.0}dp\" android:height=\"{dp_h:.0}dp\" android:gravity=\"center\">\n    <bitmap android:gravity=\"fill\" android:src=\"@drawable/parallax_splash_logo\" android:mipMap=\"true\" />\n  </item>\n</layer-list>\n"
                ),
            ),
        ]
        .into_iter()
        .map(|(path, text)| (path, text.into_bytes()))
        .collect::<Vec<_>>();
        for density in &DENSITIES {
            files.push((
                format!("{res}/drawable-{}/parallax_splash_logo.png", density.name),
                self.image(density.scale())?,
            ));
        }
        Ok(files)
    }

    /// iOS's launch screen: (path under the Xcode project, bytes). The storyboard replaces the template's plain one.
    pub fn ios(&self) -> Result<Vec<(String, Vec<u8>)>, CliError> {
        let set = format!("Runner/Assets.xcassets/{IOS_IMAGE}.imageset");
        let images: Vec<String> = IOS_SCALES
            .iter()
            .map(|(suffix, scale)| {
                format!(
                    "    {{\n      \"idiom\": \"universal\",\n      \"filename\": \"splash{suffix}.png\",\n      \"scale\": \"{scale}x\"\n    }}"
                )
            })
            .collect();
        let contents = format!(
            "{{\n  \"images\": [\n{}\n  ],\n  \"info\": {{\n    \"version\": 1,\n    \"author\": \"xcode\"\n  }}\n}}\n",
            images.join(",\n")
        );
        let channel = |c: u8| (c as f32 / 255.0).to_string();
        let [r, g, b] = self.color;
        let storyboard = render(
            IOS_STORYBOARD,
            &[
                ("image", IOS_IMAGE.into()),
                ("red", channel(r)),
                ("green", channel(g)),
                ("blue", channel(b)),
            ],
        );
        let mut files = vec![
            (format!("{set}/Contents.json"), contents.into_bytes()),
            (
                "Runner/Base.lproj/LaunchScreen.storyboard".into(),
                storyboard.into_bytes(),
            ),
        ];
        for (suffix, scale) in IOS_SCALES {
            files.push((format!("{set}/splash{suffix}.png"), self.image(scale)?));
        }
        Ok(files)
    }
}

const ANDROID_HEADER: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- Generated by cargo-parallax from [app.splash]. Rewritten every run. Ported from dotnet/maui @\n     59f63308a5f2b84c64ef3ec7ecdd6d6caf11264f. Copyright (c) .NET Foundation and Contributors. MIT, see\n     third_party/maui/LICENSE. -->\n";

/// MAUI's Maui.SplashTheme, its parent the theme an Activity gets without one (DeviceDefault.Light) minus the action
/// bar ParallaxActivity already hides. MAUI's `maui_splash` attribute, which its Activity reads to swap themes, is
/// left out: the splash stays the window background under the app's surface.
const ANDROID_THEME_START: &str = "    <style name=\"Parallax.SplashTheme\" parent=\"android:Theme.DeviceDefault.Light.NoActionBar\">\n        <item name=\"android:windowBackground\">@drawable/parallax_splash</item>\n";

/// Maui.SplashTheme's Android 12+ items.
const ANDROID_SPLASH_SCREEN_ITEMS: &str = "        <item name=\"android:windowSplashScreenBackground\">@color/parallax_splash_color</item>\n        <item name=\"android:windowSplashScreenAnimatedIcon\">@drawable/parallax_splash</item>\n";

/// MAUI's drawable/maui_splash.xml: the colour with the image centred on it.
const ANDROID_SPLASH: &str = "<layer-list xmlns:android=\"http://schemas.android.com/apk/res/android\" android:opacity=\"opaque\">\n  <item android:drawable=\"@color/parallax_splash_color\" />\n  <item android:drawable=\"@drawable/parallax_splash_image\" android:gravity=\"center\" />\n</layer-list>\n";

/// GenerateSplashAndroidResources.WriteDrawable: the image at its own size, centred (before Android 12).
const ANDROID_IMAGE: &str = "<layer-list xmlns:android=\"http://schemas.android.com/apk/res/android\">\n  <item>\n    <bitmap android:gravity=\"center\" android:src=\"@drawable/parallax_splash_logo\" android:mipMap=\"true\" />\n  </item>\n</layer-list>\n";
