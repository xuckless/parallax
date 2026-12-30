//! A form's state: which fields were touched and changed, their validators, when their errors show, submitting, and
//! the phone keyboard's Next and Done. Opt in per form: hold a [`FormState`] over the app's [`TextField`]s and draw
//! its rows ([`FormState::row`]) in a [`Form`](super::Form). How to use it: docs/widgets-form-state.md.
//!
//! The rules are React Hook Form's (`mode` with `reValidateMode: onChange`; rules other than required pass an empty
//! value; a failed submit focuses the first field with an error), Flutter's `textInputAction` (next, then done,
//! which leaves the field) and the HTML standard's valid email address. No code is copied.

use std::rc::Rc;

use gpui::{
    App, Assertiveness, Context, Entity, EventEmitter, IntoElement, OperatingSystem,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Subscription, Task, TextInputAction,
    Window, div,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{FormControl, FormLink, FormRow};
use crate::i18n::FormText;
use crate::text_field::{Editing, TextField, TextFieldEvent};

type Now = Rc<dyn Fn(&str, &FormValues<'_>) -> Option<SharedString>>;
type Later = Rc<dyn Fn(SharedString, &mut App) -> Task<Option<SharedString>>>;

/// Every field's value, by name: what a check across fields reads. A view of the fields, not a copy.
#[derive(Clone, Copy)]
pub struct FormValues<'a> {
    fields: &'a [Field],
    cx: &'a App,
}

impl<'a> FormValues<'a> {
    /// The value of the field `name`; empty when the form has no such field.
    pub fn get(&self, name: &str) -> &'a str {
        self.fields
            .iter()
            .find(|field| field.name.as_ref() == name)
            .map(|field| field.field.read(self.cx).text())
            .unwrap_or_default()
    }
}

#[derive(Clone)]
enum Rule {
    Required,
    Now(Now),
    Later(Later),
}

/// One check of a field's value: it returns a message when the value is wrong. A field's validators run in order and
/// the first message wins; the asynchronous ones run once every other one passes.
#[derive(Clone)]
pub struct Validator(Rule);

impl Validator {
    /// A check of the field's own value.
    pub fn new(check: impl Fn(&str) -> Option<SharedString> + 'static) -> Self {
        Self::across(move |value, _| check(value))
    }

    /// A check that also reads the other fields.
    pub fn across(check: impl Fn(&str, &FormValues<'_>) -> Option<SharedString> + 'static) -> Self {
        Self(Rule::Now(Rc::new(check)))
    }

    /// An asynchronous check (a server asked whether a name is taken). An answer for a value the field no longer has
    /// is dropped, and so is its task.
    pub fn later(
        check: impl Fn(SharedString, &mut App) -> Task<Option<SharedString>> + 'static,
    ) -> Self {
        Self(Rule::Later(Rc::new(check)))
    }

    /// Not empty. It also marks the row required.
    pub fn required() -> Self {
        Self(Rule::Required)
    }

    /// At least `characters` grapheme clusters; an empty value passes.
    pub fn min_length(characters: usize) -> Self {
        Self::new(move |value| {
            let short = !value.is_empty() && value.graphemes(true).count() < characters;
            short.then(|| counted(FormText::TooShort, characters))
        })
    }

    /// At most `characters` grapheme clusters.
    pub fn max_length(characters: usize) -> Self {
        Self::new(move |value| {
            let long = value.graphemes(true).count() > characters;
            long.then(|| counted(FormText::TooLong, characters))
        })
    }

    /// An email address; an empty value passes.
    pub fn email() -> Self {
        Self::new(|value| {
            (!value.is_empty() && !is_email(value)).then(|| FormText::InvalidEmail.text().into())
        })
    }

    /// The same value as the field `other` (a password typed again).
    pub fn matches(other: impl Into<SharedString>) -> Self {
        let other = other.into();
        Self::across(move |value, values| {
            (value != values.get(&other)).then(|| FormText::NoMatch.text().into())
        })
    }
}

fn counted(message: FormText, count: usize) -> SharedString {
    message.text().replace("{count}", &count.to_string()).into()
}

/// The HTML standard's "valid email address", also letting through non-ASCII characters (internationalised mail).
fn is_email(value: &str) -> bool {
    let letter = |c: char| c.is_ascii_alphanumeric() || (!c.is_ascii() && !c.is_whitespace());
    value.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && local
                .chars()
                .all(|c| letter(c) || ".!#$%&'*+/=?^_`{|}~-".contains(c))
            && domain.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label.chars().all(|c| letter(c) || c == '-')
            })
    })
}

/// When a field's error starts to show. A submit shows every error, and an error that has shown follows the value on
/// every change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShowErrors {
    /// On the first submit.
    #[default]
    OnSubmit,
    /// When the person leaves the field.
    OnLeave,
    /// On every change.
    OnChange,
}

/// What happens to a field's error.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Trigger {
    Change,
    Leave,
}

impl ShowErrors {
    fn reveals(self, trigger: Trigger) -> bool {
        matches!(
            (self, trigger),
            (Self::OnLeave, Trigger::Leave) | (Self::OnChange, Trigger::Change)
        )
    }
}

/// The action key of a phone's keyboard, in single-line fields. Fields of several lines keep Return as a new line, and
/// desktops keep Enter as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyboardActions {
    /// The form leaves the keyboard alone.
    #[default]
    Off,
    /// Next on every field but the last, which shows Done; Done closes the keyboard.
    NextDone,
    /// As [`NextDone`](Self::NextDone), and Done also submits.
    NextDoneSubmits,
}

/// Where the form is between edits and a finished submit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormPhase {
    /// Being filled in.
    #[default]
    Editing,
    /// Submit was asked for and asynchronous checks are still out. A change returns to `Editing`.
    Checking,
    /// [`FormEvent::Submit`] was sent; [`FormState::finish`] ends it.
    Submitting,
}

/// What a form tells its app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormEvent {
    /// Every field passed: send the values, then call [`FormState::finish`].
    Submit,
}

/// One field's state ([`FormState::field_status`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldStatus {
    /// The person has left the field at least once.
    pub touched: bool,
    /// The value differs from the one the field had when it joined the form.
    pub changed: bool,
    /// What is wrong with the value now, whether or not it shows yet.
    pub error: Option<SharedString>,
}

/// The whole form's state ([`FormState::status`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FormStatus {
    /// Any field is touched.
    pub touched: bool,
    /// Any field is changed.
    pub changed: bool,
    /// No field has an error and no asynchronous check is out. A check that has not run yet counts as passing.
    pub valid: bool,
    /// Editing, checking or submitting.
    pub phase: FormPhase,
}

enum Outcome {
    /// Dropping the task cancels the check.
    Running(#[allow(dead_code)] Task<()>),
    Answered(Option<SharedString>),
}

/// An answer about one value from outside the synchronous validators: an asynchronous check's, or the app's
/// ([`FormState::set_error`]). It counts while the field has that value.
struct Check {
    value: SharedString,
    outcome: Outcome,
}

struct Field {
    name: SharedString,
    field: Entity<TextField>,
    validators: Vec<Validator>,
    initial: SharedString,
    touched: bool,
    /// Its error has started to show.
    shown: bool,
    check: Option<Check>,
    _events: Subscription,
}

/// A form's state over the app's text fields, in the order they were added. Held in an `Entity`.
#[derive(Default)]
pub struct FormState {
    fields: Vec<Field>,
    show: ShowErrors,
    keyboard: KeyboardActions,
    phase: FormPhase,
}

impl EventEmitter<FormEvent> for FormState {}

impl FormState {
    /// An empty form: errors show on submit, the keyboard is left alone.
    pub fn new() -> Self {
        Self::default()
    }

    /// When errors start to show.
    pub fn show_errors(mut self, show: ShowErrors) -> Self {
        self.show = show;
        self
    }

    /// The phone keyboard's Next and Done.
    pub fn keyboard_actions(mut self, keyboard: KeyboardActions) -> Self {
        self.keyboard = keyboard;
        self
    }

    /// Adds `field` as `name`, after the fields already added. Its value now is the one "changed" compares with. The
    /// form draws the errors: leave the field's own `invalid` unset.
    pub fn field(
        mut self,
        name: impl Into<SharedString>,
        field: &Entity<TextField>,
        validators: impl IntoIterator<Item = Validator>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let ix = self.fields.len();
        let events = cx.subscribe_in(field, window, move |form, _, event, window, cx| {
            form.heard(ix, event, window, cx)
        });
        self.fields.push(Field {
            name: name.into(),
            field: field.clone(),
            validators: validators.into_iter().collect(),
            initial: field.read(cx).text().to_owned().into(),
            touched: false,
            shown: false,
            check: None,
            _events: events,
        });
        self
    }

    /// The row of the field `name` under `label`, with its required mark and its error once that shows. Add the help
    /// line with [`FormRow::help`].
    pub fn row(&self, name: &str, label: impl Into<SharedString>, cx: &App) -> FormRow {
        let Some(ix) = self.position(name) else {
            log::error!("parallax: the form has no field `{name}`");
            return FormRow::new(label, div());
        };
        let field = &self.fields[ix];
        let required = field
            .validators
            .iter()
            .any(|validator| matches!(validator.0, Rule::Required));
        let control = Joined {
            field: field.field.clone(),
            link: FormLink::default(),
            action: self.action(ix, cx),
        };
        FormRow::field(label, control)
            .required(required)
            .error(field.shown.then(|| self.error(ix, cx)).flatten())
    }

    /// The value of the field `name`.
    pub fn value(&self, name: &str, cx: &App) -> Option<SharedString> {
        let ix = self.position(name)?;
        Some(self.text(ix, cx).to_owned().into())
    }

    /// The state of the field `name`.
    pub fn field_status(&self, name: &str, cx: &App) -> Option<FieldStatus> {
        let ix = self.position(name)?;
        let field = &self.fields[ix];
        Some(FieldStatus {
            touched: field.touched,
            changed: self.text(ix, cx) != field.initial.as_ref(),
            error: self.error(ix, cx),
        })
    }

    /// The state of the whole form.
    pub fn status(&self, cx: &App) -> FormStatus {
        let fields = 0..self.fields.len();
        FormStatus {
            touched: self.fields.iter().any(|field| field.touched),
            changed: fields
                .clone()
                .any(|ix| self.text(ix, cx) != self.fields[ix].initial.as_ref()),
            valid: fields
                .into_iter()
                .all(|ix| self.error(ix, cx).is_none() && !self.running(ix, cx)),
            phase: self.phase,
        }
    }

    /// Shows every error. When all fields pass, asynchronous checks included, sends [`FormEvent::Submit`]; else the
    /// first field with an error takes the focus, is scrolled to and its error announced. Does nothing while a submit
    /// is already on its way.
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.phase != FormPhase::Editing {
            return;
        }
        self.phase = FormPhase::Checking;
        for field in &mut self.fields {
            field.shown = true;
        }
        self.settle(window, cx);
    }

    /// The app is done with the submit, however it went.
    pub fn finish(&mut self, cx: &mut Context<Self>) {
        self.phase = FormPhase::Editing;
        cx.notify();
    }

    /// Shows `message` as the error of the field `name`: a server's answer to a submit ("This name is taken"). It
    /// holds back a submit, as any error does, until the person edits the field.
    pub fn set_error(
        &mut self,
        name: &str,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.position(name) else {
            return log::error!("parallax: the form has no field `{name}`");
        };
        let value = self.text(ix, cx).to_owned().into();
        let field = &mut self.fields[ix];
        field.shown = true;
        field.check = Some(Check {
            value,
            outcome: Outcome::Answered(Some(message.into())),
        });
        cx.notify();
    }

    /// Back to how the form began: the values the fields joined with, nothing touched, no error showing, no check or
    /// submit on its way.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = FormPhase::Editing;
        for field in &mut self.fields {
            field.touched = false;
            field.shown = false;
            field.check = None;
            let initial = field.initial.clone();
            field.field.update(cx, |field, cx| {
                if field.text() != initial.as_ref() {
                    field.set_text(&initial, window, cx);
                }
            });
        }
        cx.notify();
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.fields
            .iter()
            .position(|field| field.name.as_ref() == name)
    }

    fn text<'a>(&self, ix: usize, cx: &'a App) -> &'a str {
        self.fields[ix].field.read(cx).text()
    }

    /// A disabled field is not checked (HTML's barred from constraint validation).
    fn disabled(&self, ix: usize, cx: &App) -> bool {
        self.fields[ix].field.read(cx).editing_mode() == Editing::Disabled
    }

    /// What the synchronous validators say.
    fn error_now(&self, ix: usize, cx: &App) -> Option<SharedString> {
        if self.disabled(ix, cx) {
            return None;
        }
        let values = FormValues {
            fields: &self.fields,
            cx,
        };
        let value = self.text(ix, cx);
        self.fields[ix]
            .validators
            .iter()
            .find_map(|validator| match &validator.0 {
                Rule::Required => value.is_empty().then(|| FormText::Required.text().into()),
                Rule::Now(check) => check(value, &values),
                Rule::Later(_) => None,
            })
    }

    /// The asynchronous check of the value the field has now.
    fn check(&self, ix: usize, cx: &App) -> Option<&Outcome> {
        let check = self.fields[ix].check.as_ref()?;
        (check.value.as_ref() == self.text(ix, cx) && !self.disabled(ix, cx))
            .then_some(&check.outcome)
    }

    fn running(&self, ix: usize, cx: &App) -> bool {
        matches!(self.check(ix, cx), Some(Outcome::Running(_)))
    }

    fn error(&self, ix: usize, cx: &App) -> Option<SharedString> {
        self.error_now(ix, cx).or_else(|| match self.check(ix, cx) {
            Some(Outcome::Answered(message)) => message.clone(),
            Some(Outcome::Running(_)) | None => None,
        })
    }

    /// Starts the asynchronous checks of the field's value, unless it has them already or fails before them.
    fn start_check(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.check(ix, cx).is_some() {
            return;
        }
        let checks: Vec<Later> = self.fields[ix]
            .validators
            .iter()
            .filter_map(|validator| match &validator.0 {
                Rule::Later(check) => Some(check.clone()),
                Rule::Required | Rule::Now(_) => None,
            })
            .collect();
        if checks.is_empty() || self.disabled(ix, cx) || self.error_now(ix, cx).is_some() {
            self.fields[ix].check = None;
            return;
        }
        let value: SharedString = self.text(ix, cx).to_owned().into();
        let asked = value.clone();
        let task = cx.spawn_in(window, async move |form, cx| {
            let mut message = None;
            for check in checks {
                let Ok(task) = cx.update(|_, cx| check(asked.clone(), cx)) else {
                    return;
                };
                message = task.await;
                if message.is_some() {
                    break;
                }
            }
            // The form or its window is gone: nobody is left to tell.
            form.update_in(cx, |form, window, cx| {
                if let Some(check) = &mut form.fields[ix].check {
                    check.outcome = Outcome::Answered(message);
                }
                if form.phase == FormPhase::Checking {
                    form.settle(window, cx);
                }
                cx.notify();
            })
            .ok();
        });
        self.fields[ix].check = Some(Check {
            value,
            outcome: Outcome::Running(task),
        });
    }

    /// Moves a checking form on once no check is out.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for ix in 0..self.fields.len() {
            self.start_check(ix, window, cx);
        }
        cx.notify();
        if (0..self.fields.len()).any(|ix| self.running(ix, cx)) {
            return;
        }
        let failed = (0..self.fields.len()).find_map(|ix| Some((ix, self.error(ix, cx)?)));
        match failed {
            Some((ix, message)) => {
                self.phase = FormPhase::Editing;
                self.focus(ix, window, cx);
                window.announce(message, Assertiveness::Assertive, cx);
            }
            None => {
                self.phase = FormPhase::Submitting;
                cx.emit(FormEvent::Submit);
            }
        }
    }

    /// Focuses the field and scrolls it clear of the keyboard, also when it has the focus already.
    fn focus(&self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.fields[ix].field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.reveal_on_screen(cx);
        });
    }

    /// The next field that takes typing.
    fn next_after(&self, ix: usize, cx: &App) -> Option<usize> {
        (ix + 1..self.fields.len())
            .find(|next| self.fields[*next].field.read(cx).editing_mode() == Editing::Editable)
    }

    /// What the field's action key does: only on a phone, in a form that asked, in a single-line field.
    fn action(&self, ix: usize, cx: &App) -> Option<TextInputAction> {
        let phone = matches!(
            cx.platform_info().os,
            OperatingSystem::Ios | OperatingSystem::Android
        );
        if !phone
            || self.keyboard == KeyboardActions::Off
            || !self.fields[ix].field.read(cx).is_single_line()
        {
            return None;
        }
        Some(match self.next_after(ix, cx) {
            Some(_) => TextInputAction::Next,
            None => TextInputAction::Done,
        })
    }

    fn heard(
        &mut self,
        ix: usize,
        event: &TextFieldEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let trigger = match event {
            TextFieldEvent::Change => {
                if self.phase == FormPhase::Checking {
                    self.phase = FormPhase::Editing;
                }
                Trigger::Change
            }
            TextFieldEvent::Blur => {
                self.fields[ix].touched = true;
                Trigger::Leave
            }
            TextFieldEvent::Submit => {
                if self.action(ix, cx).is_none() {
                    return;
                }
                match self.next_after(ix, cx) {
                    Some(next) => self.focus(next, window, cx),
                    None => {
                        window.blur(cx);
                        window.dismiss_virtual_keyboard();
                        if self.keyboard == KeyboardActions::NextDoneSubmits {
                            self.submit(window, cx);
                        }
                    }
                }
                return;
            }
            TextFieldEvent::Focus | TextFieldEvent::Select(_) => return,
        };
        self.fields[ix].shown |= self.show.reveals(trigger);
        if self.fields[ix].shown {
            self.start_check(ix, window, cx);
        }
        cx.notify();
    }
}

/// A form's text field in its row: the field takes the row's link and the keyboard's action.
#[derive(IntoElement)]
struct Joined {
    field: Entity<TextField>,
    link: FormLink,
    action: Option<TextInputAction>,
}

impl FormControl for Joined {
    fn form_link(mut self, link: FormLink) -> Self {
        self.link = link;
        self
    }
}

impl RenderOnce for Joined {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.field.update(cx, |field, cx| {
            field.join_form(self.link, self.action, window, cx)
        });
        div().w_full().child(self.field)
    }
}
