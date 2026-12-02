// Ported from flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/label_and_value.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7), and the `computeDomSemanticsLabel` tests of
// test/engine/semantics/semantics_test.dart (`labels` group). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! Labels and values: how a node's label reaches the screen reader (`aria-label`, a DOM text node, or a span sized to
//! the node), and its hint as `aria-description`.
//!
//! Flutter joins a node's value to its label ("Bluetooth On"): ARIA gives most roles no value. Parallax adds one
//! representation for the roles whose value ARIA reads from their content, the combo box (APG's select-only combo box:
//! the name is the label, the value the chosen option written inside it): `aria-label` for the label, the value as
//! DOM text; a combo box with children (an editable one's field shows the value) is named by its label alone.
//! Incrementables keep showing their value in their `<input>`.
//!
//! Dropped: the `aria-describedby` fallback for browsers without `aria-description` (Safari before 17.4, Firefox before
//! 119); every browser GPUI's web backend runs on has it.

/// The method used to represent a label of a leaf node in the DOM.
///
/// This is required by some screen readers and web crawlers.
///
/// Container nodes only use `aria-label`, even if `domText` is chosen. This is because screen readers treat
/// container nodes as "groups" of other nodes, and respect the `aria-label` without a `role=text`.
///
/// In many cases `aria-label` is sufficient and is preferred to `domText`, but some situations require `domText`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelRepresentation {
    /// Represents the label as an `aria-label` attribute.
    AriaLabel,
    /// Represents the label as a text node.
    DomText,
    /// Represents the label as a sized span.
    ///
    /// This representation is the most like text, but it doesn't use `role="text"`, which has issues on Safari.
    SizedSpan,
    /// Parallax's: the label as `aria-label`, the value as a text node, which a combo box's value is read from.
    AriaLabelValueAsText,
}

impl LabelRepresentation {
    /// Whether the value is joined to the label (Flutter's rule), rather than written on its own.
    fn joins_value(self) -> bool {
        match self {
            LabelRepresentation::AriaLabel
            | LabelRepresentation::DomText
            | LabelRepresentation::SizedSpan => true,
            LabelRepresentation::AriaLabelValueAsText => false,
        }
    }
}

/// Computes the final label to be assigned to the node.
///
/// The label is a concatenation of tooltip, label, hint, and value, whichever combination is present.
pub fn compute_dom_semantics_label(
    tooltip: Option<&str>,
    label: Option<&str>,
    value: Option<&str>,
) -> Option<String> {
    let label_value = compute_label_value(label, value);
    match (tooltip, label_value) {
        (None, None) => None,
        (Some(tooltip), None) => (!tooltip.is_empty()).then(|| tooltip.to_string()),
        (None, Some(label_value)) => Some(label_value),
        (Some(tooltip), Some(label_value)) => Some(format!("{tooltip}\n{label_value}")),
    }
}

fn compute_label_value(label: Option<&str>, value: Option<&str>) -> Option<String> {
    let combined_value = [label, value]
        .into_iter()
        .flatten()
        .filter(|element| !element.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!combined_value.is_empty()).then_some(combined_value)
}

#[cfg(target_family = "wasm")]
pub use self::dom::{LabelAndValue, SizedSpanResize, update_sizes};

#[cfg(target_family = "wasm")]
mod dom {
    use super::{LabelRepresentation, compute_dom_semantics_label};
    use crate::semantics::dom::{
        append, create, focus_without_scroll, remove_attribute, set_attribute, set_style,
    };
    use crate::semantics::node::SemanticsNodeUpdate;

    /// One of the three label representations, with its DOM state.
    enum Representation {
        AriaLabel {
            previous_label: Option<String>,
        },
        DomText {
            dom_text: Option<web_sys::Text>,
        },
        SizedSpan {
            dom_text: web_sys::HtmlElement,
            previous_label: Option<String>,
            previous_size: Option<(f64, f64)>,
        },
        AriaLabelValueAsText {
            previous_label: Option<String>,
            value_text: Option<web_sys::Text>,
        },
    }

    impl Representation {
        fn kind(&self) -> LabelRepresentation {
            match self {
                Representation::AriaLabel { .. } => LabelRepresentation::AriaLabel,
                Representation::DomText { .. } => LabelRepresentation::DomText,
                Representation::SizedSpan { .. } => LabelRepresentation::SizedSpan,
                Representation::AriaLabelValueAsText { .. } => {
                    LabelRepresentation::AriaLabelValueAsText
                }
            }
        }

        fn create(kind: LabelRepresentation, element: &web_sys::HtmlElement) -> Option<Self> {
            Some(match kind {
                LabelRepresentation::AriaLabel => Representation::AriaLabel {
                    previous_label: None,
                },
                LabelRepresentation::DomText => Representation::DomText { dom_text: None },
                LabelRepresentation::AriaLabelValueAsText => Representation::AriaLabelValueAsText {
                    previous_label: None,
                    value_text: None,
                },
                LabelRepresentation::SizedSpan => {
                    let document = element.owner_document()?;
                    let dom_text = create(&document, "span")?;
                    for (property, value) in [
                        ("display", "inline-block"),
                        ("white-space", "nowrap"),
                        ("transform-origin", "0 0 0"),
                        ("pointer-events", "none"),
                    ] {
                        set_style(&dom_text, property, value);
                    }
                    append(element, &dom_text);
                    Representation::SizedSpan {
                        dom_text,
                        previous_label: None,
                        previous_size: None,
                    }
                }
            })
        }

        /// Updates the label (and the value, where it is written on its own); a sized span whose label or size
        /// changed returns itself to be measured after the update (`_updateSizes`).
        fn update(
            &mut self,
            label: &str,
            value: &str,
            element: &web_sys::HtmlElement,
            size: (f64, f64),
        ) -> Option<SizedSpanResize> {
            match self {
                Representation::AriaLabel { previous_label } => {
                    if previous_label.as_deref() != Some(label) {
                        *previous_label = Some(label.to_string());
                        set_attribute(element, "aria-label", label);
                    }
                    None
                }
                Representation::DomText { dom_text } => {
                    if let Some(old) = dom_text.take() {
                        old.remove();
                    }
                    let document = element.owner_document()?;
                    let text = document.create_text_node(label);
                    append(element, &text);
                    *dom_text = Some(text);
                    set_style(element, "overflow", "hidden");
                    None
                }
                Representation::SizedSpan {
                    dom_text,
                    previous_label,
                    previous_size,
                } => {
                    let label_changed = previous_label.as_deref() != Some(label);
                    let size_changed = *previous_size != Some(size);
                    if label_changed {
                        dom_text.set_text_content(Some(label));
                    }
                    *previous_label = Some(label.to_string());
                    *previous_size = Some(size);
                    (label_changed || size_changed).then(|| SizedSpanResize {
                        dom_text: dom_text.clone(),
                        target_size: size,
                    })
                }
                Representation::AriaLabelValueAsText {
                    previous_label,
                    value_text,
                } => {
                    if previous_label.as_deref() != Some(label) {
                        *previous_label = Some(label.to_string());
                        match label.is_empty() {
                            true => remove_attribute(element, "aria-label"),
                            false => set_attribute(element, "aria-label", label),
                        }
                    }
                    match value_text {
                        Some(text) => text.set_data(value),
                        None => {
                            let text = element.owner_document()?.create_text_node(value);
                            append(element, &text);
                            *value_text = Some(text);
                        }
                    }
                    None
                }
            }
        }

        fn clean_up(&mut self, element: &web_sys::HtmlElement) {
            match self {
                Representation::AriaLabel { previous_label } => {
                    *previous_label = None;
                    remove_attribute(element, "aria-label");
                }
                Representation::DomText { dom_text } => {
                    if let Some(text) = dom_text.take() {
                        text.remove();
                    }
                    set_style(element, "overflow", "visible");
                }
                Representation::SizedSpan { dom_text, .. } => dom_text.remove(),
                Representation::AriaLabelValueAsText {
                    previous_label,
                    value_text,
                } => {
                    *previous_label = None;
                    remove_attribute(element, "aria-label");
                    if let Some(text) = value_text.take() {
                        text.remove();
                    }
                }
            }
        }
    }

    /// A sized span to scale to its node's size once every node is updated.
    pub struct SizedSpanResize {
        dom_text: web_sys::HtmlElement,
        target_size: (f64, f64),
    }

    /// `_updateSizes`: measures every queued span in one layout pass (all made `inline` first, so the browser lays
    /// them out once), then scales each to its node's size.
    pub fn update_sizes(queue: Vec<SizedSpanResize>) {
        for update in &queue {
            set_style(&update.dom_text, "display", "inline");
        }
        let measurements: Vec<(f64, f64)> = queue
            .iter()
            .map(|update| {
                (
                    f64::from(update.dom_text.offset_width()),
                    f64::from(update.dom_text.offset_height()),
                )
            })
            .collect();
        for (update, (dom_width, dom_height)) in queue.iter().zip(measurements) {
            set_style(&update.dom_text, "display", "inline-block");
            if dom_width < 1.0 && dom_height < 1.0 {
                // Don't bother scaling if the DOM size is zero (the label is empty or the span is detached).
                set_style(&update.dom_text, "transform", "");
            } else {
                let scale_x = update.target_size.0 / dom_width;
                let scale_y = update.target_size.1 / dom_height;
                set_style(
                    &update.dom_text,
                    "transform",
                    &format!("scale({scale_x}, {scale_y})"),
                );
            }
        }
    }

    /// Renders the label for a `SemanticsObject` that can be scanned by screen readers, web crawlers, and other
    /// automated agents.
    pub struct LabelAndValue {
        pub preferred_representation: LabelRepresentation,
        representation: Option<Representation>,
    }

    impl LabelAndValue {
        pub fn new(preferred_representation: LabelRepresentation) -> Self {
            Self {
                preferred_representation,
                representation: None,
            }
        }

        pub fn update(
            &mut self,
            node: &SemanticsNodeUpdate,
            element: &web_sys::HtmlElement,
        ) -> Option<SizedSpanResize> {
            let kind = self.effective_kind(node);
            let value = (!node.is_incrementable()).then_some(node.value.as_str());
            // The preferred representation decides whether the value joins the label: a combo box with children (an
            // editable one's field, which shows the value itself) keeps its label alone as a container.
            let (label, value) = match (self.preferred_representation.joins_value(), kind) {
                (true, _) => (computed_label(node, value), ""),
                (false, LabelRepresentation::AriaLabelValueAsText) => {
                    (computed_label(node, None), value.unwrap_or_default())
                }
                (false, _) => (computed_label(node, None), ""),
            };
            if label.is_none() && value.is_empty() {
                self.clean_up_dom(element);
                return None;
            }
            let label = label.unwrap_or_default();
            let resize = self.effective_representation(kind, element)?.update(
                &label,
                value,
                element,
                (node.rect.width(), node.rect.height()),
            );
            update_hint_description(node.hint.as_str(), element);
            resize
        }

        /// Selects the representation: a container's label is always `aria-label`.
        fn effective_kind(&self, node: &SemanticsNodeUpdate) -> LabelRepresentation {
            match node.has_children() {
                true => LabelRepresentation::AriaLabel,
                false => self.preferred_representation,
            }
        }

        fn effective_representation(
            &mut self,
            effective: LabelRepresentation,
            element: &web_sys::HtmlElement,
        ) -> Option<&mut Representation> {
            if self.representation.as_ref().map(Representation::kind) != Some(effective) {
                if let Some(mut old) = self.representation.take() {
                    old.clean_up(element);
                }
                self.representation = Representation::create(effective, element);
            }
            self.representation.as_mut()
        }

        /// `focusAsRouteDefault`: moves the accessibility focus to the element that carries the label (its
        /// `focusTarget`: a sized span's span, else the node's element), assuming the node is not focusable. Plain
        /// text takes focus only for the screen reader: `tabindex="-1"`.
        pub fn focus_as_route_default(&self, element: &web_sys::HtmlElement) {
            let target = match &self.representation {
                Some(Representation::SizedSpan { dom_text, .. }) => dom_text,
                Some(
                    Representation::AriaLabel { .. }
                    | Representation::DomText { .. }
                    | Representation::AriaLabelValueAsText { .. },
                )
                | None => element,
            };
            target.set_tab_index(-1);
            focus_without_scroll(target);
        }

        pub fn clean_up_dom(&mut self, element: &web_sys::HtmlElement) {
            remove_attribute(element, "aria-description");
            if let Some(mut representation) = self.representation.take() {
                representation.clean_up(element);
            }
        }
    }

    /// The tooltip, label and `value` (none for an incrementable, which shows its value itself, in its `<input>`,
    /// nor where the value is written on its own).
    fn computed_label(node: &SemanticsNodeUpdate, value: Option<&str>) -> Option<String> {
        let present = |text: &str| (!text.is_empty()).then_some(text.to_string());
        compute_dom_semantics_label(
            present(&node.tooltip).as_deref(),
            present(&node.label).as_deref(),
            value.and_then(present).as_deref(),
        )
    }

    fn update_hint_description(hint: &str, element: &web_sys::HtmlElement) {
        if hint.trim().is_empty() {
            remove_attribute(element, "aria-description");
        } else {
            set_attribute(element, "aria-description", hint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::compute_dom_semantics_label;

    /// `computeDomSemanticsLabel combines tooltip, label, and value` and `... collapses empty labels to null`:
    /// (tooltip, label, value) → label.
    #[test]
    fn compute_dom_semantics_label_rows() {
        type Row = (
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
        );
        let rows: [Row; 13] = [
            (Some("tooltip"), None, None, Some("tooltip")),
            (None, Some("label"), None, Some("label")),
            (None, None, Some("value"), Some("value")),
            (
                Some("tooltip"),
                Some("label"),
                Some("value"),
                Some("tooltip\nlabel value"),
            ),
            (Some("tooltip"), None, Some("value"), Some("tooltip\nvalue")),
            (Some("tooltip"), Some("label"), None, Some("tooltip\nlabel")),
            (None, None, None, None),
            (Some(""), None, None, None),
            (None, Some(""), None, None),
            (None, None, Some(""), None),
            (Some(""), Some(""), Some(""), None),
            (Some(""), None, Some(""), None),
            (Some(""), Some(""), None, None),
        ];
        for (tooltip, label, value, expected) in rows {
            assert_eq!(
                compute_dom_semantics_label(tooltip, label, value).as_deref(),
                expected,
                "{tooltip:?} {label:?} {value:?}"
            );
        }
    }
}
