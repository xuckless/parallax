# Reference apps

Gate 10 compares each look with its OS's own widgets ([presets-checks.md](presets-checks.md)). The references are
apps of ours (Apache-2.0) built on each OS's toolkit, showing examples/widgets' Gallery rows under the same ids,
rendered at test time on the runner: **no OS screenshot is ever committed or published**, only numbers (lead
decision Q7 A). [refapps/](../refapps/) is dev-only and never published.

| App | Toolkit | Look it stands for | Target | Status |
|---|---|---|---|---|
| [refapps/compose](../refapps/compose/) | Jetpack Compose Material 3 (baseline colours) | Matter | Android | built; every Gallery row and the Material catalogue |
| [refapps/swiftui](../refapps/swiftui/) | SwiftUI, one project for iOS and macOS | liquid27, laptop-liquid27 | iOS, macOS | builds (Xcode 27, both targets) |
| [refapps/winui](../refapps/winui/) | WinUI 3, unpackaged C# | Doors11 | Windows | written; first build in CI |
| [refapps/gtk](../refapps/gtk/) | GTK 4 + libadwaita (gtk4-rs, MIT), its own Cargo workspace | Donux | Linux | written; first build in CI |

## Rules for a reference app

- One screen per Gallery screen, its rows in the Gallery's order, each widget's node carrying the Gallery's id where
  the platform's tree reports it (Compose: `testTag` with `testTagsAsResourceId`, which uiautomator reads as the
  resource id; SwiftUI: `accessibilityIdentifier`; WinUI: `AutomationProperties.AutomationId`; GTK: the widget
  name).
- The toolkit's stock widgets and default theme: the look is what we measure against.
- Light and dark from a launch argument: `am start --es appearance dark` (Compose), `-appearance dark` (SwiftUI, read
  from UserDefaults), `--appearance dark` (WinUI, GTK).
- A row of `REFAPPS` in [presets-checks.py](../scripts/presets-checks.py) says which looks it stands for, on which
  backends it runs, how each finds it and its launch arguments; [presets-checks.sh](../scripts/presets-checks.sh)
  builds it (`--ref compose|swiftui|winui|gtk`) and installs it or exports its binary as `REFAPP_BIN`.
- Where a toolkit has no stock widget (iOS check boxes and radios, Adwaita's outline button) the app draws the nearest
  stock thing (SF Symbols, the default button) and says so in a comment; the rows still carry the Gallery's ids.

## Compose

Built by `scripts/presets-checks.sh … android --ref compose` in `target/refapps/compose/` with cargo-parallax's
Gradle wrapper ([crates/cli/templates/android/gradle/wrapper](../crates/cli/templates/android/gradle/wrapper/), Gradle
9.8.2), AGP 9.5.3, Kotlin 2.5.0, the Compose BOM 2026.12.00 (material3 1.5.0, Compose UI 1.13.1), activity-compose
1.13.0 and compileSdk 37.2 (`platforms;android-37.2`; Compose UI 1.13's AAR asks for 37.1 or newer). Versions as of
2026-12-04 from Google's Maven (`compose-bom/maven-metadata.xml`, the BOM's POM, the AARs' `aar-metadata.properties`),
the [AGP release notes](https://developer.android.com/build/releases/gradle-plugin) and the SDK repository
(`repository2-3.xml`). Gradle runs with four workers and 2 GB and is stopped after the build.

Besides the Gallery, [Catalogue.kt](../refapps/compose/src/main/kotlin/io/github/xuckless/parallax/refapp/Catalogue.kt)
draws every stock Material 3 component and its static states, a page each (`am start --es page <name>`: actions,
inputs, containers, bars, dialog, menu, sheet, snackbar, tooltip, date, time, drawer, and `motion`, live controls
for recordings), with Google's Compose Material Catalog sample as the checklist. examples/widgets' Catalogue screen
draws the same pages under the same ids; gallery.json's rows with `"refs": ["compose"]` shoot them (the reference
app gets the page as its `page` extra, ours taps `cat-<page>`).

## SwiftUI, WinUI, GTK

- SwiftUI: [Gallery.xcodeproj](../refapps/swiftui/Gallery.xcodeproj/project.pbxproj) holds one target for
  `iphoneos`, `iphonesimulator` and `macosx`; `xcodebuild -project … -scheme Gallery -sdk iphonesimulator|macosx
  CODE_SIGNING_ALLOWED=NO build` (the CI job `presets-swiftui` and presets-checks.sh run it).
- WinUI: `dotnet build refapps/winui/Gallery.csproj -c Release -p:Platform=x64` (Windows App SDK 1.7, unpackaged, self
  contained); AutomationIds are what UI Automation reports (a11y-uia.ps1).
- GTK: `cargo build --manifest-path refapps/gtk/Cargo.toml` needs `libgtk-4-dev` and `libadwaita-1-dev`; the widget
  name is AT-SPI's accessible id.

Build checks so far: Compose assembles (AGP 9.5.3, BOM 2026.12.00); SwiftUI builds for the iOS simulator and macOS; WinUI and GTK
have not been built (no .NET or GTK here): the end phase's CI runs are their first.
