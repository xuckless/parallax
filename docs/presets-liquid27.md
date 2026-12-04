# The liquid27 look

`Look::Liquid27` ([liquid27.rs](../plugins/presets/src/liquid27.rs)) is iOS 27 as theme data over
[parallax-widgets](widgets.md): one `theme(appearance, behaviour)` that starts from the neutral theme and replaces
colours, type, sizes, materials, parts, motion and the theme sheet. Parity table: section 9.2 of the Phase 10 audit.
Apple's HIG is reference only; no Apple asset or value is copied. See [presets.md](presets.md) for the enum.

| Group | What it holds | Source |
|---|---|---|
| Colours | UIKit's semantic colours in light and dark: `systemBlue` primary, `systemGreen` switch, `systemRed` danger, labels, fills, separators | Flutter `cupertino/colors.dart` |
| Type | Dynamic Type at Large (largeTitle 34 bold … caption 10), the system UI font `.SystemUIFont` with open fallbacks (SF is not redistributable) | Flutter `text_theme.dart`, `button.dart` |
| Sizes | Buttons 28 / 34 / 48, switch 64 × 28 with a 38 × 24 knob, slider bar 6, tab bar 64, alert, menu and sheet radius 32 | Framework7 iOS theme (`third_party/framework7`) |
| | Bar 44 + large title 52, alert width 270, segmented 28 with a 2 inset, button padding 12 / 15 / 20 | Flutter cupertino |
| Materials | Glass for bars, sheets, menus, popovers, toasts, tooltips, dialogs and the control lens; the scrim is solid | the owner's glass shader (private) @ 8bba8d9 |
| Parts | Menus open from their anchor; the switch thumb stretches while pressed | Flutter `switch.dart` |
| Sheet | Buttons: `Secondary` regular glass, `Primary` and `Danger` tinted glass, `Outline` clear glass, `Ghost` plain; switch on is green; a held thumb is a glass lens; capsule toasts | `UIGlassEffect` modes (`regular`, `clear`, tint) |
| Motion | SwiftUI `smooth` opens, a clamped spring settles sheets, a 200 ms toggle, the segmented spring (stiffness 503.551, ratio 1) | Flutter `switch.dart`, `sliding_segmented_control.dart` |

## Glass rows

Each role is one row of `BackdropMaterial` fields ([material.md](material.md)); the milk's tint is white in light and a
dark grey in dark, and the Solid tier draws the row's fallback colour. `IOS` is the shader's `SYSTEMS` iOS row; `BAR`,
`SHEET` and `OVERLAY` are its house finish at each study's frost and milk; `LENS` is the lens a finger holds.
To retune a role: its constant.

## Not here yet

Static glass only. Groups, the merge between neighbouring panes, glow from the press point, the sheet material per
detent and the "arrive" motion come with the glass-behaviour lanes (`// S9:` notes). Alerts, menus and popovers use `CornerShape::Continuous`; capsules stay circular. Constants marked `measure:` are measured from the reference app in
the end phase ([presets-checks.md](presets-checks.md)); `// needs:` marks a part the widgets do not have yet.
