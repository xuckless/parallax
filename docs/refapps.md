# Reference apps

Gate 10 compares each look with its OS's own widgets ([presets-checks.md](presets-checks.md)). The references are
apps of ours (Apache-2.0) built on each OS's toolkit, showing examples/widgets' Gallery rows under the same ids,
rendered at test time on the runner: **no OS screenshot is ever committed or published**, only numbers (lead
decision Q7 A). [refapps/](../refapps/) is dev-only and never published.

| App | Toolkit | Target | Status |
|---|---|---|---|
| [refapps/compose](../refapps/compose/) | Jetpack Compose Material 3 (baseline colours) | Android | pilot (Wave 22): the Gallery's rows |
| refapps/gtk | GTK 4 + libadwaita | Linux | Wave 23 |
| refapps/swiftui | SwiftUI (iOS and macOS targets) | iOS, macOS | Wave 24 |
| refapps/winui | WinUI 3 | Windows | Wave 25 |

## Rules for a reference app

- One screen per Gallery screen, its rows in the Gallery's order, each widget's node carrying the Gallery's id where
  the platform's tree reports it (Compose: `testTag` with `testTagsAsResourceId`, which uiautomator reads as the
  resource id; SwiftUI: `accessibilityIdentifier`; WinUI: `AutomationProperties.AutomationId`; GTK: the widget
  name).
- The toolkit's stock widgets and default theme: the look is what we measure against.
- Light and dark from a launch argument (`am start --es appearance dark` for Compose).
- A row of `REFAPPS` in [presets-checks.py](../scripts/presets-checks.py) says on which backend it runs, how the
  backend finds it and its launch arguments; [presets-checks.sh](../scripts/presets-checks.sh) builds and installs
  it.

## Compose

Built by `scripts/presets-checks.sh … android --ref compose` in `target/refapps/compose/` with cargo-parallax's
Gradle wrapper ([crates/cli/templates/android/gradle/wrapper](../crates/cli/templates/android/gradle/wrapper/)), AGP
9.3.1, Kotlin 2.5 and the Compose BOM 2026.05.01 (compileSdk 36; newer BOMs need 37.1). Gradle runs with four
workers and 2 GB and is stopped after the build.
