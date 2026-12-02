//! The theme tokens the text field reads. // stand-in until foundation lands: `crate::theme` replaces this file; each
//! field below names the token it maps to. The values are examples/hello's field before it moved here, so hello's
//! screens (and the pixel checks that find its glyphs) stay as they were.

use gpui::{App, Hsla, Pixels, hsla, px, rgb, rgba};

/// One theme's look for a text field.
pub(crate) struct Tokens {
    /// The field's fill (`colors.surface`).
    pub surface: Hsla,
    /// Its text and composing underline (`colors.on_surface`).
    pub on_surface: Hsla,
    /// Its placeholder (`colors.on_surface_muted`).
    pub placeholder: Hsla,
    /// The caret, the selection handles (`colors.accent`).
    pub accent: Hsla,
    /// The selection's fill (`colors.selection`).
    pub selection: Hsla,
    /// The border while unfocused (`colors.border`).
    pub border: Hsla,
    /// The border while focused (`colors.focus_ring`).
    pub focus_ring: Hsla,
    /// The selection toolbar's fill and labels (`colors.inverse_surface`, `colors.on_inverse_surface`).
    pub inverse_surface: Hsla,
    pub on_inverse_surface: Hsla,
    /// The magnifier's fill and outline (`colors.scrim`, `colors.outline`).
    pub magnifier: Hsla,
    pub magnifier_outline: Hsla,
    /// How opaque a disabled field draws (`opacity.disabled`).
    pub disabled_opacity: f32,
    /// Text size and line height, before the OS's text scale (`type.body.size`, `type.body.line_height`).
    pub text_size: Pixels,
    pub line_height: Pixels,
    /// Space between the border and the text (`space.field_padding`).
    pub padding: Pixels,
    /// Corner radius (`radius.md`).
    pub radius: Pixels,
    /// Border width, focused or not, so focusing moves nothing (`border.focus_ring_width`).
    pub border_width: Pixels,
    /// The caret's width (`size.caret_width`).
    pub caret_width: Pixels,
    /// The selection toolbar: its height (Material's `_kToolbarHeight`), each button's side padding, the label's
    /// size and line height, the corner radius (`size.toolbar_height`, `space.toolbar_padding`,
    /// `type.label.size`, `type.label.line_height`, `radius.lg`).
    pub toolbar_height: Pixels,
    pub toolbar_padding: Pixels,
    pub toolbar_text_size: Pixels,
    pub toolbar_line_height: Pixels,
    pub toolbar_radius: Pixels,
    /// The magnifier's outline width (`border.width`).
    pub magnifier_outline_width: Pixels,
}

/// The tokens for `cx`'s theme. // stand-in until foundation lands: one fixed light look.
pub(crate) fn tokens(_cx: &App) -> Tokens {
    Tokens {
        surface: rgb(0xffffff).into(),
        on_surface: rgb(0x1e1e2e).into(),
        placeholder: hsla(0., 0., 0., 0.35),
        accent: rgb(0x3b82f6).into(),
        selection: rgba(0x3b82f640).into(),
        border: rgb(0xffffff).into(),
        focus_ring: rgb(0x2563eb).into(),
        inverse_surface: rgb(0x45475a).into(),
        on_inverse_surface: hsla(0., 0., 1., 1.),
        magnifier: hsla(0., 0., 0.62, 0.15),
        magnifier_outline: hsla(0., 0., 0., 0.25),
        disabled_opacity: 0.5,
        text_size: px(22.),
        line_height: px(32.),
        padding: px(6.),
        radius: px(6.),
        border_width: px(2.),
        caret_width: px(2.),
        toolbar_height: px(44.),
        toolbar_padding: px(12.),
        toolbar_text_size: px(16.),
        toolbar_line_height: px(24.),
        toolbar_radius: px(8.),
        magnifier_outline_width: px(1.5),
    }
}
