#!/usr/bin/env bash
# Compiles the native code a plain cargo build never sees (docs/inlay.md, docs/plugins.md), by adding plugins to an
# example and building that through cargo-parallax: the Kotlin or Swift of every inlay plugin and of parallax-passkeys
# goes into an example, on android and ios examples/native-islands, so the islands library and the host app that shows
# it compile too (docs/native-islands.md); on macos the inlay example. Then examples/inlay-wheel, an app with an inlay
# of its own (guide/make-an-inlay.md), which on android also gets every other plugin with Android sources. Nothing runs,
# so no device. CI's macos, ios and android jobs run it (docs/ci.md). Locally it puts back the files it changes.
#
# Usage: scripts/inlay-native-code-build.sh <android|ios|macos>
# Needs: cargo-parallax on PATH; for android ANDROID_HOME, the NDK and a JDK 17+, for ios and macos a Mac with Xcode.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
target=${1:-}
case $target in
  android | ios) example=examples/native-islands ;;
  macos) example=plugins/inlay/example ;;
  *) sed -n 's/^# Usage: /usage: /p' "$0" >&2; exit 2 ;;
esac
wheel=examples/inlay-wheel
cd "$repo"

kept=$(mktemp -d)
changed=(Cargo.lock "$example/Cargo.toml" "$example/parallax.toml" "$wheel/Cargo.toml" "$wheel/parallax.toml")
tar cf - "${changed[@]}" | tar xf - -C "$kept"
trap 'cp -R "$kept/." "$repo"; rm -rf "$kept"' EXIT

# add <app> <plugin manifest>...: the plugins become the app's dependencies.
add() {
  local app=$1 plugins= manifest name
  shift
  for manifest; do
    name=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -1)
    # One the app names already stays as it is.
    grep -q "^$name = " "$app/Cargo.toml" || plugins+="$name = { path = \"$repo/$(dirname "$manifest")\" }"$'\n'
  done
  printf '\n[target."cfg(all())".dependencies]\n%s' "$plugins" >> "$app/Cargo.toml"
}
inlays=(plugins/inlay-*/Cargo.toml plugins/passkeys/Cargo.toml)
add "$example" "${inlays[@]}"

case $target in
  android)
    # The rest go into an app, not the library: some name the app's Activity in their manifest XML.
    mapfile -t others < <(grep -l '^\[package\.metadata\.parallax\.android\]' plugins/*/Cargo.toml examples/plugin-hello/Cargo.toml |
      grep -vxF "$(printf '%s\n' "${inlays[@]}")")
    add "$wheel" "${others[@]}"
    # One ABI: the Kotlin is the same for all.
    for toml in "$example/parallax.toml" "$wheel/parallax.toml"; do
      printf '\n[android]\nabis = ["arm64-v8a"]\n' >> "$toml"
    done
    (cd "$example" && cargo parallax build android --native-islands-package)
    # The host app, by cargo-parallax's pinned Gradle (as scripts/java-test.sh).
    "${JAVA_HOME:+$JAVA_HOME/bin/}java" -cp crates/cli/templates/android/gradle/wrapper/gradle-wrapper.jar \
      org.gradle.wrapper.GradleWrapperMain --no-daemon --project-dir "$example/hosts/android" :app:assembleDebug ;;
  ios)
    (cd "$example" && cargo parallax build ios --native-islands-package)
    # The host app, whose build compiles the package's Swift; for this Mac's CPU, the only simulator slice there is.
    xcodebuild -project "$example/hosts/ios/Host.xcodeproj" -scheme Host -sdk iphonesimulator \
      -destination "generic/platform=iOS Simulator" -derivedDataPath target/native-islands-host-ios \
      ARCHS="$(uname -m)" CODE_SIGNING_ALLOWED=NO build -quiet ;;
  macos)
    (cd "$example" && cargo parallax build macos) ;;
esac
(cd "$wheel" && cargo parallax build "$target")
echo "inlay-native-code-build: ok: $target"
