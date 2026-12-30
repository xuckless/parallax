# parallax-picked-files

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

Files and folders the person picks, and keeps. The app reads, writes and lists the originals, and opens them again
after a restart. For a one-off pick that only needs the bytes, `parallax-system`'s `pick_files` is enough.

```rust
use parallax_picked_files::{PickLocations, open_saved_access, pick_folder_to_keep};

let picked = pick_folder_to_keep(window, cx);
// Once it answers Some(folder):
let saved = folder.save_access(cx);          // keep saved.to_string()
let entries = folder.list(cx);
let note = folder.make_file("note.txt", cx); // then note.write(bytes, cx)
// After a restart:
let folder = open_saved_access(&saved_text.parse()?, window, cx);
```

Call everything on the main thread; the work runs off it. A `PickedLocation` keeps the OS's access open while any
clone of it lives. `delete` does not go to a trash.

## Per target

| Target | Picks with | A saved access is | A write |
|---|---|---|---|
| Linux, Windows | GPUI's dialogs ([os-dialogs.md](../../docs/os-dialogs.md)) | the path, checked when opened | a temporary file beside the target, renamed over it |
| macOS | NSOpenPanel (GPUI's dialog) | a security scoped bookmark | NSFileCoordinator and Foundation's atomic write |
| iPhone, iPad | UIDocumentPickerViewController, opening the originals | a bookmark | the same |
| Android | the storage access framework | a persisted URI permission | through DocumentsContract |
| Web | the File System Access API | a handle kept in IndexedDB | a writable stream |

A browser without the File System Access API picks files read only and answers `NotAvailable` to folders, writing and
saving access. In a browser, call `open_saved_access` from a click, or it may answer `NeedsPress`.

## What the app sets

| Target | |
|---|---|
| Linux | a FileChooser portal, or the dialogs answer `NotAvailable` |
| Windows, iPhone, Android | nothing |
| macOS, sandboxed | the entitlements below; an app without the sandbox needs none |

A sandboxed Mac app needs these. `cargo parallax` signs with them when `parallax.toml` names the file and a signing
identity ([cli-macos-signing.md](../../docs/cli-macos-signing.md)); an ad-hoc signature carries none.

```toml
[macos]
signing_identity = "Developer ID Application: Jane Doe (ABCDE12345)"
entitlements = "macos/app.entitlements"
```

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>com.apple.security.app-sandbox</key><true/>
    <key>com.apple.security.files.user-selected.read-write</key><true/>
    <key>com.apple.security.files.bookmarks.app-scope</key><true/>
</dict>
</plist>
```

## Limits

- A saved access belongs to the device and the app that made it.
- Apple: a bookmark follows a moved or renamed item. After `open_saved_access`, call `save_access` again and keep the
  new one, so a stale bookmark is renewed.
- Apple: a read waits while iCloud or another provider downloads the file.
- Linux, Windows: a saved path does not follow a moved item (`AccessGone`). A write keeps the permissions, not the
  owner, extended attributes, access lists or hard links. A file without write permission is not written.
- Flatpak: what the portal hands over is a path under `/run/user/<uid>/doc/`, which the document portal keeps across
  restarts; a saved access is that path. Where a folder takes no temporary file, the file itself is
  written, and a failure then may leave it half written.
- Android: a write empties the file first. A cloud provider's folder may list only partly while it loads. Forgetting an
  access ends every saved copy of it.
- Web: a picked item is deleted only where the browser's handles have `remove()`; what is found in a picked folder,
  always. Opening a saved access asks for reading; the first write asks for writing, and answers `NeedsPress` when no
  click is near.
- Windows: a name with `:` is `BadName`.
- Paths that are not UTF-8 cannot be saved.
- Desktops and Apple give no MIME type.

## Compatibility

| parallax-picked-files | parallax | Rust |
|---|---|---|
| 0.12.x | 0.12.x | 1.100.0 |
