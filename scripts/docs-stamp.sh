#!/usr/bin/env bash
# Stamps every doc's footer (AGENTS.md, Docs). Usage: scripts/docs-stamp.sh <version> [YYYY-MM-DD]
#   <version>  the release, "0.6.2" or "0.6": footers say "Parallax 0.6.x"
# A doc that already has the footer gets the new version (its date stays: a change to the doc sets the date);
# a doc without one gets the footer dated today (or the given date). Covers docs/**/*.md, guide/*.md (the website's pages) and skills/parallax/SKILL.md
# (the notes SKILL.md links to carry no footer: agents load them, so every line counts).
set -euo pipefail
cd "$(dirname "$0")/.."

line="${1:?usage: docs-stamp.sh <version> [YYYY-MM-DD]}"
line="${line%.*}"; [[ "$1" == *.*.* ]] || line="$1"
date="${2:-$(date +%F)}"
issues="https://github.com/xuckless/parallax/issues"

git ls-files 'docs/*.md' 'guide/*.md' skills/parallax/SKILL.md | while read -r f; do
  if grep -q '^\*Last updated: ' "$f"; then
    sed -i -E "s/^(\*Last updated: [0-9-]+ · Audited for Parallax )[0-9.]+x\*/\1${line}.x*/" "$f"
  else
    printf '\n---\n*Last updated: %s · Audited for Parallax %s.x*\n*If you notice any outdated details or inconsistencies, please [raise an issue](%s).*\n' \
      "$date" "$line" "$issues" >> "$f"
  fi
done
