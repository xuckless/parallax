#!/usr/bin/env python3
"""The speed numbers (docs/speed.md); run it through scripts/speed-numbers.sh.

The app is examples/widgets with `--speed <rows>` (src/speed.rs), which prints `speed: <event> key=value …` lines. This
script builds it for release, starts it, times the lines, reads its memory from outside and stops what it started.
A new target is a TARGETS row, a new measure a MEASURES row.
"""

import argparse
import contextlib
import gzip
import json
import os
import queue
import re
import secrets
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
APP = REPO / "examples/widgets"
PACKAGE = "widgets"
APP_ID = "io.github.xuckless.parallax.widgets"
ACTIVITY = "io.github.xuckless.parallax.ParallaxActivity"
OUT = REPO / "target/speed-numbers"
BASELINE = REPO / "scripts/speed-baseline.json"
ROWS = 50_000
RUNS = 2
RUN_SECONDS = 240
BUILD_SECONDS = 3600
# The release profile a new app gets (crates/cli/templates/app/Cargo.toml.tmpl); the workspace sets none.
RELEASE_PROFILE = {
    "CARGO_PROFILE_RELEASE_LTO": "fat",
    "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "1",
    "CARGO_PROFILE_RELEASE_STRIP": "symbols",
}

# (key, label, unit, margin): a run slips when it is more than margin over the baseline; less is better for all.
# Margins (docs/speed.md): timings move with a shared runner's CPU, memory with the allocator and driver, size only
# with the code and its dependencies.
MEASURES = (
    ("first_frame_ms", "Launch to first frame", "ms", 0.25),
    ("frame_p50_ms", "Scroll: frame interval, p50", "ms", 0.25),
    ("frame_p95_ms", "Scroll: frame interval, p95", "ms", 0.25),
    ("frame_p99_ms", "Scroll: frame interval, p99", "ms", 0.25),
    ("work_p50_ms", "Scroll: app work per frame, p50", "ms", 0.25),
    ("work_p95_ms", "Scroll: app work per frame, p95", "ms", 0.25),
    ("memory_rest_mb", "Memory at rest", "MB", 0.10),
    ("memory_scrolled_mb", "Memory after the scroll", "MB", 0.10),
    ("size_mb", "App size", "MB", 0.05),
    ("size_gzip_mb", "App size, each file gzipped", "MB", 0.05),
)
KEYS = {key for key, *_ in MEASURES}
EVENT = re.compile(r"\bspeed: (launch|first_frame|rest|scrolled|settled)\b(.*)")
# The events at which the app holds still, and the measure read then.
MEMORY_AT = {"rest": "memory_rest_mb", "settled": "memory_scrolled_mb"}


class SpeedError(Exception):
    pass


def run(command, cwd=APP):
    """Runs `command` to its end; returns its standard output, which is also shown."""
    done = subprocess.run(
        [str(part) for part in command], cwd=cwd, stdout=subprocess.PIPE, text=True, errors="replace",
        timeout=BUILD_SECONDS, check=False,
    )
    sys.stderr.write(done.stdout)
    if done.returncode:
        raise SpeedError(f"{command[0]} failed with status {done.returncode}: {' '.join(map(str, command))}")
    return done.stdout


@contextlib.contextmanager
def started(command, name, cwd=APP):
    """A process of ours, in its own group, which is stopped as a whole on the way out. Yields it and its lines."""
    process = subprocess.Popen(
        [str(part) for part in command], cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        errors="replace", start_new_session=True,
    )
    lines = queue.Queue()
    log = OUT / f"{name}.log"

    def drain():
        with log.open("w") as out:
            for line in process.stdout:
                out.write(line)
                out.flush()
                lines.put(line)
        lines.put(None)

    threading.Thread(target=drain, daemon=True).start()

    def follow(seconds=RUN_SECONDS):
        deadline = time.monotonic() + seconds
        while True:
            try:
                line = lines.get(timeout=max(0.0, deadline - time.monotonic()))
            except queue.Empty:
                raise SpeedError(f"{name}: the line waited for did not come within {seconds} s ({log})") from None
            if line is None:
                raise SpeedError(f"{name}: ended before the line waited for ({log})")
            yield line

    try:
        yield process, follow
    finally:
        for how in (signal.SIGTERM, signal.SIGKILL):
            with contextlib.suppress(ProcessLookupError):
                os.killpg(process.pid, how)
            with contextlib.suppress(subprocess.TimeoutExpired):
                process.wait(timeout=5)


def processes():
    """(pid, parent, resident KiB, command line) of every process."""
    table = subprocess.check_output(["ps", "-A", "-ww", "-o", "pid=,ppid=,rss=,command="], text=True, errors="replace")
    for line in table.splitlines():
        pid, parent, rss, *command = line.split(None, 3)
        yield int(pid), int(parent), int(rss), "".join(command)


def resident_mb(pid):
    for other, _, rss, _ in processes():
        if other == pid:
            return rss * 1024 / 1e6
    raise SpeedError(f"process {pid} is gone")


def renderer_mb(browser):
    """The resident memory of the browser's page renderers: the processes under `browser` that say they are one."""
    table = list(processes())
    under = {browser}
    while True:
        more = {pid for pid, parent, _, _ in table if parent in under} - under
        if not more:
            break
        under |= more
    rss = sum(rss for pid, _, rss, command in table if pid in under and "--type=renderer" in command)
    if not rss:
        raise SpeedError("no renderer process under the browser")
    return rss * 1024 / 1e6


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def target_dir():
    metadata = run(["cargo", "metadata", "--format-version", "1", "--no-deps"])
    return Path(json.loads(metadata)["target_directory"])


def sizes(path):
    files = [path] if path.is_file() else [f for f in path.rglob("*") if f.is_file() and not f.is_symlink()]
    if not files:
        raise SpeedError(f"nothing built at {path}")
    return {
        "size_mb": sum(f.stat().st_size for f in files) / 1e6,
        "size_gzip_mb": sum(len(gzip.compress(f.read_bytes(), 9)) for f in files) / 1e6,
    }


def binary(executable):
    """A desktop run: the built binary itself, so no build tool is in the launch time."""

    @contextlib.contextmanager
    def launch(name):
        t0 = time.time() * 1000
        with started([executable, "--speed", ROWS], name) as (process, follow):
            yield t0, follow(), lambda: resident_mb(process.pid)

    return launch


@contextlib.contextmanager
def linux(_args):
    # main() built it before entering the Shell, so no build (or sccache server) starts inside the session.
    executable = target_dir() / "release" / PACKAGE
    yield executable, binary(executable)


@contextlib.contextmanager
def macos(_args):
    run(["cargo", "parallax", "build", "macos", "--release"])
    app = target_dir() / "parallax/macos/Widgets.app"
    yield app, binary(app / "Contents/MacOS" / PACKAGE)


@contextlib.contextmanager
def web(_args):
    run(["cargo", "parallax", "build", "web", "--release"])
    dist = target_dir() / "parallax/web" / PACKAGE
    port = free_port()
    url = f"http://127.0.0.1:{port}/"
    with started(["cargo", "parallax", "run", "web", "--release", "--port", port], "web-server") as (_, served):
        next(line for line in served(BUILD_SECONDS) if url in line)

        @contextlib.contextmanager
        def launch(name):
            debug = free_port()
            profile = tempfile.mkdtemp(prefix="chrome-", dir=OUT)
            browser = [
                REPO / "scripts/chrome.sh", f"--remote-debugging-port={debug}", f"--user-data-dir={profile}",
                "--window-size=420,720", "about:blank",
            ]
            try:
                with started(browser, f"{name}-browser") as (chrome, _):
                    deadline = time.monotonic() + 30
                    while True:
                        try:
                            urllib.request.urlopen(f"http://127.0.0.1:{debug}/json/version", timeout=1).close()
                            break
                        except OSError:
                            if time.monotonic() > deadline:
                                raise SpeedError("the browser did not open its debugging port") from None
                            time.sleep(0.2)
                    page = ["node", REPO / "scripts/speed-web.mjs", f"{url}?speed={ROWS}", debug]
                    with started(page, name) as (_, follow):
                        yield None, follow(), lambda: renderer_mb(chrome.pid)
            finally:
                shutil.rmtree(profile, ignore_errors=True)

        yield dist, launch


@contextlib.contextmanager
def upload_key():
    """A release APK must be signed: a throwaway key (scripts/throwaway-upload-key.sh) unless the app names one, with
    parallax.toml put back afterwards."""
    manifest = APP / "parallax.toml"
    original = manifest.read_text()
    if "[android.release]" in original:
        yield
        return
    keystore = OUT / "upload.jks"
    keystore.unlink(missing_ok=True)
    os.environ["PARALLAX_KEYSTORE_PASSWORD"] = secrets.token_hex(16)
    try:
        run([REPO / "scripts/throwaway-upload-key.sh", keystore, manifest])
        yield
    finally:
        manifest.write_text(original)
        keystore.unlink(missing_ok=True)
        del os.environ["PARALLAX_KEYSTORE_PASSWORD"]


@contextlib.contextmanager
def android(args):
    home = os.environ.get("ANDROID_HOME")
    if not home:
        raise SpeedError("set ANDROID_HOME to the Android SDK")
    adb = [f"{home}/platform-tools/adb", *(["-s", args.device] if args.device else [])]
    with upload_key():
        built = run(["cargo", "parallax", "build", "android", "--release", "--apk"])
    apk = re.search(r"^cargo parallax: built (.+)$", built, re.MULTILINE)
    if not apk:
        raise SpeedError("cargo parallax named no APK")
    apk = Path(apk[1])
    # Fails over an install signed with another key; uninstalling it is the device owner's call.
    run([*adb, "install", "-r", apk])

    def logcat():
        # Logcat is polled, never streamed (android-smoke.sh says why).
        seen = set()
        deadline = time.monotonic() + RUN_SECONDS
        while time.monotonic() < deadline:
            for line in subprocess.check_output([*adb, "logcat", "-d"], text=True, errors="replace").splitlines():
                if EVENT.search(line) and line not in seen:
                    seen.add(line)
                    yield line
            time.sleep(0.5)
        raise SpeedError(f"android: no `speed: settled` in logcat within {RUN_SECONDS} s")

    def pss_mb():
        table = subprocess.check_output([*adb, "shell", "dumpsys", "meminfo", APP_ID], text=True, errors="replace")
        total = re.search(r"TOTAL(?: PSS:)?\s+(\d+)", table)
        if not total:
            raise SpeedError("dumpsys meminfo gave no TOTAL")
        return int(total[1]) * 1024 / 1e6

    @contextlib.contextmanager
    def launch(_name):
        run([*adb, "shell", "am", "force-stop", APP_ID])
        run([*adb, "logcat", "-c"])
        try:
            # The device's clock on both ends: its `date` right before the start, the app's own at its first frame.
            out = run([*adb, "shell", f"date +%s%N; am start -n {APP_ID}/{ACTIVITY} --es speed {ROWS}"])
            yield int(out.split()[0]) / 1e6, logcat(), pss_mb
        finally:
            run([*adb, "shell", "am", "force-stop", APP_ID])

    yield apk, launch


@contextlib.contextmanager
def ios(args):
    """A simulator only: a device's memory and launch time are not reachable from here."""
    if not args.device:
        raise SpeedError("ios needs --device <udid> of a booted simulator")
    # There is no `build ios` for simulators: `run` builds and installs, and is stopped once it launches.
    command = ["cargo", "parallax", "run", "ios", "--release", "--simulator", args.device]
    with started(command, "ios-build") as (_, follow):
        next(line for line in follow(BUILD_SECONDS) if "cargo parallax: launching" in line)
    app = target_dir() / "parallax/ios" / PACKAGE / "build/Release-iphonesimulator/Runner.app"
    simctl = ["xcrun", "simctl"]

    @contextlib.contextmanager
    def launch(name):
        subprocess.run([*simctl, "terminate", args.device, APP_ID], capture_output=True, check=False)
        pid = []

        def read(lines):
            for line in lines:
                # `simctl launch` first prints `<bundle id>: <pid>`; a simulator's process is the host's.
                found = re.match(rf"{re.escape(APP_ID)}: (\d+)", line)
                if found:
                    pid.append(int(found[1]))
                yield line

        t0 = time.time() * 1000
        command = [*simctl, "launch", "--console-pty", args.device, APP_ID, "--speed", ROWS]
        try:
            with started(command, name) as (_, follow):
                yield t0, read(follow()), lambda: resident_mb(pid[0])
        finally:
            subprocess.run([*simctl, "terminate", args.device, APP_ID], capture_output=True, check=False)

    yield app, launch


# Target → (how it is built and launched, the command it runs inside). Linux runs in a private headless GNOME Shell.
TARGETS = {
    "linux": (linux, [REPO / "scripts/linux-run-check.sh", "--exec"]),
    "web": (web, []),
    "android": (android, []),
    "ios": (ios, []),
    "macos": (macos, []),
}


def measure(t0, lines, memory):
    """One run's values from the app's lines; ends at `speed: settled`."""
    values = {}
    for line in lines:
        found = EVENT.search(line)
        if not found:
            continue
        event, fields = found[1], dict(re.findall(r"(\w+)=([\d.]+)", found[2]))
        if event == "launch":
            t0 = float(fields["unix_ms"])
        if event == "first_frame":
            values["first_frame_ms"] = float(fields["unix_ms"]) - t0
        if event == "scrolled" and float(fields["px"]) <= 0:
            raise SpeedError("the list did not scroll")
        values.update({key: float(value) for key, value in fields.items() if key in KEYS})
        if event in MEMORY_AT:
            values[MEMORY_AT[event]] = memory()
        if event == "settled":
            missing = KEYS - values.keys() - {"size_mb", "size_gzip_mb"}
            if missing:
                raise SpeedError(f"a run without {', '.join(sorted(missing))}")
            return values
    raise SpeedError("the lines ended before `speed: settled`")


def report(args, runs, size):
    """Writes the JSON and the table, and warns about each slip against the baseline."""
    mean = {key: sum(values[key] for values in runs) / len(runs) for key in runs[0]} | size
    name = f"{args.target}@{args.machine}"
    baselines = json.loads(BASELINE.read_text())
    baseline = baselines.get(name, {})
    table = [
        f"Speed numbers, {name}, {ROWS} rows",
        "",
        "| Measure | " + " | ".join(f"Run {n + 1}" for n in range(len(runs))) + " | Baseline |",
        "|---" * (len(runs) + 2) + "|",
    ]
    slips = []
    for key, label, unit, margin in MEASURES:
        cells = [f"{(size | values)[key]:.2f} {unit}" for values in runs]
        was = baseline.get(key)
        cells.append("none" if was is None else f"{was:.2f} {unit}")
        table.append(f"| {label} | " + " | ".join(cells) + " |")
        if was is not None and mean[key] > was * (1 + margin):
            slips.append(f"{name}: {label}: {mean[key]:.2f} {unit}, over {was:.2f} {unit} by more than {margin:.0%}")
    text = "\n".join(table) + "\n"
    (OUT / f"{args.target}.md").write_text(text)
    result = {"target": args.target, "machine": args.machine, "rows": ROWS, "runs": runs, "size": size, "mean": mean}
    (OUT / f"{args.target}.json").write_text(json.dumps(result, indent=2) + "\n")
    print(text)
    if not baseline:
        print(f"speed-numbers: no baseline for {name} in {BASELINE.name}; nothing to compare")
    # GitHub Actions shows these as annotations; elsewhere they are plain lines.
    for slip in slips:
        print(f"::warning title=Speed slip::{slip}")
    if args.save_baseline:
        baselines[name] = {key: round(value, 3) for key, value in mean.items()}
        BASELINE.write_text(json.dumps(baselines, indent=2, sort_keys=True) + "\n")


def main():
    parser = argparse.ArgumentParser(description="The speed numbers (docs/speed.md).")
    parser.add_argument("target", choices=TARGETS)
    parser.add_argument("--device", help="android serial, or the ios simulator's udid")
    parser.add_argument("--machine", default="local", help="the baseline row is <target>@<machine>")
    parser.add_argument("--save-baseline", action="store_true", help="record this run's means as the baseline")
    parser.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    os.environ.update(RELEASE_PROFILE)
    # The app's `info` lines are the measurements.
    os.environ.pop("RUST_LOG", None)
    prepare, inside = TARGETS[args.target]
    if inside and not args.inside:
        run(["cargo", "parallax", "build", args.target, "--release"])
        command = [*inside, sys.executable, "-I", __file__, *sys.argv[1:], "--inside"]
        return subprocess.run([str(part) for part in command], check=False).returncode
    with prepare(args) as (artifact, launch):
        size = sizes(artifact)
        runs = []
        for number in range(RUNS):
            with launch(f"{args.target}-run{number + 1}") as (t0, lines, memory):
                runs.append(measure(t0, lines, memory))
    report(args, runs, size)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (SpeedError, OSError, subprocess.SubprocessError) as error:
        print(f"speed-numbers: {error}", file=sys.stderr)
        sys.exit(1)
