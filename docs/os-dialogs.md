# OS dialogs: file-type filters and the iOS fills

GPUI's own dialog hooks (`App::prompt_for_paths`, `prompt_for_new_path`, `Window::prompt`, `App::set_menus`), with
the fork patches that add file-type filters and fill iOS's stubs. Everything here is additive: the old methods keep
their signatures and behaviour. Apps reach it as `parallax::gpui`; the native-ui plugin builds on it.

## File-type filters (patch [0128](../patches/0128-path-prompt-filters.patch))

```rust
let images = PathFilter::new("Images").extensions(["png", "jpg"]).mime(["image/*"]);
let paths = cx.prompt_for_paths_filtered(options, vec![images.clone()]);
let path = cx.prompt_for_new_path_filtered(&dir, Some("photo.png"), vec![images]);
```

A dialog shows the files any filter matches; no filters is every file. `PathFilter` is `#[non_exhaustive]`: build it
with `new` and the builders. `PathPromptOptions` stays as upstream has it (a field there would break 0.4's API).

| Platform | What the filters become |
|---|---|
| macOS | NSOpenPanel / NSSavePanel `allowedContentTypes`: each extension and MIME type as a UTType |
| Windows | IFileDialog `SetFileTypes` (globs per filter, the first extension the default); MIME-only filters are left out, and none left is "All files" |
| Linux | the FileChooser portal's `filters` (globs and MIME types per filter), open and save |
| Android | the storage access framework's MIME types: `mime`, then `extensions` through `MimeTypeMap` ([android-dialogs.md](android-dialogs.md)) |
| Test platform | recorded: `TestAppContext::path_prompt_filters()` |
| Others | `Platform::prompt_for_paths_filtered`'s default: the unfiltered prompt. Android fills it in `parallax-android` |

The UTTypes come from gpui_apple's `path_filter_types.rs` (new in 0128, shared with iOS's document picker):
extensions, then MIME types, with expo-document-picker's wildcard table ("image/*" → `public.image`, "*/*" →
`public.item`, …). A type UniformTypeIdentifiers doesn't know is dropped, as Expo drops it.

To add a platform: override the two `_filtered` methods in its `Platform` and make the unfiltered ones call them
with no filters, as macOS, Windows and Linux do.

## Tests

Table rows in the fork, run by [patch-test.sh](../scripts/patch-test.sh) ([patch-tests.md](patch-tests.md)):
`path_filter_builds_and_globs` (the builders, globs), `test_path_prompt_filters_reach_the_platform` (open and save,
filtered and not, through the test platform), `filters_become_type_queries` (gpui_apple, on the host as `apple-pure`).
