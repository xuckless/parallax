#!/usr/bin/env bash
# Gate 10's screenshot checks (docs/presets-checks.md).
#
# Usage: scripts/presets-checks.sh host [--bless]
#          examples/widgets' Gallery rendered headless in every look and appearance against its committed goldens
#          (src/goldens.rs, level 2); --bless copies the renders over the goldens after a change meant to alter them.
#        scripts/presets-checks.sh [--device <id>] [--port <base>] [--browser chromium] <target> [option…]
#          the Gallery on a target (wayland, android, web: widgets-checks.sh sets each up), shot by
#          examples/widgets/a11y/gallery.json's rows and measured per widget crop (presets-checks.py, level 3).
#          Options: --runs N (noise floor: N shots of each app), --ref compose (also the reference app, refapps/;
#          Android), --look <name>, --appearance light|dark.
# Needs: what widgets-checks.sh needs for the target; --ref compose: ANDROID_HOME and Java 17+ (Gradle's wrapper
#        from crates/cli/templates/android). Output: target/widgets-checks/<target>/presets/ (numbers in
#        report-<appearance>.json; the shots stay there, never committed).
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo"
cargo build --quiet -p shot-diff

if [[ ${1:-} == host ]]; then
  cargo test --quiet -p widgets --lib goldens -- --ignored ||
    { [[ ${2:-} == --bless ]] || exit 1; }
  if [[ ${2:-} == --bless ]]; then
    mkdir -p examples/widgets/goldens
    cp target/presets-checks/goldens/*.png examples/widgets/goldens/
    echo "presets-checks: blessed $(ls target/presets-checks/goldens/*.png | wc -l) goldens"
  fi
  exit 0
fi

# Leading flags go to widgets-checks.sh; after the target, the options go to presets-checks.py.
flags=()
while [[ ${1:-} == --* ]]; do flags+=("$1" "${2:?$1 takes a value}"); shift 2; done
target=${1:?usage: scripts/presets-checks.sh host [--bless] | [flags] <target> [--runs N] [--ref compose]}
shift
options=("$@")

# The Compose reference app (refapps/compose), built where Gradle may write and installed on the emulator.
if [[ " ${options[*]} " == *" --ref compose "* ]]; then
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
