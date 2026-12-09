// Ported from seek-oss/capsize packages/core/src/precomputeValues.ts @ beb400beab5296353da32c4676466355184ab22b.
// Copyright (c) 2021 SEEK. MIT, see third_party/capsize/LICENSE.

//! Capsize's leading trim, on GPUI's line box: the space above a line's cap height and below its baseline, so a run
//! of text takes exactly its cap height and centres optically (docs/widgets-fluid.md). The shared first baseline
//! every 44 px control puts its text on is [`first_baseline`].

/// How far a line's box reaches past its caps, logical px: trim `top` above and `bottom` below to make the box
/// exactly the cap height, baseline at its bottom (Capsize's `capHeightTrim` and `baselineTrim`, in px, unsigned).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapTrim {
    /// Above the cap height.
    pub top: f32,
    /// Below the baseline.
    pub bottom: f32,
}

/// The trim of a line `line_height` tall set in a font with `ascent`, `descent` and `cap_height` (px at its size).
/// Capsize's `precomputeValues`, in px rather than em. GPUI centres ascent + descent in the line height and has no line
/// gap ([`gpui::TextSystem::baseline_offset`]), so Capsize's `lineGap` is 0 here.
pub fn cap_trim(ascent: f32, descent: f32, cap_height: f32, line_height: f32) -> CapTrim {
    let line_gap = 0.;
    let absolute_descent = descent.abs();
    // Capsize's lineHeightNormal (contentArea at the font size) and specifiedLineHeightOffset.
    let line_height_normal = ascent + line_gap + absolute_descent;
    let specified_line_height_offset = (line_height_normal - line_height) / 2.;
    CapTrim {
        top: ascent - cap_height + line_gap / 2. - specified_line_height_offset,
        bottom: absolute_descent + line_gap / 2. - specified_line_height_offset,
    }
}

/// The shared first baseline of a control `height` tall at `top`, logical px: its text's caps centred on the box's
/// centre line (the elastic button's cap centring), the baseline on a whole device pixel at `scale`. A row of
/// controls and cap-trimmed labels ([`crate::Text::cap_trimmed`]) centred in an `HStack` shares it.
pub fn first_baseline(top: f32, height: f32, cap_height: f32, scale: f32) -> f32 {
    top + ((height + cap_height) / 2. * scale).round() / scale
}
