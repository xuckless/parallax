# Form state, checks and the phone keyboard

[layout/form_state.rs](../crates/widgets/src/layout/form_state.rs) in parallax-widgets. Part of
[forms](widgets-form.md).

Opt in per form: a `FormState` over the app's [text fields](widgets-text-field.md), in the order Next goes. A form
without one behaves as before. It keeps what was touched and changed, checks the values, and draws the rows with the
same required mark and error line as above.

```rust
use parallax::widgets::text_field::TextField;
use parallax::widgets::{Form, FormEvent, FormState, KeyboardActions, Validator};

let email = cx.new(|cx| TextField::new("email", cx));
let password = cx.new(|cx| TextField::new("password", cx));
let again = cx.new(|cx| TextField::new("again", cx));
let form = cx.new(|cx| {
    FormState::new()
        .keyboard_actions(KeyboardActions::NextDoneSubmits)
        .field("email", &email, [Validator::required(), Validator::email()], window, cx)
        .field("password", &password, [Validator::required(), Validator::min_length(8)], window, cx)
        .field("again", &again, [Validator::matches("password")], window, cx)
});
cx.observe(&form, |_, _, cx| cx.notify()).detach();
cx.subscribe(&form, |this, form, event: &FormEvent, cx| {
    // FormEvent::Submit: read form.read(cx).value("email", cx), send it, then:
    form.update(cx, |form, cx| form.finish(cx));
})
.detach();

// In render:
let state = self.form.read(cx);
Form::new("sign-up")
    .row(state.row("email", "Email", cx).help("We send the confirmation here."))
    .row(state.row("password", "Password", cx))
    .row(state.row("again", "Password again", cx))
    .footer(create_button) // its click: self.form.update(cx, |form, cx| form.submit(window, cx))
```

- **Validators:** `required`, `min_length`, `max_length`, `email`, `matches`; `new` and `across` take your own
  function (`across` reads the other fields); `later` is asynchronous and returns a `Task`. All but `required` and
  `matches` let an empty value through. An answer for a value the field no longer has is dropped with its task.
- **When errors show:** `show_errors` takes `OnSubmit` (default), `OnLeave` or `OnChange`. A submit shows all of
  them, and a shown error follows the value on every change.
- **State:** `status(cx)` has `touched`, `changed`, `valid` and `phase` (`Editing`, `Checking`, `Submitting`);
  `field_status(name, cx)` has a field's `touched`, `changed` and `error`. A disabled field is not checked.
- **A server's answer:** `set_error(name, message, cx)` before `finish(cx)` shows it on the field until the next edit.
  `reset(window, cx)` puts back the values the fields joined with and forgets the rest.
- **A failed submit** focuses the first field with an error, scrolls to it and announces the error.
- **Keyboard** (iOS and Android, single-line fields): `NextDone` shows Next, and Done on the last; Done closes the
  keyboard, and with `NextDoneSubmits` also submits. Fields of several lines keep Return as a new line, desktops keep
  Enter as it is. Give the scroll view room below the last field ([scrolling](widgets-text-field-scrolling.md)).
- **Limits:** text fields made with `text_field::TextField` only (the generic builders own their editor), and fields
  cannot be removed from a `FormState`.

---
*Last updated: 2026-12-30 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
