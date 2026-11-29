# Desktop accessibility checks: AT-SPI, UI Automation and AX dumps

[a11y-checks.sh](../scripts/a11y-checks.sh) runs an example, reads its accessibility tree through the API a screen
reader uses, compares it with an expected table, performs actions through the same API and compares again. What
the checks found and fixed: [desktop-a11y.md](desktop-a11y.md).

```sh
scripts/a11y-checks.sh wayland                 # every row of `checks`; also x11, windows, macos
scripts/a11y-checks.sh x11 upstream-a11y-focus # one check
scripts/a11y-checks.sh --record wayland        # rewrite the tables from what the platform shows; review the diff
```

## The pieces

| Piece | Does |
|---|---|
| [a11y-checks.sh](../scripts/a11y-checks.sh) | the `checks` table (name, example, platforms, steps), one set of functions per platform, the compare loop |
| [a11y-atspi.py](../scripts/a11y-atspi.py) | Linux: dump and `do` through pyatspi (what Orca uses) |
| [a11y-uia.ps1](../scripts/a11y-uia.ps1) | Windows: dump and `do` through `System.Windows.Automation` (Windows PowerShell 5.1) |
| [a11y-ax.swift](../scripts/a11y-ax.swift) | macOS: dump and `do` through `AXUIElement` (what VoiceOver uses) |
| [a11y-upstream-example.sh](../scripts/a11y-upstream-example.sh) | builds upstream's [examples/a11y.rs](../upstream/gpui-pre/examples/a11y.rs) unchanged, as a scratch crate on the fork crates |
| [a11y-expected/](../scripts/a11y-expected/) | the tables, one directory per API (`atspi`, `uia`, `ax`), one file per `expect` step |

A step is `expect,<table>` (the dump must equal the table within 10 s) or `do,<node name>,<verb>`; verbs are each
tool's table (`click`, `focus`, `scroll-into-view`, `set-value=N`, and `increment` / `decrement` on macOS). Every
dump line is `role "name" [states] {actions} value=… @ x,y wxh`; the comparison drops the bounds after ` @ ` (fonts
move them between machines), and a node whose bounds are empty or leave its window gets `BAD-BOUNDS`, which fails it.
To add a check: a row in `checks`, then `--record` its tables and read them against the example.

## Running it

- **Wayland, X11:** Weston's headless backend from [record-traces.sh](../scripts/record-traces.sh) (its setup
  builds Weston and hello; X11 runs on its Xwayland), inside `dbus-run-session` with a private runtime directory. The
  script starts `at-spi-bus-launcher --a11y=1` (which sets `org.a11y.Status.IsEnabled`, so `accesskit_unix`
  activates) and `at-spi2-registryd` itself: Fedora starts them through systemd, which a private session lacks.
  Needs at-spi2-core and pyatspi (Ubuntu: `at-spi2-core python3-pyatspi`). With Weston in a container,
  `WESTON_RUN` must name the user's runtime directory itself, since the script's is private:
  `WESTON_RUN="env XDG_RUNTIME_DIR=/run/user/$UID podman exec --user $UID <container>"`. Killing `podman exec`
  leaves Weston running in the container: restart the container after a run.
- **Windows:** Git Bash; [touch-inject](../crates/touch-inject/) launches and raises the app (its Windows pid,
  keyboard focus), PowerShell reads it.
- **macOS:** the terminal needs Accessibility access (System Settings → Privacy & Security → Accessibility), so it
  runs on the owner's Mac, not over ssh; `a11y-ax.swift` is compiled once into the target directory.
- Logs, the tools' stderr and each failed dump land in `target/a11y-checks/<platform>/` (CI uploads them).

CI: `linux-touch` runs `wayland` and `x11`, `windows-touch` runs `windows` ([ci.md](ci.md)).

## Limits

- **Windows dumps lack set position, set size and heading level:** `System.Windows.Automation` predates Windows 10
  1809's `PositionInSet`, `SizeOfSet` and `Level` and has no `AutomationProperty` for them. Reading them needs the
  COM client (`IUIAutomation`, e.g. a small Rust tool on the `windows` crate); until then 0080 rests on Linux's rows
  and `accesskit_windows`' code (`node.rs`, `position_in_set` / `size_of_set`).
- **No events yet:** live regions and focus events are not listened for; Lane A's live regions need it
  ([desktop-a11y.md](desktop-a11y.md#batch-2-and-the-other-lanes)).
