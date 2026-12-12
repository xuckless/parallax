# Code ported from compose-color-picker

[godaddy/compose-color-picker](https://github.com/godaddy/compose-color-picker) is MIT (`LICENSE` here). Android has no
colour picker of its own, so the colour well opens this one. Pinned commit:
`709d85c8648a98798a849e32367e16b58ea22410` (`main`). One row per ported file, with what it left out (AGENTS.md porting
rules 3, 4, 10 and 11).

| Path (`color-picker/src/commonMain/kotlin/com/godaddy/android/colorpicker/`) | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `ClassicColorPicker.kt`, `SaturationValueArea.kt`, `HueBar.kt`, `AlphaBar.kt`, `SelectorIndicator.kt`, `HsvColor.kt` | `709d85c` | `plugins/inlay-controls/android/kotlin/io/github/xuckless/parallax/controls/ColorPicker.kt` | port | the harmony picker and `HsvColor`'s colour sets, its `Saver`, the colormath library (→ Android's HSV), state held in the picker (→ the caller's) |
