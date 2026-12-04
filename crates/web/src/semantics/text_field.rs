// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/text_field.dart
// (`SemanticTextField`, `SemanticsTextEditingStrategy`) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright
// 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Text fields: an `<input>` (`<textarea>` when multi-line) in the node's element, which screen readers find, read
//! and focus. Editing itself happens in gpui_web's IME mirror, the element GPUI's text input already runs through
//! (IMEs, software keyboards, composition): while a field has GPUI's focus, the strategy hands DOM focus to the
//! mirror and labels it as the field, and the field's element `aria-owns` it, so the screen reader edits the mirror
//! in the field's place. Flutter's strategy instead makes the semantics `<input>` the editing element.
//!
//! Dropped: the editing strategy's own editing (`enable`, `addEventHandlers`, the `input` / `selectionchange` /
//! `keydown` handlers, the editing state, autofill forms, the framework's style; the mirror has them), the blur rule
//! (the field deactivates when GPUI's focus leaves it), `hitTestBehavior`. Added: the mirror also takes the field's
//! [`ARIA_STATES`] and `aria-expanded` (a combobox's field keeps DOM focus while its listbox's option is active). Changed: the `<input>`'s value is the node's value unless the field
//! is obscured (Flutter leaves every one empty, flutter#147200), and its font is 16 px everywhere (`_applyIosMinimumFontSize`: invisible, and
//! no framework style ever comes).

use super::dom::{
    DomIds, Listener, focus_without_scroll, remove_attribute, set_attribute, set_style,
};
use super::node::{
    SemanticsAction, SemanticsInputType, SemanticsNodeUpdate, SemanticsRole, Tristate,
};
use super::object::{Dirty, Field};
use super::owner::{PostUpdate, UpdateCx};
use super::roles::{ARIA_STATES, AttributeRow, write_attributes};
use gpui::accesskit::NodeId;
use std::cell::RefCell;
use wasm_bindgen::JsCast;

/// The `id` the mirror gets while it edits a field in a page with one window.
#[deprecated(
    since = "0.6.2",
    note = "ids name their window: `DomIds::editing_element`"
)]
pub const EDITING_ELEMENT_ID: &str = "px-text-editing-element";

/// The smallest font size that does not make iOS zoom the page when it focuses an editable element.
const IOS_MINIMUM_EDITABLE_FONT_SIZE: &str = "16px";

/// The attributes a field puts on its `<input>` and, while it is active, on the mirror (which clears them after),
/// besides the `id` and the [`ARIA_STATES`]: name → value from the node, `None` removes it. Flutter's label,
/// description (the hint, so validation errors passed as hints are read) and required state; Parallax's
/// `aria-expanded` (a combobox's field, whose popup the mirror must announce) and `role="combobox"` (an editable
/// combo box, APG's: the role on the input). Add a row to forward another.
const FIELD_ATTRIBUTES: [AttributeRow; 5] = [
    ("role", |n, _| {
        (n.role == SemanticsRole::ComboBox).then(|| "combobox".to_string())
    }),
    ("aria-label", |n, _| n.has_label().then(|| n.label.clone())),
    ("aria-description", |n, _| {
        (!n.hint.trim().is_empty()).then(|| n.hint.clone())
    }),
    ("aria-required", |n, _| tristate(n.flags.is_required)),
    ("aria-expanded", |n, _| tristate(n.flags.is_expanded)),
];

/// A flag Flutter may have no opinion on, as an ARIA boolean.
fn tristate(value: Tristate) -> Option<String> {
    match value {
        Tristate::None => None,
        Tristate::IsTrue => Some("true".into()),
        Tristate::IsFalse => Some("false".into()),
    }
}

/// Every attribute the mirror takes from its field, with its value.
type MirrorAttributes = Vec<(&'static str, Option<String>)>;

/// The names and values of `FIELD_ATTRIBUTES` and `ARIA_STATES` for `node`.
fn mirror_attributes(node: &SemanticsNodeUpdate, ids: &DomIds) -> MirrorAttributes {
    FIELD_ATTRIBUTES
        .iter()
        .chain(ARIA_STATES.iter())
        .map(|(name, value)| (*name, value(node, ids)))
        .collect()
}

/// The field whose editing the mirror is doing.
struct ActiveTextField {
    id: NodeId,
    element: web_sys::HtmlElement,
    editable_element: web_sys::HtmlElement,
}

/// Text editing used by accessibility mode: which field the IME mirror edits.
pub struct SemanticsTextEditingStrategy {
    /// gpui_web's key target, the mirror's container (patch 0077); the mirror is its element child, which the
    /// mirror swaps for a password field (patch 0085 keeps the attributes on the swap).
    mirror_container: web_sys::EventTarget,
    /// The text field whose DOM element is currently used for editing. If none, no editing takes place.
    active_text_field: RefCell<Option<ActiveTextField>>,
    /// The window's element ids: the mirror's while it edits.
    ids: DomIds,
}

impl SemanticsTextEditingStrategy {
    /// A strategy whose ids name no window (`DomIds::unscoped`).
    pub fn new(mirror_container: web_sys::EventTarget) -> Self {
        Self::for_window(mirror_container, DomIds::unscoped())
    }

    /// A strategy for one of a page's windows, whose ids name it.
    pub fn for_window(mirror_container: web_sys::EventTarget, ids: DomIds) -> Self {
        Self {
            mirror_container,
            active_text_field: RefCell::new(None),
            ids,
        }
    }

    fn mirror(&self) -> Option<web_sys::HtmlElement> {
        self.mirror_container
            .dyn_ref::<web_sys::Element>()?
            .first_element_child()?
            .dyn_into()
            .ok()
    }

    /// Gives DOM focus back to GPUI's IME mirror, whose keys GPUI's listeners read (after the focused semantics
    /// element was removed).
    pub fn focus_mirror(&self) {
        if let Some(mirror) = self.mirror() {
            focus_without_scroll(&mirror);
        }
    }

    /// Attaches the field to the mirror: the mirror takes its label, description and required state and DOM focus,
    /// and the field's element owns it in place of its own `<input>`.
    fn activate(&self, field: ActiveTextField, attributes: MirrorAttributes) {
        let Some(mirror) = self.mirror() else {
            return log::warn!("semantics: no IME mirror to edit the text field in");
        };
        let other = self
            .active_text_field
            .borrow()
            .as_ref()
            .map(|active| active.id)
            .filter(|id| *id != field.id);
        // Another text field is currently active. Deactivate it before switching.
        if let Some(other) = other {
            self.deactivate(other);
        }
        for (name, value) in attributes {
            match value {
                Some(value) if mirror.get_attribute(name).as_deref() != Some(&value) => {
                    set_attribute(&mirror, name, &value)
                }
                Some(_) => {}
                None => remove_attribute(&mirror, name),
            }
        }
        let editing_element = self.ids.editing_element();
        set_attribute(&mirror, "id", &editing_element);
        let document = mirror.owner_document();
        if document
            .and_then(|document| document.active_element())
            .as_ref()
            != Some(mirror.as_ref())
        {
            focus_without_scroll(&mirror);
        }
        set_attribute(&field.element, "aria-owns", &editing_element);
        // The mirror is the field now: two text boxes would read where there is one.
        field.editable_element.set_hidden(true);
        *self.active_text_field.borrow_mut() = Some(field);
    }

    /// Detaches the field from the mirror, if it is the active one: the mirror loses its labels, the field gets its
    /// own `<input>` back.
    pub fn deactivate(&self, id: NodeId) {
        let mut active = self.active_text_field.borrow_mut();
        if active.as_ref().is_none_or(|active| active.id != id) {
            return;
        }
        let Some(field) = active.take() else {
            return;
        };
        drop(active);
        if let Some(mirror) = self.mirror() {
            let names = FIELD_ATTRIBUTES.iter().chain(ARIA_STATES.iter());
            for name in names.map(|(name, _)| *name).chain(["id"]) {
                remove_attribute(&mirror, name);
            }
        }
        remove_attribute(&field.element, "aria-owns");
        field.editable_element.set_hidden(false);
    }
}

/// Attaching a field to the mirror, queued until the update is done (the mirror's focus must not move before every
/// node is in place).
pub struct ActivateTextField {
    field: ActiveTextField,
    attributes: MirrorAttributes,
}

impl ActivateTextField {
    pub fn id(&self) -> NodeId {
        self.field.id
    }

    pub fn run(self, strategy: &SemanticsTextEditingStrategy) {
        strategy.activate(self.field, self.attributes);
    }
}

/// Manages semantics objects that represent editable text fields.
pub struct TextField {
    /// The element used for editing, e.g. `<input>`, `<textarea>`, which is different from the host element.
    pub editable_element: web_sys::HtmlElement,
    _focus: Listener,
    _click: Listener,
}

impl TextField {
    /// `_initializeEditableElement`.
    pub fn new(
        node: &SemanticsNodeUpdate,
        element: &web_sys::HtmlElement,
        cx: &UpdateCx,
    ) -> Option<Self> {
        let editable_element = match node.flags.is_multiline {
            true => {
                let text_area = super::dom::create(cx.document, "textarea")?;
                if node.flags.is_obscured {
                    // -webkit-text-security is not standard, but it's the best we can do.
                    set_style(&text_area, "-webkit-text-security", "circle");
                }
                text_area
            }
            false => super::dom::create(cx.document, "input")?,
        };
        // On iOS, even though the semantic text field is transparent, the cursor and text highlighting are still
        // visible, and an autocorrect suggestion highlights text.
        editable_element.set_spellcheck(false);
        for (name, value) in [
            ("autocorrect", "off"),
            ("autocomplete", "off"),
            ("data-semantics-role", "text-field"),
        ] {
            set_attribute(&editable_element, name, value);
        }
        // `top` and `left` are intentionally set to zero here: the text field lives inside a `<px-semantics>`
        // which is already positioned using the node's rect.
        for (property, value) in [
            ("position", "absolute"),
            ("top", "0"),
            ("left", "0"),
            ("width", &format!("{}px", node.rect.width())),
            ("height", &format!("{}px", node.rect.height())),
            ("font-size", IOS_MINIMUM_EDITABLE_FONT_SIZE),
        ] {
            set_style(&editable_element, property, value);
        }
        super::dom::append(element, &editable_element);
        // IMPORTANT: because this event listener can be triggered by either or both a "focus" and a "click" DOM
        // events, this code must be idempotent.
        let (env, target) = (cx.env.clone(), node.target);
        let focus = Listener::new(&editable_element, "focus", move |_| {
            env.invoke_on_semantics_action(target, SemanticsAction::Focus, None);
        });
        let focus_target = editable_element.clone();
        let click = Listener::new(&editable_element, "click", move |_| {
            focus_without_scroll(&focus_target);
        });
        let text_field = Self {
            editable_element,
            _focus: focus,
            _click: click,
        };
        text_field.update_enabled_state(node);
        Some(text_field)
    }

    pub fn update(
        &mut self,
        node: &SemanticsNodeUpdate,
        element: &web_sys::HtmlElement,
        dirty: Dirty,
        cx: &mut UpdateCx,
    ) {
        let editable = &self.editable_element;
        self.update_enabled_state(node);
        set_style(editable, "width", &format!("{}px", node.rect.width()));
        set_style(editable, "height", &format!("{}px", node.rect.height()));
        // Label, hint as aria-description (so validation errors passed as hints are read), required state, and
        // the validation result (`updateValidationResult`'s override: on the `<input>`), with Parallax's states.
        write_attributes(editable, &FIELD_ATTRIBUTES, node, &cx.env.ids);
        write_attributes(editable, &ARIA_STATES, node, &cx.env.ids);
        self.update_input_type(node);
        if dirty.is(Field::Value) || dirty.is(Field::Flags) {
            // An obscured field's `<input>` stays empty, as Flutter's always does: no value of a password, even a
            // masked one, reaches the DOM (including when `is_obscured` toggles without the value changing).
            self.set_value(if node.flags.is_obscured {
                ""
            } else {
                &node.value
            });
        }
        if node.has_focus() && node.is_enabled() {
            cx.will_request_focus();
            cx.post
                .push(PostUpdate::ActivateTextField(ActivateTextField {
                    field: ActiveTextField {
                        id: node.id,
                        element: element.clone(),
                        editable_element: editable.clone(),
                    },
                    attributes: mirror_attributes(node, &cx.env.ids),
                }));
        } else if let Some(strategy) = &cx.env.text_editing {
            strategy.deactivate(node.id);
        }
    }

    fn update_enabled_state(&self, node: &SemanticsNodeUpdate) {
        set_disabled(&self.editable_element, !node.is_enabled());
    }

    fn set_value(&self, value: &str) {
        if let Some(input) = self.editable_element.dyn_ref::<web_sys::HtmlInputElement>() {
            input.set_value(value);
        } else if let Some(text_area) = self
            .editable_element
            .dyn_ref::<web_sys::HtmlTextAreaElement>()
        {
            text_area.set_value(value);
        }
    }

    fn update_input_type(&self, node: &SemanticsNodeUpdate) {
        // A text area can't be annotated with an input type.
        let Some(input) = self.editable_element.dyn_ref::<web_sys::HtmlInputElement>() else {
            return;
        };
        if node.flags.is_obscured {
            input.set_type("password");
            return;
        }
        // For email inputs, prefer type="text" with inputmode="email" so that browsers keep selection APIs enabled
        // while still providing email keyboards and hints.
        remove_attribute(input, "inputmode");
        remove_attribute(input, "autocapitalize");
        set_attribute(input, "autocomplete", "off");
        input.set_type("text");
        match node.input_type {
            SemanticsInputType::Search => input.set_type("search"),
            SemanticsInputType::Url => input.set_type("url"),
            SemanticsInputType::Phone => input.set_type("tel"),
            SemanticsInputType::Email => {
                set_attribute(input, "inputmode", "email");
                set_attribute(input, "autocapitalize", "none");
                set_attribute(input, "autocomplete", "email");
            }
            SemanticsInputType::None => {}
        }
    }

    /// `focusAsRouteDefault`: the `<input>` takes focus, which focuses the field in GPUI (and so the mirror).
    pub fn focus_as_route_default(&self) -> bool {
        focus_without_scroll(&self.editable_element);
        true
    }

    pub fn dispose(&mut self, id: NodeId, strategy: Option<&SemanticsTextEditingStrategy>) {
        if let Some(strategy) = strategy {
            strategy.deactivate(id);
        }
        self.editable_element.remove();
    }
}

/// `DomElementWithDisabledProperty.disabled`.
fn set_disabled(element: &web_sys::HtmlElement, disabled: bool) {
    if let Some(input) = element.dyn_ref::<web_sys::HtmlInputElement>() {
        input.set_disabled(disabled);
    } else if let Some(text_area) = element.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        text_area.set_disabled(disabled);
    }
}
