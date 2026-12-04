#!/usr/bin/env bash
# Gate 10's screenshot checks (docs/presets-checks.md).
#
# Usage: scripts/presets-checks.sh host [--bless]
#          examples/widgets' Gallery rendered headless in every look and appearance against its committed goldens
#          (src/goldens.rs, level 2); --bless copies the renders over the goldens after a change meant to alter them.
#        scripts/presets-checks.sh [--device <id>] [--port <base>] [--browser chromium] <target> [option…]
#          the Gallery on a target (wayland, android, web: widgets-checks.sh sets each up), shot by
#          examples/widgets/a11y/gallery.json's rows and measured per widget crop (presets-checks.py, level 3).
#          Options: --runs N (noise floor: N shots of each app), --ref compose|swiftui|winui|gtk (also the reference app, refapps/;
#          Android), --look <name>, --appearance light|dark.
# Needs: what widgets-checks.sh needs for the target; --ref compose: ANDROID_HOME and Java 17+ (Gradle's wrapper
#        from crates/cli/templates/android). Output: target/widgets-checks/<target>/presets/ (numbers in
#        report-<appearance>.json; the shots stay there, never committed).
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo"
cargo build --quiet -p shot-diff

if [[ ${1:-} == host ]]; then
  # A crash before the renders must not bless an earlier run's files: start from none, and bless only what this run wrote.
  rm -rf target/presets-checks/goldens
  cargo test --quiet -p widgets --lib goldens -- --ignored ||
    { [[ ${2:-} == --bless ]] || exit 1; }
  if [[ ${2:-} == --bless ]]; then
    compgen -G 'target/presets-checks/goldens/*.png' >/dev/null || { echo "presets-checks: nothing was rendered" >&2; exit 1; }
    mkdir -p examples/widgets/goldens
    cp target/presets-checks/goldens/*.png examples/widgets/goldens/
    echo "presets-checks: blessed $(ls target/presets-checks/goldens/*.png | wc -l) goldens"
  fi
  exit 0
fi

# Leading flags go to widgets-checks.sh; after the target, the options go to presets-checks.py.
flags=()
while [[ ${1:-} == --* ]]; do flags+=("$1" "${2:?$1 takes a value}"); shift 2; done
target=${1:?usage: scripts/presets-checks.sh host [--bless] | [flags] <target> [--runs N] [--ref compose|swiftui|winui|gtk]}
shift
options=("$@")

# The reference app named by --ref (refapps/, docs/refapps.md), built for the target; presets-checks.py finds it
# through REFAPP_BIN (a binary it starts) or the app id it installs under. To add one: a case here, a REFAPPS row there.
ref=''
for ((i = 0; i < ${#options[@]}; i++)); do [[ ${options[i]} != --ref ]] || ref=${options[i + 1]:-}; done
case $ref in
  swiftui)
    # Xcode builds one project for the iOS simulator and for macOS (refapps/swiftui); needs a Mac.
    case $target in
      ios)
        simulator=${device:-}
        for ((i = 0; i < ${#flags[@]}; i += 2)); do [[ ${flags[i]} != --device ]] || simulator=${flags[i + 1]}; done
        udid=${simulator:?--device <simulator udid> is needed to install the SwiftUI app}
        xcodebuild -project refapps/swiftui/Gallery.xcodeproj -scheme Gallery -sdk iphonesimulator \
          -destination "generic/platform=iOS Simulator" -derivedDataPath "$repo/target/refapps/swiftui-ios" \
          CODE_SIGNING_ALLOWED=NO build -quiet
        xcrun simctl boot "$udid" 2>/dev/null || true
        xcrun simctl bootstatus "$udid" >/dev/null
        xcrun simctl install "$udid" "$repo/target/refapps/swiftui-ios/Build/Products/Debug-iphonesimulator/Gallery.app"
        ;;
      macos)
        xcodebuild -project refapps/swiftui/Gallery.xcodeproj -scheme Gallery -sdk macosx \
          -destination "generic/platform=macOS" -derivedDataPath "$repo/target/refapps/swiftui-macos" \
          CODE_SIGNING_ALLOWED=NO build -quiet
        export REFAPP_BIN=$repo/target/refapps/swiftui-macos/Build/Products/Debug/Gallery.app/Contents/MacOS/Gallery
        ;;
      *) echo "presets-checks: --ref swiftui runs on ios or macos, not $target" >&2; exit 2 ;;
    esac
    ;;
  winui)
    # dotnet builds the unpackaged WinUI 3 app (refapps/winui); Windows only (Git Bash).
    dotnet build refapps/winui/Gallery.csproj -c Release -p:Platform=x64 -o "$repo/target/refapps/winui" -v quiet
    export REFAPP_BIN=$(cygpath -w "$repo/target/refapps/winui/Gallery.exe")
    ;;
  gtk)
    # cargo builds the GTK 4 + libadwaita app (refapps/gtk, its own workspace: needs GTK 4.20 and libadwaita 1.9 dev files, as in its Containerfile).
    cargo build --quiet --manifest-path refapps/gtk/Cargo.toml --target-dir "$repo/target/refapps/gtk"
    export REFAPP_BIN=$repo/target/refapps/gtk/debug/refapp-gtk
    ;;
esac

# The Compose reference app (refapps/compose), built where Gradle may write and installed on the emulator.
if [[ $ref == compose ]]; then
  build=$repo/target/refapps/compose
  rm -rf "$build" && mkdir -p "$build/gradle/wrapper"
  cp -r refapps/compose/. "$build/"
  cp crates/cli/templates/android/gradle/wrapper/gradle-wrapper.{jar,properties} "$build/gradle/wrapper/"
  gradle() {
    java -cp "$build/gradle/wrapper/gradle-wrapper.jar" org.gradle.wrapper.GradleWrapperMain -p "$build" \
      -Dorg.gradle.workers.max=4 -Dorg.gradle.jvmargs=-Xmx2g "$@"
  }
  trap 'gradle --stop >/dev/null 2>&1 || true' EXIT
  gradle --quiet assembleDebug
  gradle --stop >/dev/null 2>&1 || true
  # shellcheck source=adb-helpers.sh
  source "$repo/scripts/adb-helpers.sh"
  serial=${ANDROID_SERIAL:-}
  for ((i = 0; i < ${#flags[@]}; i += 2)); do [[ ${flags[i]} != --device ]] || serial=${flags[i + 1]}; done
  [[ -n ${serial:-} ]] || serial=$(only_device presets-checks ANDROID_SERIAL)
  "$adb" -s "$serial" install -r "$build/build/outputs/apk/debug/parallax-refapp-compose-debug.apk" >/dev/null
fi

exec "$repo/scripts/widgets-checks.sh" --driver presets "${flags[@]}" "$target" "${options[@]}"
