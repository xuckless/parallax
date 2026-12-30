# Android clipboard

GPUI's `cx.read_clipboard(ClipboardKind::Standard)` and `cx.write_clipboard(ClipboardKind::Standard, item)`
carry text, images and files to and from Android's `ClipboardManager`:
[ClipboardFiles.java](../crates/android/java/io/github/xuckless/parallax/ClipboardFiles.java), after Expo's clipboard
module, with Flutter's text path in
[PlatformPlugin.java](../crates/android/java/io/github/xuckless/parallax/PlatformPlugin.java). Ledgers:
[Flutter](../third_party/flutter/PORTED.md), [Expo](../third_party/expo/PORTED.md),
[AndroidX](../third_party/androidx/PORTED.md). Rules: [AGENTS.md](../AGENTS.md) (port before write).

## How it works

- **The bridge.** Rust ([clipboard.rs](../crates/android/src/clipboard.rs)) calls the newest live Activity's
  `PlatformPlugin` synchronously, on the main thread, as GPUI expects.
- **Reading.** The clip's items in order: an item's text is a `String` entry; its `content:` URI is an `Image` entry
  when the provider calls it `image/*`, else a file, copied into the app's cache under its own name and given as
  `ExternalPaths` (neighbouring files share one). Other URI schemes are logged and left out. GPUI's `text()` of an
  item with files and no text is their paths, as on desktop.
- **Writing.** Text alone is plain text, as Flutter. With images or files, every entry is one item of the clip:
  images and copies of the files go out as content URIs of the app's own
  [ClipboardFileProvider](../crates/android/java/io/github/xuckless/parallax/ClipboardFileProvider.java), with their
  MIME types; Android grants the pasting app read access. GPUI's metadata does not reach Android.
- **A text document** copied as a file (one `content:` URI of a `text/*` type) gives its text first, as Flutter's paste
  does, then the file.
- **Whether there is text to paste** (`cx.clipboard_has_text`, which a field's toolbar asks on every frame) is answered from
  the clip's MIME types: no read, no copy, no notice.

## Limits

- 64 MiB of images and files for one read or write. A read waits 3 s for other apps' providers, then gives the text
  alone. Both are logged as `Error::ClipboardRefused`; a refused write leaves the clipboard as it was.
- A read's file copies (`cache/parallax-clipboard/in`) are deleted by a later read after 24 hours: move a file you
  keep. What a write staged (`out`) is deleted by the next write.
- A write copies on the main thread.
- The provider comes from the crate's [application.xml](../crates/android/application.xml), which cargo-parallax puts
  in the app. A host app that builds its own manifest ([native islands](native-islands-android.md)) declares it too,
  or writing images and files is refused.
- Android 12+ shows its "pasted from" notice on a read of another app's clip; Android 10+ refuses reads from an app
  without focus (the read is `None`).

## Check it

In hello on an emulator (`cargo parallax run android`): type into the field, long-press a word, tap **Copy** in the
toolbar, move the caret and tap **Paste**: the word is inserted. For images and files, copy one in another app and log
`read_clipboard`; write an `Image` and paste it into a chat or notes app. `adb logcat -s parallax PlatformPlugin`
shows any read or write error.

---
*Last updated: 2026-12-30 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
