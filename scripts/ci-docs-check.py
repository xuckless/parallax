#!/usr/bin/env python3
"""The docs checks, run by hand (docs/ci-local.md): every relative link in the repo's own Markdown resolves (file and
#anchor), every doc in docs/ is listed in docs/README.md, and every doc, rule file and skill note stays lean (docs/rules/writing-docs.md).

Usage: scripts/ci-docs-check.py          check the working tree; prints each problem, exits 1 on any
       scripts/ci-docs-check.py --test   run the slug and link-parsing rows below
Reads the files git tracks or would add (`git ls-files`, ignored ones left out), so build/ and target/ never count.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Pristine copies of other projects, and templates written into other repositories (`cargo parallax new`): their
# links point into those repositories. Add a prefix for a new copy or template.
FOREIGN = ("upstream/", "third_party/accesskit/upstream/", "crates/cli/templates/")
# Files that stay short, (path pattern, most lines): docs/rules/writing-docs.md says aim under 80 and split before it
# grows past. Agents load AGENTS.md and SKILL.md whole, so those two hold only links and what every task needs. The
# first row that matches counts; add a row for another kind.
LEAN = [
    (r"docs/README\.md", None),
    (r"AGENTS\.md", 80),
    (r"skills/parallax/SKILL\.md", 100),
    (r"skills/parallax/.+\.md", 80),
    (r"docs/(rules/)?[^/]+\.md", 80),
]
# The footer docs-stamp.sh adds (a blank line, a rule, two lines) is not content.
FOOTER_LINES = 4
# guide/*.md (the user guide): lines outside code blocks. A page tells its story and shows its code (guide/README.md).
GUIDE_LEAN_LINES = 80

LINK = re.compile(r"(?<!!)\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
FENCE = re.compile(r"^\s*(```|~~~)")
CODE_SPAN = re.compile(r"`[^`]*`")


def slug(heading):
    """GitHub's anchor for a heading: lower case, punctuation dropped, spaces to hyphens."""
    text = re.sub(r"[`*]|\[([^\]]*)\]\([^)]*\)", r"\1", heading.strip()).lower()
    return re.sub(r"[^\w\- ]", "", text).replace(" ", "-")


def prose(text, blank_code=True):
    """The lines outside fenced code blocks, code spans blanked unless blank_code is False (headings keep theirs)."""
    inside = False
    for line in text.splitlines():
        if FENCE.match(line):
            inside = not inside
            continue
        if not inside:
            yield CODE_SPAN.sub("", line) if blank_code else line


def guide_lines(text):
    """Lines of a guide page that are not inside a code block."""
    return sum(1 for _ in prose(text))


def anchors(text):
    seen, out = {}, set()
    for line in prose(text, blank_code=False):
        if m := re.match(r"#{1,6}\s+(.*?)\s*#*\s*$", line):
            base = slug(m.group(1))
            n = seen.get(base, 0)
            seen[base] = n + 1
            out.add(base if n == 0 else f"{base}-{n}")
    return out


def links(text):
    for line in prose(text):
        yield from LINK.findall(line)


def lean_limit(path):
    return next((most for pattern, most in LEAN if re.fullmatch(pattern, path)), None)


def check(tracked):
    problems = []
    markdown = [p for p in tracked if p.endswith(".md") and not p.startswith(FOREIGN)]
    anchor_cache = {}
    for path in markdown:
        text = (ROOT / path).read_text(encoding="utf-8")
        for target in links(text):
            if re.match(r"^[a-z][a-z0-9+.-]*:", target):
                continue  # http(s), mailto: other sites are not checked
            file_part, _, anchor = target.partition("#")
            dest = (ROOT / path).parent / file_part if file_part else ROOT / path
            dest = dest.resolve()
            if not dest.exists():
                problems.append(f"{path}: broken link {target}")
                continue
            if anchor and dest.suffix == ".md":
                if dest not in anchor_cache:
                    anchor_cache[dest] = anchors(dest.read_text(encoding="utf-8"))
                if anchor not in anchor_cache[dest]:
                    problems.append(f"{path}: no heading #{anchor} in {dest.relative_to(ROOT)}")
    index = (ROOT / "docs/README.md").read_text(encoding="utf-8")
    listed = {(ROOT / "docs" / t.partition("#")[0]).resolve() for t in links(index)}
    for path in markdown:
        most = lean_limit(path)
        if most is None:
            continue
        if path.startswith("docs/") and (ROOT / path).resolve() not in listed:
            problems.append(f"{path}: not listed in docs/README.md")
        text = (ROOT / path).read_text(encoding="utf-8")
        lines = len(text.splitlines()) - (FOOTER_LINES if "\n*Last updated: " in text else 0)
        if lines > most:
            problems.append(f"{path}: {lines} lines, over {most}: split it (docs/rules/writing-docs.md)")
    for path in markdown:
        if re.fullmatch(r"guide/[^/]+\.md", path):
            text = (ROOT / path).read_text(encoding="utf-8")
            lines = guide_lines(text) - (FOOTER_LINES if "\n*Last updated: " in text else 0)
            if lines > GUIDE_LEAN_LINES:
                problems.append(f"{path}: {lines} lines outside code blocks, over {GUIDE_LEAN_LINES}: split it")
    return problems


# (name, input, expected): the slug rule and the link parser. Add a row for each case GitHub renders differently.
TESTS = [
    ("plain heading", lambda: slug("In CI"), "in-ci"),
    ("punctuation dropped", lambda: slug("Linux (Weston, headless)"), "linux-weston-headless"),
    ("code span kept as text", lambda: slug("`run android`"), "run-android"),
    ("hyphens and underscores kept", lambda: slug("cargo-parallax new_plugin"), "cargo-parallax-new_plugin"),
    ("link text only", lambda: slug("See [ci.md](ci.md)"), "see-cimd"),
    ("repeated headings numbered", lambda: sorted(anchors("# Tests\n## Tests\n")), ["tests", "tests-1"]),
    ("code span in a heading", lambda: sorted(anchors("## parallax.toml `[ios]`")), ["parallaxtoml-ios"]),
    ("fenced code is not a heading", lambda: sorted(anchors("```\n# not\n```\n# yes\n")), ["yes"]),
    ("links found", lambda: list(links("[a](b.md) and [c](d.md#e)")), ["b.md", "d.md#e"]),
    ("images skipped", lambda: list(links("![logo](x.png)")), []),
    ("code spans skipped", lambda: list(links("`[a](b.md)`")), []),
    ("demo block not counted", lambda: guide_lines("a\n```rust demo=x\nb\nc\n```\nd\n"), 2),
    ("titles stripped", lambda: list(links('[a](b.md "title")')), ["b.md"]),
]


def main():
    if sys.argv[1:] == ["--test"]:
        failed = [(name, got, want) for name, run, want in TESTS if (got := run()) != want]
        for name, got, want in failed:
            print(f"FAIL {name}: got {got!r}, want {want!r}")
        print(f"{len(TESTS) - len(failed)}/{len(TESTS)} rows pass")
        return 1 if failed else 0
    tracked = subprocess.run(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
    problems = check(tracked)
    for problem in problems:
        print(problem)
    print(f"ci-docs-check: {len(problems)} problem(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
