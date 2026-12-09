//! The form page (`--page form`, docs/widgets-form.md): a sign-up form built from the generic value-in widgets. Its
//! labels sit in a shared column beside the controls on a wide window and above them on a compact one: resize the
//! window across 600 px to see it collapse. The email starts invalid, so its row shows an error in place of its help.

use parallax::gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, SharedString, Styled as _, Window,
};
use parallax::widgets::generic::{Button, Checkbox, Select, Switch, TextField};
use parallax::widgets::{Form, FormRow, Heading, ScrollView, Space, VStack};

use crate::Demo;

/// The sign-up form's values: the app's state, passed into the widgets each render.
pub struct SignUp {
    name: SharedString,
    email: SharedString,
    password: SharedString,
    country: Option<usize>,
    newsletter: bool,
    terms: bool,
}

impl SignUp {
    pub fn new() -> Self {
        Self {
            name: "Ada Lovelace".into(),
            email: "ada@".into(),
            password: SharedString::default(),
            country: None,
            newsletter: true,
            terms: false,
        }
    }

    /// The email's error: none while it is empty or looks like an address.
    fn email_error(&self) -> Option<SharedString> {
        let valid = self.email.is_empty()
            || self
                .email
                .split_once('@')
                .is_some_and(|(user, host)| !user.is_empty() && host.contains('.'));
        (!valid).then(|| "Enter an address like name@example.com.".into())
    }
}

/// The countries the select offers.
const COUNTRIES: [&str; 5] = ["Kenya", "Portugal", "Japan", "Canada", "New Zealand"];

pub fn draw(demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens.form;
    let form = Form::new("sign-up")
        .row(
            FormRow::field(
                "Full name",
                TextField::new("form-name", s.name.clone()).on_change(cx.listener(
                    |demo, text: &SharedString, _, cx| {
                        demo.screens.form.name = text.clone();
                        cx.notify();
                    },
                )),
            )
            .required(true),
        )
        .row(
            FormRow::field(
                "Email",
                TextField::new("form-email", s.email.clone()).on_change(cx.listener(
                    |demo, text: &SharedString, _, cx| {
                        demo.screens.form.email = text.clone();
                        cx.notify();
                    },
                )),
            )
            .required(true)
            .help("We send the confirmation here.")
            .error(s.email_error()),
        )
        .row(
            FormRow::field(
                "Password",
                TextField::new("form-password", s.password.clone()).on_change(cx.listener(
                    |demo, text: &SharedString, _, cx| {
                        demo.screens.form.password = text.clone();
                        cx.notify();
                    },
                )),
            )
            .required(true)
            .help("At least 12 characters."),
        )
        .row(
            FormRow::new(
                "Country",
                Select::new("form-country", s.country, COUNTRIES)
                    .placeholder("Choose one")
                    .on_change(cx.listener(|demo, chosen: &Option<usize>, _, cx| {
                        demo.screens.form.country = *chosen;
                        cx.notify();
                    })),
            )
            .help("Sets your currency and date format."),
        )
        .row(FormRow::new(
            "Newsletter",
            Switch::new("form-newsletter", s.newsletter).on_change(cx.listener(
                |demo, on: &bool, _, cx| {
                    demo.screens.form.newsletter = *on;
                    cx.notify();
                },
            )),
        ))
        .row(
            // No row label: the check box carries its own; the row keeps the indent beside.
            FormRow::new(
                "",
                Checkbox::new("form-terms", s.terms)
                    .label("I accept the terms")
                    .on_change(cx.listener(|demo, on: &bool, _, cx| {
                        demo.screens.form.terms = *on;
                        cx.notify();
                    })),
            )
            .required(true),
        )
        .footer(Button::new("form-create", "Create account"));
    ScrollView::new("form-page")
        .size_full()
        .child(
            VStack::new(Space::Section)
                .p(Space::Group.px(window, cx))
                .child(Heading::h2("Create an account"))
                .child(form),
        )
        .into_any_element()
}
