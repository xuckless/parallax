# Values taken from microsoft-ui-xaml (WinUI)

[microsoft/microsoft-ui-xaml](https://github.com/microsoft/microsoft-ui-xaml) is MIT (see `LICENSE` here). Parallax
takes Windows 11 values from it (theme resources, the acrylic recipe); a crate carrying them declares `MIT` and ships
`LICENSE-WINUI` (fork crates through [fork-crates.sh](../../scripts/fork-crates.sh)'s `ported` table). Rows follow
AGENTS.md porting rules 4 and 10. Pinned commit: `d95334333f76de860636e50816f389eee138b400` (`main`, 2026-12-03).

| Source path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `controls/dev/Materials/Acrylic/AcrylicBrush.h` (`sc_blurRadius` 30, `sc_noiseOpacity` 0.02), `AcrylicBrush.cpp` (the luminosity recipe: luminosity blend toward the tint at TintLuminosityOpacity, then the tint), `AcrylicBrush_themeresources.xaml` (`AcrylicInAppFillColorDefaultBrush`, light) | `d953343` | `patches/0153-directx-backdrop-material.patch` (`directx_backdrop/tests.rs`'s acrylic row), [material-directx.md](../../docs/material-directx.md#acrylic-as-a-parameter-row) | values (a parameter row of `BackdropMaterial`) | the noise texture (no field; `grain` instead), `GetTintOpacityModifier`, the fallback cross-fade, dark and high-contrast rows (the Doors11 look's, Wave 25) |
