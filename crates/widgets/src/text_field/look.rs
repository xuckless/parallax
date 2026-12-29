//! The text field's look, read from the app's [`Theme`](crate::Theme): which token each part paints with. To restyle
//! the field, change the theme; to repaint a part with another token, change its row here.

use gpui::{App, CornerShape, Hsla, Pixels};

use super::Editing;
use crate::{ActiveTheme as _, ControlSize, Material};

/// One frame's look of a text field.
pub(crate) struct Tokens {
    /// The field's fill and text: `background` and `foreground`, or `muted` and `muted_foreground` when disabled (as
    /// a disabled button).
    pub surface: Hsla,
    /// What the box is made of: `theme.material.field`, or the disabled fill.
    pub material: Material,
    pub on_surface: Hsla,
    /// `muted_foreground`.
    pub placeholder: Hsla,
    /// The caret and the selection handles: `primary`.
    pub accent: Hsla,
    /// `selection`.
    pub selection: Hsla,
    /// The outline: `input`, or `ring` while focused.
    pub border: Hsla,
    pub focus_ring: Hsla,
    /// The selection toolbar's fill and labels: `primary`, `primary_foreground`.
    pub toolbar: Hsla,
    pub on_toolbar: Hsla,
    /// The magnifier's fill and outline: `selection`, `border`.
    pub magnifier: Hsla,
    pub magnifier_outline: Hsla,
    /// The medium control's font size, before the OS's text scale.
    pub text_size: Pixels,
    /// The field's least height: the medium control's height, or the touch-target minimum when larger (Flutter's
    /// 48 px `InputDecoration`, as a button's hit area). A larger text scale or more rows grow it; the text keeps
    /// the inherited line height, centred.
    pub height: Pixels,
    /// The least box a finger hits, which the drawn field stands in the middle of.
    pub touch: Pixels,
    /// An invalid field's outline and error message: `danger`.
    pub danger: Hsla,
    /// The helper text: `muted_foreground`, the small control's font size, the medium control's gap above it.
    pub helper: Hsla,
    pub helper_text_size: Pixels,
    pub helper_gap: Pixels,
    /// The medium control's side padding.
    pub padding: Pixels,
    /// `radius.md`.
    pub radius: Pixels,
    /// Its curve, the toolbar's too: `radius.shape`.
    pub shape: CornerShape,
    /// The outline's width, focused or not: the focus ring is drawn outside it.
    pub border_width: Pixels,
    /// The caret's width: `focus_ring_width`, the theme's heavier line.
    pub caret_width: Pixels,
    /// The selection toolbar: the large control's height and side padding, the medium control's font size,
    /// `radius.md`.
    pub toolbar_height: Pixels,
    pub toolbar_padding: Pixels,
    pub toolbar_text_size: Pixels,
    pub toolbar_radius: Pixels,
    /// The magnifier's outline: `border_width`.
    pub magnifier_outline_width: Pixels,
}

/// The field's tokens in `editing`. Reads the app's theme (`Theme::set` first).
pub(crate) fn tokens(cx: &App, editing: Editing) -> Tokens {
    let theme = cx.theme();
    let colors = &theme.colors;
    let size = &theme.size;
    let medium = size.control(ControlSize::Medium);
    let large = size.control(ControlSize::Large);
    // Editing → (fill, text). To restyle a state: its row.
    let (material, on_surface) = match editing {
        Editing::Editable | Editing::ReadOnly => (theme.material.field, colors.foreground),
        Editing::Disabled => (Material::Solid(colors.muted), colors.muted_foreground),
    };
    Tokens {
        surface: material.fill(),
        material,
        on_surface,
        placeholder: colors.muted_foreground,
        accent: colors.primary,
        selection: colors.selection,
        border: colors.input,
        focus_ring: colors.ring,
        toolbar: colors.primary,
        on_toolbar: colors.primary_foreground,
        magnifier: colors.selection,
        magnifier_outline: colors.border,
        text_size: theme.text.control(ControlSize::Medium).size,
        height: medium.height,
        touch: size.min_touch_target,
        danger: colors.danger,
        helper: colors.muted_foreground,
        helper_text_size: theme.text.body_small.size,
        helper_gap: medium.gap,
        padding: medium.padding_x,
        radius: theme.radius.md,
        shape: theme.radius.shape,
        border_width: size.border_width,
        caret_width: size.focus_ring_width,
        toolbar_height: large.height,
        toolbar_padding: large.padding_x,
        toolbar_text_size: theme.text.label.size,
        toolbar_radius: theme.radius.md,
        magnifier_outline_width: size.border_width,
    }
}
