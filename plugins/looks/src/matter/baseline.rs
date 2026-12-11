// Values ported from androidx/androidx compose/material3/material3 (tokens/ColorLightTokens.kt, ColorDarkTokens.kt,
// PaletteTokens.kt) @ 5086ec67fb0ed9263046241f1efff502af9cf5ba (material3 1.5.0). Copyright The Android Open Source
// Project. Apache-2.0, see third_party/androidx/LICENSE.

//! Material 3's baseline scheme: what Compose's `lightColorScheme()` and `darkColorScheme()` draw when the app sets no
//! colours and the OS gives no accent. It is a fixed table, not a scheme generated from the `#6750A4` seed (TonalSpot
//! caps the seed's chroma, so a generated primary is 63558C, not 6750A4: measured on the emulator against Compose).

use material_colors::{color::Rgb, scheme::Scheme};
use parallax::widgets::Appearance;

/// `role: light, dark` rows (each value the role's `PaletteTokens` tone, named in its comment) → the scheme for an
/// appearance. To add a role: a row (the `Scheme` fields are the targets; the compiler names a missing one).
macro_rules! baseline {
    ($($role:ident: $light:literal, $dark:literal;)*) => {
        pub(super) fn baseline(appearance: Appearance) -> Scheme {
            let pick = |light: u32, dark: u32| match appearance {
                Appearance::Light => Rgb::from_u32(light),
                Appearance::Dark => Rgb::from_u32(dark),
            };
            Scheme { $($role: pick($light, $dark),)* }
        }
    };
}

baseline! {
    primary: 0x6750A4, 0xD0BCFF; // Primary40 / Primary80
    on_primary: 0xFFFFFF, 0x381E72; // Primary100 / Primary20
    primary_container: 0xEADDFF, 0x4F378B; // Primary90 / Primary30
    on_primary_container: 0x21005D, 0xEADDFF; // Primary10 / Primary90
    inverse_primary: 0xD0BCFF, 0x6750A4; // Primary80 / Primary40
    primary_fixed: 0xEADDFF, 0xEADDFF; // Primary90 / Primary90
    primary_fixed_dim: 0xD0BCFF, 0xD0BCFF; // Primary80 / Primary80
    on_primary_fixed: 0x21005D, 0x21005D; // Primary10 / Primary10
    on_primary_fixed_variant: 0x4F378B, 0x4F378B; // Primary30 / Primary30
    secondary: 0x625B71, 0xCCC2DC; // Secondary40 / Secondary80
    on_secondary: 0xFFFFFF, 0x332D41; // Secondary100 / Secondary20
    secondary_container: 0xE8DEF8, 0x4A4458; // Secondary90 / Secondary30
    on_secondary_container: 0x1D192B, 0xE8DEF8; // Secondary10 / Secondary90
    secondary_fixed: 0xE8DEF8, 0xE8DEF8; // Secondary90 / Secondary90
    secondary_fixed_dim: 0xCCC2DC, 0xCCC2DC; // Secondary80 / Secondary80
    on_secondary_fixed: 0x1D192B, 0x1D192B; // Secondary10 / Secondary10
    on_secondary_fixed_variant: 0x4A4458, 0x4A4458; // Secondary30 / Secondary30
    tertiary: 0x7D5260, 0xEFB8C8; // Tertiary40 / Tertiary80
    on_tertiary: 0xFFFFFF, 0x492532; // Tertiary100 / Tertiary20
    tertiary_container: 0xFFD8E4, 0x633B48; // Tertiary90 / Tertiary30
    on_tertiary_container: 0x31111D, 0xFFD8E4; // Tertiary10 / Tertiary90
    tertiary_fixed: 0xFFD8E4, 0xFFD8E4; // Tertiary90 / Tertiary90
    tertiary_fixed_dim: 0xEFB8C8, 0xEFB8C8; // Tertiary80 / Tertiary80
    on_tertiary_fixed: 0x31111D, 0x31111D; // Tertiary10 / Tertiary10
    on_tertiary_fixed_variant: 0x633B48, 0x633B48; // Tertiary30 / Tertiary30
    error: 0xB3261E, 0xF2B8B5; // Error40 / Error80
    on_error: 0xFFFFFF, 0x601410; // Error100 / Error20
    error_container: 0xF9DEDC, 0x8C1D18; // Error90 / Error30
    on_error_container: 0x410E0B, 0xF9DEDC; // Error10 / Error90
    surface_dim: 0xDED8E1, 0x141218; // Neutral87 / Neutral6
    surface: 0xFEF7FF, 0x141218; // Neutral98 / Neutral6
    surface_tint: 0x6750A4, 0xD0BCFF; // Primary40 / Primary80
    surface_bright: 0xFEF7FF, 0x3B383E; // Neutral98 / Neutral24
    surface_container_lowest: 0xFFFFFF, 0x0F0D13; // Neutral100 / Neutral4
    surface_container_low: 0xF7F2FA, 0x1D1B20; // Neutral96 / Neutral10
    surface_container: 0xF3EDF7, 0x211F26; // Neutral94 / Neutral12
    surface_container_high: 0xECE6F0, 0x2B2930; // Neutral92 / Neutral17
    surface_container_highest: 0xE6E0E9, 0x36343B; // Neutral90 / Neutral22
    on_surface: 0x1D1B20, 0xE6E0E9; // Neutral10 / Neutral90
    on_surface_variant: 0x49454F, 0xCAC4D0; // NeutralVariant30 / NeutralVariant80
    outline: 0x79747E, 0x938F99; // NeutralVariant50 / NeutralVariant60
    outline_variant: 0xCAC4D0, 0x49454F; // NeutralVariant80 / NeutralVariant30
    inverse_surface: 0x322F35, 0xE6E0E9; // Neutral20 / Neutral90
    inverse_on_surface: 0xF5EFF7, 0x322F35; // Neutral95 / Neutral20
    surface_variant: 0xE7E0EC, 0x49454F; // NeutralVariant90 / NeutralVariant30
    background: 0xFEF7FF, 0x141218; // Neutral98 / Neutral6
    on_background: 0x1D1B20, 0xE6E0E9; // Neutral10 / Neutral90
    shadow: 0x000000, 0x000000; // Neutral0 (no token: Compose draws shadows black) / Neutral0 (no token: Compose draws shadows black)
    scrim: 0x000000, 0x000000; // Neutral0 / Neutral0
}
