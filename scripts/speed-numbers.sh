#!/usr/bin/env bash
# The speed numbers (docs/speed.md): examples/widgets' speed screen (`--speed 50000`), built for release and run twice
# on one target. Prints a Markdown table, writes it and the JSON to target/speed-numbers/<target>.{md,json}, and warns
# about a slip past a measure's margin against scripts/speed-baseline.json. The work is in speed-numbers.py.
#
# Usage: scripts/speed-numbers.sh <linux|web|android|ios|macos> [--device <serial|udid>] [--machine <name>]
#                                 [--save-baseline]
exec python3 -I "$(dirname "$0")/speed-numbers.py" "$@"
