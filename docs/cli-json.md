# --json on doctor and build

Up: [cli.md](cli.md) · See also: [doctor](cli-doctor.md)

`cargo parallax doctor --json` and `cargo parallax build … --json` put one JSON object, on one line, on standard
output; everything meant for people, and every tool's own output, goes to standard error
([json.rs](../crates/cli/src/json.rs)). The exit code is the same as without the flag.

| Field | In | Holds |
|---|---|---|
| `schema` | both | `1`; raised only when a field is removed or changes meaning. New fields may appear without it |
| `command` | both | `"doctor"` or `"build"` |
| `ok` | both | whether the command succeeded |
| `error` | both | the failure's message, else `null` |
| `host` | doctor | `linux`, `macos` or `windows`; `null` if it failed before the table |
| `tools` | doctor | a row per tool: `tool`, `status` (`ok`, `optional`: missing but no target needs it, `fix`), `found` (what is there, or what is missing), `want`, `find`, `fix` (the command, else `null`) |
| `target` | build | `android`, `ios`, `web`, `macos`, `linux` or `windows`; `null` if the arguments did not parse |
| `profile` | build | `debug` or `release`; `null` with `target` |
| `artifacts` | build | absolute paths of what was made, empty on failure |

What `artifacts` names: Android the `.apk`, `.aab` or (`--native-islands-package`) repository; iOS the `.app` or Swift
package; the web the site's directory; macOS the `.app`, then the `.dmg` when one was packed; Linux and Windows the
app's binary (none for a package with no single bin).

```json
{"artifacts":["/src/app/target/debug/app"],"command":"build","error":null,"ok":true,"profile":"debug","schema":1,"target":"linux"}
```

---
*Last updated: 2026-12-26 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
