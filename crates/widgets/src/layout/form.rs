// Ported from longbridge/gpui-kit (formerly gpui-component) crates/component/src/form/form.rs and field.rs @ 57db94a.
// Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
// The help-text rule is ported from adobe/react-spectrum packages/@adobe/react-spectrum/src/label/HelpText.tsx and
// Field.tsx, and packages/react-aria/src/label/useField.ts @ 0621b6d. Copyright 2020 Adobe. Apache-2.0, see
// third_party/react-aria/LICENSE.
//
// gpui-component's field: a label (with a danger-coloured `*` when required) beside or above the control, its width
// shared by every row in the side layout, the control filling the rest (`flex_1`, `min_w_0`), the description under
// the control, indented by the label's width beside it; a label-less row keeps the indent. React Spectrum's
// `HelpText`: an error message, while the field is invalid, shows in place of the description; `useField` describes
// the field by both (`aria-describedby`), and the required marker stays out of the name
// (`includeNecessityIndicatorInAccessibilityName` false). Changed: gpui-component's fixed `label_width(140)` and
// caller-chosen axis become the widest label, measured and capped, and the form's own size class (SwiftUI's
// `LabeledContent` "automatically adapts to its container"; `ColumnsFormStyle`'s label column beside a value column,
// developer.apple.com/documentation/swiftui; no code). Dropped: the field grid's columns and spans, `label_fn`, the
// `Sizable` sizes (spacing steps instead), visibility. `useField`'s ids become `accessibility_id`s and its
// `aria-labelledby` / `aria-describedby` patch 0109's `aria_labelled_by` / `aria_described_by`.

use gpui::{
    AnyElement, App, ElementId, Font, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled as _, TextRun,
    Window, div, prelude::FluentBuilder as _, px,
};

use super::{HStack, VStack};
use crate::ActiveTheme as _;
use crate::adaptive::{AvailableWidth, SizeClass, SizeClassLayout};
use crate::reveal::reveal_message;
use crate::space::Space;
use crate::surface::SurfaceTier;
use crate::typography::Text;

/// The form's look values, in `theme.layout.form`. Precedence: [`Form::tokens`] > these > the derived default
/// ([`LayoutTokens::derive`](super::LayoutTokens::derive)).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct FormTokens {
    /// Between rows: [`Space::Group`]. A row is a group (label, control, help line), so the gap between rows is one
    /// step above `part_gap` inside a row (the Law of Proximity holds with help lines).
    pub row_gap: Space,
    /// Between the label column and the control column, side by side: [`Space::Group`], a gutter as wide as the row
    /// gap, so labels and controls read as one grid.
    pub column_gap: Space,
    /// Inside a row: label above control, control above its help line: [`Space::Tight`], the parts of one item.
    pub part_gap: Space,
    /// Between the last row and the footer: [`Space::Section`], one step above `row_gap` (actions are their own
    /// group).
    pub footer_gap: Space,
    /// The most of the form's width the label column takes: 1/φ² (0.382), so the controls keep the larger golden
    /// part. A longer label wraps.
    pub label_max_share: f32,
    /// The height of a control's first row, whose shared first baseline a label beside it sits on: T = 44, the
    /// generic controls' height (`ElasticBase::target`); see docs/widgets-fluid.md.
    pub control_row: Pixels,
    /// Where labels sit in their column.
    pub label_align: LabelAlign,
}

impl FormTokens {
    /// The derived defaults (each field's doc gives its reason).
    pub fn derive() -> Self {
        Self {
            row_gap: Space::Group,
            column_gap: Space::Group,
            part_gap: Space::Tight,
            footer_gap: Space::Section,
            label_max_share: 1. / (std::f32::consts::GOLDEN_RATIO * std::f32::consts::GOLDEN_RATIO),
            control_row: px(crate::slider::elastic::ElasticBase::DEFAULT.target),
            label_align: LabelAlign::Start,
        }
    }
}

/// Where a label sits in the label column, in reading direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LabelAlign {
    /// Against the column's start (gpui-component, React Spectrum's default `labelAlign`).
    Start,
    /// Against the column's end, next to its control (SwiftUI's `ColumnsFormStyle`, macOS forms).
    End,
}

/// Where a row's label goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// In a shared column beside the control.
    Beside,
    /// Over the control.
    Above,
}

/// The form's own size class → where labels go: above on a compact width (a phone, a narrow pane), beside from
/// medium up. Change a row to change the collapse.
fn placement(class: SizeClass) -> Placement {
    match class {
        SizeClass::Compact => Placement::Above,
        SizeClass::Medium | SizeClass::Expanded => Placement::Beside,
    }
}

/// What a [`FormRow`] tells its control ([`FormRow::field`]): the `accessibility_id`s of the row's visible label and
/// shown message line, and the row's state. React Aria `useField`'s field props.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct FormLink {
    /// The visible label's id: the control's `aria_labelled_by`. `None`: the row has no label.
    pub labelled_by: Option<SharedString>,
    /// The shown help line's or error's id: the control's `aria_described_by`. `None`: nothing shows.
    pub described_by: Option<SharedString>,
    /// That line's text, also as `aria_description`: AccessKit 0.24's desktop and mobile adapters read no
    /// described-by relation.
    pub description: Option<SharedString>,
    /// The row shows an error.
    pub invalid: bool,
    /// The row is required.
    pub required: bool,
}

impl FormLink {
    /// Puts the link on `element`'s node.
    pub fn apply<E: StatefulInteractiveElement>(self, element: E) -> E {
        let element = match self.labelled_by {
            Some(id) => element.aria_labelled_by(id),
            None => element,
        };
        let element = match self.described_by {
            Some(id) => element.aria_described_by(id),
            None => element,
        };
        let element = match self.description {
            Some(text) => element.aria_description(text),
            None => element,
        };
        element
            .aria_invalid(self.invalid)
            .aria_required(self.required)
    }
}

/// A control that takes its form row's [`FormLink`] onto its own node and drops what the row draws for it (its own
/// helper room), so [`FormRow::field`] needs no group around it. The generic and elastic text fields implement it.
pub trait FormControl: IntoElement + 'static {
    /// This control, wired to its row.
    fn form_link(self, link: FormLink) -> Self;
}

/// A row's control.
enum RowControl {
    /// Any element ([`FormRow::new`]): a group node around it carries the row's link.
    Any(AnyElement),
    /// A [`FormControl`] ([`FormRow::field`]): it carries the link itself.
    Linked(Box<dyn FnOnce(FormLink) -> AnyElement>),
}

/// One row of a [`Form`]: a label, a control, an optional help line and error, and whether it is required.
pub struct FormRow {
    label: SharedString,
    control: RowControl,
    help: Option<SharedString>,
    error: Option<SharedString>,
    required: bool,
}

impl FormRow {
    /// `label` for `control`, any element: a group node around it is named by the label and described by the
    /// shown line. An empty label draws none (a check box carrying its own) and keeps the indent beside. For a
    /// [`FormControl`], [`field`](Self::field) puts them on the control itself.
    pub fn new(label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self::with(label.into(), RowControl::Any(control.into_any_element()))
    }

    /// `label` for `control`, a [`FormControl`] (the generic text field): the label names the control and the
    /// shown line describes it on its own node, its invalid look follows the row's error, and it keeps no empty
    /// helper room under it.
    pub fn field(label: impl Into<SharedString>, control: impl FormControl) -> Self {
        let control = RowControl::Linked(Box::new(move |link| {
            control.form_link(link).into_any_element()
        }));
        Self::with(label.into(), control)
    }

    fn with(label: SharedString, control: RowControl) -> Self {
        Self {
            label,
            control,
            help: None,
            error: None,
            required: false,
        }
    }

    /// A muted line under the control: what to enter, why it is asked.
    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// The error, while the value is invalid: shown in place of the help line, in the danger colour, and the
    /// control is reported invalid. `None`: valid.
    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.error = error;
        self
    }

    /// Required: a `*` after the label, and the control is reported required.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }
}

/// Labelled rows that lay themselves out for the width the form is given: labels in a shared column beside the
/// controls (as wide as the widest label, capped) from a medium width up, above the controls on a compact one. App
/// code never branches on width.
///
/// ```ignore
/// Form::new("sign-up")
///     .row(FormRow::new("Email", generic::TextField::new("email", &self.email)).required(true)
///         .help("We never share it.").error(self.email_error.clone()))
///     .footer(generic::Button::new("create", "Create account"))
/// ```
#[derive(IntoElement)]
pub struct Form {
    id: ElementId,
    rows: Vec<FormRow>,
    footer: Option<AnyElement>,
    tokens: Option<FormTokens>,
    tier: SurfaceTier,
}

impl Form {
    /// An empty form keyed `id` (keeps its measured width; unique among its siblings).
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            rows: Vec::new(),
            footer: None,
            tokens: None,
            tier: SurfaceTier::Ground,
        }
    }

    /// Adds a row.
    pub fn row(mut self, row: FormRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Adds rows.
    pub fn rows(mut self, rows: impl IntoIterator<Item = FormRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// The actions under the rows (a submit button): at the start of the control column beside, as wide as it is; full width above.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// The tier the form sits on (inside a card or sheet, its inner tier): its labels, help lines and errors keep
    /// their contrast against it.
    pub fn tier(mut self, tier: SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// This form's look values, over the theme's.
    pub fn tokens(mut self, tokens: FormTokens) -> Self {
        self.tokens = Some(tokens);
        self
    }

    fn build(self, available: AvailableWidth, window: &mut Window, cx: &mut App) -> AnyElement {
        let theme = cx.theme();
        let t = self.tokens.unwrap_or(theme.layout.form);
        let (danger, body) = (theme.colors.danger, theme.text.body);
        let open = theme.motion.open.clone();
        let scale = window.scale_factor();
        let text_size = body.size * cx.text_scale_factor();
        let placement = placement(available.size_class);

        // The label column: the widest label (and its marker), measured in the font it is drawn in, at most
        // `label_max_share` of the form, on whole device pixels so no label wraps by rounding.
        let mut font: Font = window.text_style().font();
        if let Some(family) = theme.text.font_family.clone() {
            font.family = family;
        }
        font.weight = body.weight;
        let inline = Space::Inline.px(window, cx);
        let part_gap = t.part_gap.px(window, cx);
        let width_of = |text: SharedString, window: &mut Window| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: danger,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text, text_size, &[run], None)
                .width
        };
        let marker = width_of("*".into(), window) + inline;
        let widest = self
            .rows
            .iter()
            .filter(|row| !row.label.is_empty())
            .map(|row| {
                width_of(row.label.clone(), window) + if row.required { marker } else { px(0.) }
            })
            .fold(px(0.), Pixels::max);
        let label_w = px(((widest.min(available.width * t.label_max_share)) * scale)
            .as_f32()
            .ceil()
            / scale);
        // A label beside its control sits on the control row's shared first baseline (docs/widgets-fluid.md): the
        // label is cap-trimmed (its box starts at its caps), so its top is that baseline less a cap height.
        let cap = {
            let ts = window.text_system();
            f32::from(ts.cap_height(ts.resolve_font(&font), text_size))
        };
        let label_top =
            px(crate::capsize::first_baseline(0., f32::from(t.control_row), cap, scale) - cap);

        // Label and message ids, unique in the window as the form's id is: `useField`'s generated ids.
        let form_name = self.id.to_string();
        let tier = self.tier;
        let rows = self.rows.into_iter().enumerate().map(|(ix, row)| {
            // React Spectrum's HelpText: the error, while there is one, in place of the help line.
            let message = row.error.clone().or(row.help.clone());
            let help_id = SharedString::from(format!("{form_name}-help-{ix}"));
            let help = reveal_message(
                ("form-help-room", ix),
                message.clone().map(|text| (text, row.error.is_some())),
                open.clone(),
                |(text, error)| {
                    let line = div()
                        .id(("form-help", ix))
                        .role(Role::Label)
                        .accessibility_id(help_id.clone())
                        .aria_value(text.clone())
                        .child(
                            Text::caption(text)
                                .tier(tier)
                                .when(error, |this| this.text_color(danger)),
                        );
                    div().pt(part_gap).child(line).into_any_element()
                },
                window,
                cx,
            );
            let labelled = !row.label.is_empty();
            let wraps = width_of(row.label.clone(), window)
                + if row.required { marker } else { px(0.) }
                > label_w;
            let label_id = SharedString::from(format!("{form_name}-label-{ix}"));
            let label = labelled.then(|| {
                // Its value is the name the control takes; the `*` stays out of it.
                let line = HStack::new(Space::Inline)
                    .items_start()
                    .when(t.label_align == LabelAlign::End, |this| this.justify_end())
                    .child(label_text(row.label.clone(), placement).tier(tier))
                    .when(row.required, |this| {
                        this.child(
                            label_text("*".into(), placement)
                                .tier(tier)
                                .text_color(danger),
                        )
                    });
                div()
                    .id(("form-label", ix))
                    .role(Role::Label)
                    .accessibility_id(label_id.clone())
                    .aria_value(row.label.clone())
                    .child(line)
            });
            let link = FormLink {
                labelled_by: labelled.then_some(label_id),
                described_by: message.is_some().then_some(help_id),
                description: message,
                invalid: row.error.is_some(),
                required: row.required,
            };
            // One id path in both layouts, so the control keeps its state when the form collapses. Any element
            // takes the link on a group node around it; a `FormControl` on its own node.
            let wrapper = div()
                .id(("form-row", ix))
                .flex()
                .flex_col()
                .items_start()
                .w_full();
            let control = match row.control {
                RowControl::Any(control) => link.apply(wrapper.role(Role::Group)).child(control),
                RowControl::Linked(control) => wrapper.child(control(link)),
            };
            match placement {
                // The label is as tall as the control up to its first row, its caps in the middle, so it stands on a
                // field's baseline however tall the field is drawn. A label that wraps starts on a `control_row`'s.
                Placement::Beside => div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(
                        HStack::new(t.column_gap)
                            .items_stretch()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .w(label_w)
                                    .map(|this| match wraps {
                                        true => this.pt(label_top),
                                        false => {
                                            this.max_h(px(t.control_row.into())).justify_center()
                                        }
                                    })
                                    .children(label),
                            )
                            .child(div().flex().flex_col().flex_1().min_w_0().child(control)),
                    )
                    .child(
                        HStack::new(t.column_gap)
                            .child(div().flex_none().w(label_w))
                            .child(div().flex_1().min_w_0().children(help)),
                    )
                    .into_any_element(),
                Placement::Above => VStack::new(t.part_gap)
                    .children(label)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .child(control)
                            .children(help),
                    )
                    .into_any_element(),
            }
        });
        let footer = self.footer.map(|footer| match placement {
            Placement::Beside => HStack::new(t.column_gap)
                .items_start()
                .child(div().flex_none().w(label_w))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .flex_1()
                        .min_w_0()
                        .child(footer),
                )
                .into_any_element(),
            Placement::Above => footer,
        });
        // The form's id scopes its rows' ids, so two forms side by side keep theirs apart. A form landmark.
        div()
            .id(self.id)
            .role(Role::Form)
            .w_full()
            .child(
                VStack::new(t.footer_gap)
                    .child(VStack::new(t.row_gap).children(rows))
                    .children(footer),
            )
            .into_any_element()
    }
}

impl RenderOnce for Form {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        SizeClassLayout::new(self.id.clone(), move |available, window, cx| {
            self.build(available, window, cx)
        })
    }
}

/// A label's text: cap-trimmed beside its control, so it sits on the control's first baseline; a plain line above.
fn label_text(text: SharedString, placement: Placement) -> Text {
    match placement {
        Placement::Beside => Text::body(text).cap_trimmed(),
        Placement::Above => Text::body(text),
    }
}
