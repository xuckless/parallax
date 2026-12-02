//! A single-line text field on GPUI's `EntityInputHandler`: IME composition, selection and UTF-16 ranges, Flutter's
//! selection gestures and overlay (`parallax_ext::text_selection`, every target but iOS, which keeps UIKit's), a
//! screen reader's reading and editing (`parallax_ext::text_field_a11y`), and what a form needs: a placeholder,
//! secure input drawn masked, an [`Editing`] state (editable, read-only, disabled), a max length (Flutter's
//! formatter, `parallax_ext::text_formatter`), a [`MaskPattern`] (gpui-base's), leading and trailing slots, and
//! [`TextFieldEvent`]s. Every look value is the theme's. How to use it: docs/widgets-text-field.md.
//!
//! Upstream GPUI has no field outside Zed's editor (GPL, never copied): this grew from upstream's `examples/input.rs`
//! (Apache-2.0, Zed Industries) in examples/hello, and moved here in Wave 19.

mod element;
mod look;
mod mask_pattern;
#[cfg(test)]
mod tests;

use std::ops::Range;

use gpui::{
    AnyElement, App, ClipboardItem, Context, CursorStyle, ElementId, EntityInputHandler,
    EventEmitter, FocusHandle, KeyBinding, MouseButton, MouseDownEvent, Pixels, Point,
    SharedString, TextInputConfiguration, UTF16Selection, Window, actions, div, prelude::*, px,
};
use parallax_ext::text_field_a11y::TextFieldA11yExt as _;
use parallax_ext::text_formatter::{TextEditingValue, limit_length};
use parallax_ext::text_selection::{
    Field, Input, Lines, Selection, TextLayout, TextSelection, TextVisibility,
};
use parallax_platform::behaviour::{MaxLengthEnforcement, current_behaviour};
use unicode_segmentation::UnicodeSegmentation;

use element::{ShapedField, TextElement};

pub use mask_pattern::{MaskPattern, MaskToken};
pub use parallax_ext::text_field_a11y::Editing;

actions!(
    text_field,
    [Backspace, Delete, Left, Right, Home, End, SelectAll, Submit]
);

/// The field's key bindings; call once at launch. Add a row to bind another key.
pub fn bind_keys(cx: &mut App) {
    let context = Some("TextField");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("ctrl-a", SelectAll, context),
        KeyBinding::new("enter", Submit, context),
    ]);
}

/// What a field tells its app.
#[derive(Debug, Clone, PartialEq)]
pub enum TextFieldEvent {
    /// The user changed the text (typing, the IME, paste, cut, a screen reader); [`TextField::text`] has it.
    Change,
    /// Enter (or the keyboard's action key) was pressed.
    Submit,
    /// The selection or caret moved, in byte offsets.
    Select(Selection),
}

/// A slot's content, built on every render (an icon, a clear button, a unit).
type Slot = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A max length and how the target enforces it while an IME composes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MaxLength {
    characters: usize,
    enforcement: MaxLengthEnforcement,
}

pub struct TextField {
    /// Element and accessibility id.
    id: SharedString,
    focus_handle: FocusHandle,
    /// UTF-8; GPUI's input handler speaks UTF-16, converted at the trait boundary. A masked field holds the masked
    /// text.
    content: String,
    /// The accessible name; `None` leaves the field unnamed (give it one, or a visible label beside it).
    label: Option<SharedString>,
    placeholder: SharedString,
    /// What the platform's keyboard and autofill are told about this field; `secure` also draws it masked.
    configuration: TextInputConfiguration,
    editing: Editing,
    max_length: Option<MaxLength>,
    mask: MaskPattern,
    leading: Option<Slot>,
    trailing: Option<Slot>,
    /// Byte offsets; `extent` is the caret end.
    selection: Selection,
    /// The IME's composing range, in bytes.
    marked: Option<Range<usize>>,
    /// Flutter's selection gestures and overlay; `None` where the platform selects natively (iOS).
    selection_ui: Option<TextSelection>,
    /// The line last drawn (the shown text: masked when secure), `None` while the placeholder shows.
    last_layout: Option<gpui::ShapedLine>,
    last_bounds: Option<gpui::Bounds<Pixels>>,
    /// The caret (or selection) last painted while focused, reported to the IME when it moves.
    ime_caret: Option<gpui::Bounds<Pixels>>,
}

/// Whether an edit commits or leaves composing text (the IME's marked range, and the selection in it).
enum Mark {
    Commit,
    Compose(Option<Range<usize>>),
}

/// What a toolbar button changes: a read-only field shows only the buttons that change nothing.
#[derive(Clone, Copy, PartialEq)]
enum Changes {
    Text,
    Nothing,
}

/// What a toolbar button does to the field.
type ToolbarAction = fn(&mut TextField, &mut Window, &mut Context<TextField>);

impl TextField {
    /// An empty, editable field with `id` as its element and accessibility id. Configure it with the builder methods
    /// below.
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            id: id.into(),
            // A tab stop: Tab reaches the field (a disabled one tracks no focus, so Tab skips it).
            focus_handle: cx.focus_handle().tab_stop(true),
            content: String::new(),
            label: None,
            placeholder: SharedString::default(),
            configuration: TextInputConfiguration::default(),
            editing: Editing::Editable,
            max_length: None,
            mask: MaskPattern::None,
            leading: None,
            trailing: None,
            selection: Selection::default(),
            marked: None,
            selection_ui: current_behaviour()
                .ok()
                .and_then(|behaviour| TextSelection::for_behaviour(&behaviour)),
            last_layout: None,
            last_bounds: None,
            ime_caret: None,
        }
    }

    /// Its accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shown, dimmed, while the field is empty; told to screen readers as its placeholder.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The keyboard, autofill and IME settings; `secure` makes a password field (drawn masked, never exposed to
    /// screen readers, patch 0081).
    pub fn configuration(mut self, configuration: TextInputConfiguration) -> Self {
        self.configuration = configuration;
        self
    }

    /// At most `characters` grapheme clusters, enforced as Flutter does on the current target
    /// (`Behaviour::max_length`; a target without a row enforces strictly).
    pub fn max_length(mut self, characters: usize) -> Self {
        let enforcement = current_behaviour().map_or(MaxLengthEnforcement::Enforced, |behaviour| {
            behaviour.max_length
        });
        self.max_length = Some(MaxLength {
            characters,
            enforcement,
        });
        self
    }

    /// Formats each committed edit with `mask`; a mask with a shape (`(999)999-9999`) also becomes the placeholder,
    /// as in gpui-base.
    pub fn mask(mut self, mask: MaskPattern) -> Self {
        if let Some(placeholder) = mask.placeholder() {
            self.placeholder = placeholder.into();
        }
        self.mask = mask;
        self
    }

    /// An element before the text (an icon, a prefix).
    pub fn leading(mut self, slot: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.leading = Some(Box::new(slot));
        self
    }

    /// An element after the text (a clear button, a unit). Its own mouse handlers should stop propagation, or a
    /// press on it also places the caret.
    pub fn trailing(
        mut self,
        slot: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.trailing = Some(Box::new(slot));
        self
    }

    /// Starts editable, read-only or disabled.
    pub fn editing(mut self, editing: Editing) -> Self {
        self.editing = editing;
        self
    }

    /// The text as shown (a masked field's masked text: [`MaskPattern::unmask`] gives what was typed).
    pub fn text(&self) -> &str {
        &self.content
    }

    /// Replaces the text (no [`TextFieldEvent::Change`]: the app made it), the caret at its end.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.content = self.single_line(text);
        self.marked = None;
        window.notify_text_input_changed(&self.focus_handle);
        self.select(Selection::collapsed(self.content.len()), window, cx);
    }

    /// Makes the field editable, read-only or disabled; a field disabled while focused gives up focus.
    pub fn set_editing(&mut self, editing: Editing, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = editing;
        if !editing.selects() && self.focus_handle.is_focused(window) {
            window.blur(cx);
        }
        cx.notify();
    }

    fn selected(&self) -> Range<usize> {
        self.selection.start()..self.selection.end()
    }

    fn visibility(&self) -> TextVisibility {
        if self.configuration.secure {
            TextVisibility::Obscured
        } else {
            TextVisibility::Plain
        }
    }

    /// The field as the selection engine sees it.
    fn engine_field(&self, window: &Window) -> Field {
        Field {
            selection: self.selection,
            focused: self.focus_handle.is_focused(window),
            lines: Lines::Single,
            text: self.visibility(),
            screen: gpui::Bounds::new(Point::default(), window.viewport_size()),
        }
    }

    /// A single-line field: line breaks become spaces.
    fn single_line(&self, text: &str) -> String {
        text.replace(['\n', '\r'], " ")
    }

    /// Sets the selection, telling the platform and the app when it moved.
    fn select(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        if selection != self.selection {
            self.selection = selection;
            window.notify_text_selection_changed(&self.focus_handle);
            cx.emit(TextFieldEvent::Select(selection));
        }
        cx.notify();
    }

    fn move_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::collapsed(offset), window, cx);
        self.selection_input(Input::Typed, window, cx);
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(index, _)| (index < offset).then_some(index))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(index, _)| (index > offset).then_some(index))
            .unwrap_or(self.content.len())
    }

    /// Deletes the selection, or the grapheme `towards` picks from the cursor.
    fn delete_towards(
        &mut self,
        towards: fn(&Self, usize) -> usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = if self.selection.is_collapsed() {
            let cursor = self.selection.extent;
            let other = towards(self, cursor);
            other.min(cursor)..other.max(cursor)
        } else {
            self.selected()
        };
        let range = self.range_to_utf16(&range);
        self.edit(Some(range), "", Mark::Commit, window, cx);
        window.notify_text_input_changed(&self.focus_handle);
    }

    /// Applies one edit: the editing state may refuse it, then the mask and the max length format it, as gpui-base's
    /// `replace_text_in_range` and Flutter's formatters do. A refused or reformatted edit tells the platform the
    /// text changed, so the IME rereads it.
    fn edit(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editing.edits() {
            window.notify_text_input_changed(&self.focus_handle);
            return;
        }
        let new_text = self.single_line(new_text);
        let new_text = match self.mask {
            MaskPattern::Number { .. } => mask_pattern::normalize_number_input(&new_text).into(),
            MaskPattern::None | MaskPattern::Pattern { .. } => new_text,
        };
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or(self.marked.clone())
            .unwrap_or(self.selected());
        let mut text = self.content.clone();
        text.replace_range(range.clone(), &new_text);
        let inserted = range.start..range.start + new_text.len();
        let (selection, composing) = match mark {
            Mark::Commit => (Selection::collapsed(inserted.end), None),
            Mark::Compose(selected_utf16) => {
                let selected = selected_utf16.map_or(inserted.end..inserted.end, |selected| {
                    let start = byte_to_utf16(&text, inserted.start);
                    utf16_to_byte(&text, start + selected.start)
                        ..utf16_to_byte(&text, start + selected.end)
                });
                let selection = Selection {
                    base: selected.start,
                    extent: selected.end,
                };
                (selection, (!new_text.is_empty()).then_some(inserted))
            }
        };
        let old = TextEditingValue {
            text: self.content.clone(),
            selection: self.selection,
            composing: self.marked.clone(),
        };
        let proposed = TextEditingValue {
            text,
            selection,
            composing,
        };
        let value = format(&self.mask, self.max_length, old, proposed.clone());
        if value != proposed {
            window.notify_text_input_changed(&self.focus_handle);
        }
        let changed = value.text != self.content;
        self.content = value.text;
        self.marked = value.composing;
        self.select(value.selection, window, cx);
        if changed {
            cx.emit(TextFieldEvent::Change);
        }
        self.selection_input(Input::Typed, window, cx);
    }

    /// Runs one pointer input through Flutter's selection engine and applies what it asks for.
    fn selection_input(&mut self, input: Input, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.engine_field(window);
        let visibility = self.visibility();
        let (Some(engine), Some(bounds)) = (self.selection_ui.as_mut(), self.last_bounds) else {
            return;
        };
        let layout = ShapedField {
            content: &self.content,
            line: self.last_layout.as_ref(),
            bounds,
            visibility,
        };
        let effects = engine.handle(input, &field, &layout);
        if let Some(selection) = effects.selection {
            self.select(selection, window, cx);
        }
        if effects.request_keyboard {
            window.focus(&self.focus_handle, cx);
            // Reopens a dismissed keyboard: Android shows it when the field gains focus, not on later taps. A
            // read-only field takes focus for its selection, never a keyboard.
            if self.editing.edits() {
                window.request_virtual_keyboard();
            }
        }
        if let Some(haptic) = effects.haptic {
            window.perform_haptic(haptic);
        }
        cx.notify();
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editing.selects() {
            return;
        }
        cx.stop_propagation();
        if self.selection_ui.is_some() {
            let device = element::pointer_device(window);
            let input = match event.button {
                MouseButton::Left => Input::Down {
                    position: event.position,
                    device,
                    tap_count: event.click_count,
                    shift: event.modifiers.shift,
                    touch_slop: window.gesture_tuning().touch_slop,
                },
                MouseButton::Right => Input::SecondaryTap {
                    position: event.position,
                    device,
                },
                // Only the left and right buttons are listened to.
                MouseButton::Middle | MouseButton::Navigate(_) => return,
            };
            return self.selection_input(input, window, cx);
        }
        // iOS: UIKit selects; a tap only places the caret.
        window.focus(&self.focus_handle, cx);
        if self.editing.edits() {
            window.request_virtual_keyboard();
        }
        let offset = match &self.last_bounds {
            Some(bounds) => self.layout(*bounds).position_for_point(event.position),
            None => self.content.len(),
        };
        self.move_to(offset, window, cx);
    }

    /// The last drawn line as the selection engine's layout.
    fn layout(&self, bounds: gpui::Bounds<Pixels>) -> ShapedField<'_> {
        ShapedField {
            content: &self.content,
            line: self.last_layout.as_ref(),
            bounds,
            visibility: self.visibility(),
        }
    }

    /// Nothing obscured is copied (Flutter's `copyEnabled`).
    fn copy(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.visibility() == TextVisibility::Plain {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected()].to_string(),
            ));
        }
    }

    fn cut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.edits() && self.visibility() == TextVisibility::Plain {
            self.copy(window, cx);
            self.edit(None, "", Mark::Commit, window, cx);
            window.notify_text_input_changed(&self.focus_handle);
        }
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.edit(None, &text, Mark::Commit, window, cx);
            window.notify_text_input_changed(&self.focus_handle);
        }
    }

    fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = Selection {
            base: 0,
            extent: self.content.len(),
        };
        self.select(all, window, cx);
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        byte_to_utf16(&self.content, range.start)..byte_to_utf16(&self.content, range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        utf16_to_byte(&self.content, range.start)..utf16_to_byte(&self.content, range.end)
    }
}

/// What each toolbar button the engine offers shows, does and changes (the engine picks which, in Flutter's order).
/// To add one: a row with its label, action and what it changes.
const TOOLBAR: [(
    parallax_ext::text_selection::ToolbarButton,
    &str,
    ToolbarAction,
    Changes,
); 4] = {
    use parallax_ext::text_selection::ToolbarButton;
    [
        (ToolbarButton::Cut, "Cut", TextField::cut, Changes::Text),
        (
            ToolbarButton::Copy,
            "Copy",
            TextField::copy,
            Changes::Nothing,
        ),
        (
            ToolbarButton::Paste,
            "Paste",
            TextField::paste,
            Changes::Text,
        ),
        (
            ToolbarButton::SelectAll,
            "Select all",
            TextField::select_all,
            Changes::Nothing,
        ),
    ]
};

/// An edit from `old` to `new`, formatted: the mask first (only once composition ends: an IME's composing text is
/// not yet what was typed), refusing text it cannot hold unless the old text was already invalid (gpui-base: never
/// trap a bad default), then the max length (Flutter's `LengthLimitingTextInputFormatter`).
fn format(
    mask: &MaskPattern,
    max_length: Option<MaxLength>,
    old: TextEditingValue,
    new: TextEditingValue,
) -> TextEditingValue {
    let new = match (mask.is_none(), new.composing.is_some()) {
        (true, _) | (false, true) => new,
        (false, false) if !mask.is_valid(&new.text) && mask.is_valid(&old.text) => {
            return old;
        }
        (false, false) => {
            let masked = mask.mask(&new.text).to_string();
            // The caret keeps its place after what was typed, moved by what the mask added or took away.
            let caret = (new.selection.extent + masked.len())
                .saturating_sub(new.text.len())
                .min(masked.len());
            TextEditingValue {
                text: masked,
                selection: Selection::collapsed(caret),
                composing: None,
            }
        }
    };
    match max_length {
        Some(limit) => limit_length(old, new, limit.characters, limit.enforcement),
        None => new,
    }
}

/// A byte offset in `text` as UTF-16 units.
fn byte_to_utf16(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].encode_utf16().count()
}

/// A UTF-16 offset in `text` as a byte offset (the end of `text` past its last unit).
fn utf16_to_byte(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        if units >= offset {
            return index;
        }
        units += character.len_utf16();
    }
    text.len()
}

impl EventEmitter<TextFieldEvent> for TextField {}

/// So an app or a composite widget (a combobox) can move focus into the field.
impl gpui::Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected()),
            reversed: self.selection.extent < self.selection.base,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editing.selects() {
            return;
        }
        let range = self.range_from_utf16(&range_utf16);
        let selection = Selection {
            base: range.start,
            extent: range.end,
        };
        self.select(selection, window, cx);
        self.selection_input(Input::Typed, window, cx);
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(range_utf16, new_text, Mark::Commit, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(
            range_utf16,
            new_text,
            Mark::Compose(new_selected_utf16),
            window,
            cx,
        );
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: gpui::Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        // An empty field has no shaped line: its caret is at the start (the IME and autofill still need a rect).
        let layout = self.layout(bounds);
        Some(gpui::Bounds::from_corners(
            gpui::point(bounds.left() + layout.x(range.start), bounds.top()),
            gpui::point(bounds.left() + layout.x(range.end), bounds.bottom()),
        ))
    }

    /// A read-only or disabled field takes no typing: the platform opens no keyboard for it.
    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.editing.edits()
    }

    fn text_input_configuration(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> TextInputConfiguration {
        self.configuration.clone()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        bounds.localize(&point)?;
        self.last_layout.as_ref()?;
        let index = self.layout(bounds).position_for_point(point);
        Some(byte_to_utf16(&self.content, index))
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = look::tokens(cx, self.editing);
        let scale = cx.text_scale_factor();
        let focused = self.focus_handle.is_focused(window);
        let editing = self.editing;
        let mut field = div()
            .id(ElementId::Name(self.id.clone()))
            .accessibility_id(self.id.clone());
        if let Some(label) = &self.label {
            field = field.aria_label(label.clone());
        }
        if !self.placeholder.is_empty() {
            field = field.aria_placeholder(self.placeholder.clone());
        }
        // `text_field_a11y` gives it its role, value (masked when secure), text runs, selection and editing state,
        // and takes a screen reader's edits.
        let field = field.text_field_a11y(self, Lines::Single, editing, window, cx);
        let field = if editing.selects() {
            field
                .key_context("TextField")
                .track_focus(&self.focus_handle)
                .cursor(CursorStyle::IBeam)
                .on_action(cx.listener(|this, _: &Backspace, window, cx| {
                    this.delete_towards(Self::previous_boundary, window, cx)
                }))
                .on_action(cx.listener(|this, _: &Delete, window, cx| {
                    this.delete_towards(Self::next_boundary, window, cx)
                }))
                .on_action(cx.listener(|this, _: &Left, window, cx| {
                    let to = this.previous_boundary(this.selection.extent);
                    this.move_to(to, window, cx)
                }))
                .on_action(cx.listener(|this, _: &Right, window, cx| {
                    let to = this.next_boundary(this.selection.extent);
                    this.move_to(to, window, cx)
                }))
                .on_action(cx.listener(|this, _: &Home, window, cx| this.move_to(0, window, cx)))
                .on_action(cx.listener(|this, _: &End, window, cx| {
                    this.move_to(this.content.len(), window, cx)
                }))
                .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                    this.select_all(window, cx);
                    this.selection_input(Input::Typed, window, cx);
                }))
                .on_action(cx.listener(|_, _: &Submit, _, cx| cx.emit(TextFieldEvent::Submit)))
                .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
        } else {
            field
        };
        let leading = self.leading.as_ref().map(|slot| slot(window, cx));
        let trailing = self.trailing.as_ref().map(|slot| slot(window, cx));
        field
            .w_full()
            .flex()
            .items_center()
            .min_h(look.height)
            .px(look.padding)
            .border(look.border_width)
            .border_color(if focused {
                look.focus_ring
            } else {
                look.border
            })
            .rounded(look.radius)
            .bg(look.surface)
            .text_color(look.on_surface)
            .text_size(px(f32::from(look.text_size) * scale))
            .children(leading)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(TextElement { field: cx.entity() }),
            )
            .children(trailing)
    }
}
