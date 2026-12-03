// Ported from:
// - flutter/packages packages/file_selector/file_selector_web/lib/src/utils.dart (`acceptedTypesToString`,
//   `_normalizeExtension`) and lib/src/dom_helper.dart (`getFiles`: the input, `change`, `cancel`, `error`) @
//   file_selector_web-v0.9.5. Copyright 2013 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// - fluttercommunity/plus_plugins packages/share_plus/share_plus/lib/src/share_plus_web.dart (`share`: `canShare`
//   first, AbortError is a dismissal, anything else falls back) @ share_plus-v13.3.1. Copyright 2017, the Flutter
//   project authors. BSD-3-Clause, see third_party/plus-plugins/LICENSE.
// - PolyMeilex/rfd src/backend/wasm.rs (`set_download_link`: a Blob, its object URL, an `<a download>`) @ 0.18.0.
//   Copyright (c) 2022 Bartłomiej Maryńczak. MIT, see third_party/rfd/LICENSE.
//
// Dropped: file_selector's XFile conversion (a `PickedFile` keeps the browser `File`), its type group validation
// (a filter with neither extensions nor MIME types offers every file, as an empty group does); share_plus's file
// conversion (a `Share`'s files are paths, which a page has none of), its mailto and download fallbacks (the
// widgets share sheet is the fallback); rfd's overlay card and its OK and Cancel buttons (the call runs inside the
// app's own input handler, so the browser's picker opens at once). Added (glue): `showPicker()` on date, time and
// colour inputs (MDN; no port source exists), `showSaveFilePicker` where the browser has it, the user-activation
// check, and a picker with no `cancel` event ends at the page's next pointer or key press.

//! The web's own pickers and share sheet (docs/native-ui-web.md): a file input, `<a download>` or
//! `showSaveFilePicker`, `showPicker()` on date, time and colour inputs, and `navigator.share`. The browser opens
//! them only inside an input handler: each is called synchronously from the item's call, and a refusal answers
//! [`Error::NeedsUserActivation`](crate::Error::NeedsUserActivation).

// The pure rules below decide for the DOM shell (web only) and its tests.
#[cfg(any(target_family = "wasm", test))]
use parallax::gpui::PathFilter;
#[cfg(any(target_family = "wasm", test))]
use parallax::widgets::jiff::civil::{Date, DateTime, Time};

#[cfg(any(target_family = "wasm", test))]
use crate::DateMode;

/// file_selector_web's `acceptedTypesToString`: an input's `accept` attribute for `filters`. Extensions get their
/// dot, MIME types and wildcards (`image/*`) pass as they are; a filter with neither offers every file (`""`).
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn accept(filters: &[PathFilter]) -> String {
    let mut all = Vec::new();
    for filter in filters {
        // If any group allows everything, no filtering should be done.
        if filter.extensions.is_empty() && filter.mime.is_empty() {
            return String::new();
        }
        all.extend(
            filter
                .extensions
                .iter()
                .map(|ext| match ext.starts_with('.') {
                    true => ext.to_string(),
                    false => format!(".{ext}"),
                }),
        );
        all.extend(filter.mime.iter().map(|mime| mime.to_string()));
    }
    all.join(",")
}

/// Date mode → the input's `type` (HTML's date and time inputs). To add a mode: a row.
#[cfg(any(target_family = "wasm", test))]
const INPUT_TYPES: [(DateMode, &str); 3] = [
    (DateMode::Date, "date"),
    (DateMode::Time, "time"),
    (DateMode::DateTime, "datetime-local"),
];

#[cfg(any(target_family = "wasm", test))]
pub(crate) fn input_type(mode: DateMode) -> &'static str {
    INPUT_TYPES
        .iter()
        .find(|(m, _)| *m == mode)
        .map_or("date", |(_, kind)| kind)
}

/// `at` as the input's value (and its `min` and `max`): HTML's date, time (`HH:MM`) and local date-time strings.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn input_value(mode: DateMode, at: DateTime) -> String {
    match mode {
        DateMode::Date => at.date().to_string(),
        DateMode::Time => at.strftime("%H:%M").to_string(),
        DateMode::DateTime => at.strftime("%Y-%m-%dT%H:%M").to_string(),
    }
}

/// The value the input answered, kept with `initial`'s other half (a date keeps the initial time of day, a time the
/// initial day). `None` for an empty or malformed value.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn picked(mode: DateMode, initial: DateTime, value: &str) -> Option<DateTime> {
    match mode {
        DateMode::Date => value
            .parse::<Date>()
            .ok()
            .map(|day| day.to_datetime(initial.time())),
        DateMode::Time => value
            .parse::<Time>()
            .ok()
            .map(|time| initial.date().to_datetime(time)),
        DateMode::DateTime => value.parse::<DateTime>().ok(),
    }
}

#[cfg(target_family = "wasm")]
pub(crate) use dom::*;

/// Off the web no route reaches these: each answers `Unavailable`, so the items' calls read the same everywhere.
/// A target with its own native arm for an item (iOS's and macOS's date, colour and share) leaves that stub unused.
#[cfg(not(target_family = "wasm"))]
#[cfg_attr(any(target_os = "ios", target_os = "macos", windows), allow(dead_code))]
mod off_web {
    use parallax::gpui::{Hsla, PathFilter};

    use crate::pending::Token;
    use crate::{DatePick, Error, SaveFile, Share};

    fn not_web() -> Error {
        Error::Unavailable {
            reason: "the browser's pickers exist only on the web".into(),
        }
    }

    pub(crate) fn pick_files(_: Token, _: bool, _: &[PathFilter]) -> Result<(), Error> {
        Err(not_web())
    }

    pub(crate) fn pick_date(_: Token, _: DatePick) -> Result<(), Error> {
        Err(not_web())
    }

    pub(crate) fn pick_colour(_: Token, _: Hsla) -> Result<(), Error> {
        Err(not_web())
    }

    pub(crate) fn share(_: Token, _: &Share) -> Result<bool, Error> {
        Err(not_web())
    }

    pub(crate) fn save_file(_: Token, _: SaveFile) -> Result<(), Error> {
        Err(not_web())
    }
}

#[cfg(not(target_family = "wasm"))]
pub(crate) use off_web::*;

/// The DOM shell: every browser call, decided by the pure functions above.
#[cfg(target_family = "wasm")]
mod dom {
    use std::{cell::RefCell, rc::Rc};

    use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
    use parallax::gpui::{Hsla, Rgba};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use web_sys::{
        Blob, BlobPropertyBag, Document, Event, HtmlAnchorElement, HtmlElement, HtmlInputElement,
        Url,
    };

    use super::{accept, input_type, input_value, picked};
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{DatePick, Error, FileSource, PickedFile, SaveFile, SavedFile, Share};

    fn document() -> Result<Document, Error> {
        web_sys::window()
            .and_then(|window| window.document())
            .ok_or(Error::NoWindow)
    }

    fn js_error(error: JsValue) -> Error {
        let name = Reflect::get(&error, &"name".into())
            .ok()
            .and_then(|name| name.as_string());
        match name.as_deref() {
            Some("NotAllowedError" | "SecurityError") => Error::NeedsUserActivation,
            _ => Error::Os(format!("{error:?}")),
        }
    }

    /// `navigator.userActivation.isActive`, where the browser has it: a file input's `click()` outside an input
    /// handler does nothing at all, so the call answers the refusal itself.
    fn activation_required() -> Result<(), Error> {
        let navigator = web_sys::window().map(|window| JsValue::from(window.navigator()));
        let active = navigator
            .and_then(|navigator| Reflect::get(&navigator, &"userActivation".into()).ok())
            .filter(|activation| !activation.is_undefined())
            .and_then(|activation| Reflect::get(&activation, &"isActive".into()).ok())
            .and_then(|active| active.as_bool());
        match active {
            Some(false) => Err(Error::NeedsUserActivation),
            Some(true) | None => Ok(()),
        }
    }

    /// The route probes: whether the browser has `HTMLInputElement.prototype.showPicker` and `navigator.share`.
    pub(crate) fn has_show_picker() -> bool {
        let prototype = Reflect::get(&js_sys::global(), &"HTMLInputElement".into())
            .and_then(|class| Reflect::get(&class, &"prototype".into()));
        prototype
            .is_ok_and(|prototype| Reflect::has(&prototype, &"showPicker".into()).unwrap_or(false))
    }

    pub(crate) fn has_share() -> bool {
        web_sys::window().is_some_and(|window| {
            Reflect::get(&window.navigator(), &"share".into())
                .is_ok_and(|share| share.is_function())
        })
    }

    /// The listeners an input added (target, event, function): its answer removes them all. Their closures are
    /// forgotten, as a closure may not be freed while it runs (the answer runs inside one).
    type Listeners = Rc<RefCell<Vec<(web_sys::EventTarget, String, Function)>>>;

    /// A hidden input in the page that answers `token` once: `on_change` reads it, `cancel` (and for a picker
    /// without one, the page's next pointer or key press) cancels.
    fn answering_input(
        token: Token,
        kind: &str,
        on_change: impl Fn(&HtmlInputElement) -> Outcome + 'static,
        ends_on_next_press: bool,
    ) -> Result<HtmlInputElement, Error> {
        let document = document()?;
        let input: HtmlInputElement = document
            .create_element("input")
            .and_then(|element| element.dyn_into().map_err(JsValue::from))
            .map_err(js_error)?;
        input.set_type(kind);
        let style = HtmlElement::style(&input);
        for (property, value) in [
            ("position", "fixed"),
            ("left", "0"),
            ("top", "0"),
            ("opacity", "0"),
            ("pointer-events", "none"),
        ] {
            style.set_property(property, value).map_err(js_error)?;
        }
        let body = document.body().ok_or(Error::NoWindow)?;
        body.append_child(&input).map_err(js_error)?;

        let listeners: Listeners = Rc::default();
        let end = {
            let input = input.clone();
            let listeners = listeners.clone();
            Rc::new(move |outcome: Outcome| {
                input.remove();
                for (target, name, function) in listeners.take() {
                    let _ =
                        target.remove_event_listener_with_callback_and_bool(&name, &function, true);
                }
                // A second event before the listeners went finds the token stale.
                pending::finish(token, outcome);
            })
        };
        let listen = |target: &web_sys::EventTarget, name: &str, f: Box<dyn FnMut(Event)>| {
            let function: Function = Closure::wrap(f).into_js_value().unchecked_into();
            listeners
                .borrow_mut()
                .push((target.clone(), name.to_string(), function.clone()));
            target
                .add_event_listener_with_callback_and_bool(name, &function, true)
                .map_err(js_error)
        };
        {
            let end = end.clone();
            let read = input.clone();
            listen(&input, "change", Box::new(move |_| end(on_change(&read))))?;
        }
        {
            let end = end.clone();
            listen(&input, "cancel", Box::new(move |_| end(Outcome::Cancelled)))?;
        }
        {
            let end = end.clone();
            listen(
                &input,
                "error",
                Box::new(move |event| end(Outcome::Failed(Error::Os(event.type_())))),
            )?;
        }
        if ends_on_next_press {
            let window = web_sys::window().ok_or(Error::NoWindow)?;
            for name in ["pointerdown", "keydown"] {
                let end = end.clone();
                listen(&window, name, Box::new(move |_| end(Outcome::Cancelled)))?;
            }
        }
        Ok(input)
    }

    /// file_selector_web's `getFiles`: a file input with `accept` and `multiple`, clicked.
    pub(crate) fn pick_files(
        token: Token,
        multiple: bool,
        filters: &[parallax::gpui::PathFilter],
    ) -> Result<(), Error> {
        activation_required()?;
        let input = answering_input(
            token,
            "file",
            |input| {
                let files = input.files();
                let picked = (0..files.as_ref().map_or(0, |files| files.length()))
                    .filter_map(|ix| files.as_ref()?.item(ix))
                    .map(|file| PickedFile {
                        name: file.name(),
                        mime: Some(file.type_()).filter(|mime| !mime.is_empty()),
                        source: FileSource::Web(file),
                    })
                    .collect();
                Outcome::Done(Answer::Files(picked))
            },
            false,
        )?;
        input.set_accept(&accept(filters));
        input.set_multiple(multiple);
        input.click();
        Ok(())
    }

    /// `showPicker()` on a date, time or date-and-time input holding the pick's value and bounds.
    pub(crate) fn pick_date(token: Token, pick: DatePick) -> Result<(), Error> {
        let (mode, initial) = (pick.mode, pick.initial);
        let input = answering_input(
            token,
            input_type(mode),
            move |input| match picked(mode, initial, &input.value()) {
                Some(date) => Outcome::Done(Answer::Date(date)),
                None => Outcome::Cancelled,
            },
            true,
        )?;
        input.set_value(&input_value(mode, initial));
        if let Some(min) = pick.min {
            input.set_min(&input_value(mode, min));
        }
        if let Some(max) = pick.max {
            input.set_max(&input_value(mode, max));
        }
        if mode != crate::DateMode::Date {
            input.set_step(&(u32::from(pick.minute_interval) * 60).to_string());
        }
        show_picker(&input, token)
    }

    /// `showPicker()` on a colour input: `#rrggbb`, opaque (the input has no alpha).
    pub(crate) fn pick_colour(token: Token, initial: Hsla) -> Result<(), Error> {
        let input = answering_input(
            token,
            "color",
            |input| {
                let value = input.value();
                let parsed = u32::from_str_radix(value.trim_start_matches('#'), 16);
                match parsed {
                    Ok(rgb) => Outcome::Done(Answer::Colour(parallax::gpui::rgb(rgb).into())),
                    Err(_) => Outcome::Cancelled,
                }
            },
            true,
        )?;
        let rgba = Rgba::from(initial);
        let byte = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
        input.set_value(&format!(
            "#{:02x}{:02x}{:02x}",
            byte(rgba.r),
            byte(rgba.g),
            byte(rgba.b)
        ));
        show_picker(&input, token)
    }

    fn show_picker(input: &HtmlInputElement, token: Token) -> Result<(), Error> {
        let show = Reflect::get(input, &"showPicker".into())
            .ok()
            .and_then(|show| show.dyn_into::<Function>().ok())
            .ok_or_else(|| Error::Unavailable {
                reason: "no showPicker() on this browser's inputs".into(),
            })?;
        if let Err(error) = show.call0(input) {
            input.remove();
            pending::finish(token, Outcome::Failed(js_error(error)));
        }
        Ok(())
    }

    /// share_plus_web's `share`: `canShare` first (no: the widgets sheet), then `navigator.share`; AbortError is a
    /// dismissal. `Ok(false)` asks the caller for the fallback.
    pub(crate) fn share(token: Token, share: &Share) -> Result<bool, Error> {
        if !share.files.is_empty() {
            return Err(Error::Unavailable {
                reason: "a page has no file paths to share".into(),
            });
        }
        let window = web_sys::window().ok_or(Error::NoWindow)?;
        let navigator = JsValue::from(window.navigator());
        let data = Object::new();
        for (key, value) in [("text", &share.text), ("url", &share.url)] {
            if let Some(value) = value {
                Reflect::set(&data, &key.into(), &value.as_ref().into()).map_err(js_error)?;
            }
        }
        let can_share = Reflect::get(&navigator, &"canShare".into())
            .ok()
            .and_then(|can| can.dyn_into::<Function>().ok())
            .map(|can| {
                can.call1(&navigator, &data)
                    .ok()
                    .and_then(|ok| ok.as_bool())
            });
        if let Some(Some(false)) | Some(None) = can_share {
            return Ok(false);
        }
        let share_fn = Reflect::get(&navigator, &"share".into())
            .ok()
            .and_then(|share| share.dyn_into::<Function>().ok())
            .ok_or_else(|| Error::Unavailable {
                reason: "no navigator.share".into(),
            })?;
        let promise: Promise = share_fn
            .call1(&navigator, &data)
            .map_err(js_error)?
            .dyn_into()
            .map_err(js_error)?;
        wasm_bindgen_futures::spawn_local(async move {
            let outcome = match wasm_bindgen_futures::JsFuture::from(promise).await {
                Ok(_) => Outcome::Done(Answer::Share(crate::ShareOutcome::Shared { target: None })),
                Err(error) => match Reflect::get(&error, &"name".into())
                    .ok()
                    .and_then(|name| name.as_string())
                    .as_deref()
                {
                    Some("AbortError") => Outcome::Cancelled,
                    _ => Outcome::Failed(js_error(error)),
                },
            };
            pending::finish(token, outcome);
        });
        Ok(true)
    }

    /// `showSaveFilePicker` where the browser has it (the person picks the place), else rfd's `<a download>` of a
    /// Blob (the browser's downloads take it; the page never learns where).
    pub(crate) fn save_file(token: Token, save: SaveFile) -> Result<(), Error> {
        let window = web_sys::window().ok_or(Error::NoWindow)?;
        let picker = Reflect::get(&window, &"showSaveFilePicker".into())
            .ok()
            .and_then(|picker| picker.dyn_into::<Function>().ok());
        let name = save.suggested_name.clone();
        let bytes = Uint8Array::from(save.contents.as_slice());
        let Some(picker) = picker else {
            download(&name, &bytes)?;
            pending::finish(
                token,
                Outcome::Done(Answer::Saved(SavedFile { name, path: None })),
            );
            return Ok(());
        };
        let options = Object::new();
        Reflect::set(&options, &"suggestedName".into(), &name.as_str().into()).map_err(js_error)?;
        let types = Array::new();
        for filter in &save.filters {
            let extensions: Array = filter
                .extensions
                .iter()
                .map(|ext| JsValue::from(format!(".{}", ext.trim_start_matches('.'))))
                .collect();
            let mime = filter
                .mime
                .first()
                .map_or("application/octet-stream", |m| m.as_ref());
            let accept = Object::new();
            Reflect::set(&accept, &mime.into(), &extensions).map_err(js_error)?;
            let kind = Object::new();
            Reflect::set(&kind, &"description".into(), &filter.name.as_ref().into())
                .map_err(js_error)?;
            Reflect::set(&kind, &"accept".into(), &accept).map_err(js_error)?;
            types.push(&kind);
        }
        if types.length() > 0 {
            Reflect::set(&options, &"types".into(), &types).map_err(js_error)?;
        }
        let promise: Promise = picker
            .call1(&window, &options)
            .map_err(js_error)?
            .dyn_into()
            .map_err(js_error)?;
        wasm_bindgen_futures::spawn_local(async move {
            let outcome = match write(promise, bytes).await {
                Ok(Some(name)) => Outcome::Done(Answer::Saved(SavedFile { name, path: None })),
                Ok(None) => Outcome::Cancelled,
                Err(error) => Outcome::Failed(error),
            };
            pending::finish(token, outcome);
        });
        Ok(())
    }

    /// The picked handle's `createWritable`, `write`, `close`; `None` when the person dismissed the picker.
    async fn write(picked: Promise, bytes: Uint8Array) -> Result<Option<String>, Error> {
        use wasm_bindgen_futures::JsFuture;
        let handle = match JsFuture::from(picked).await {
            Ok(handle) => handle,
            Err(error) => {
                let aborted = Reflect::get(&error, &"name".into())
                    .ok()
                    .and_then(|name| name.as_string())
                    .is_some_and(|name| name == "AbortError");
                return if aborted {
                    Ok(None)
                } else {
                    Err(js_error(error))
                };
            }
        };
        let call =
            |target: &JsValue, method: &str, arg: Option<&JsValue>| -> Result<Promise, Error> {
                let f: Function = Reflect::get(target, &method.into())
                    .map_err(js_error)?
                    .dyn_into()
                    .map_err(js_error)?;
                let result = match arg {
                    Some(arg) => f.call1(target, arg),
                    None => f.call0(target),
                };
                result.map_err(js_error)?.dyn_into().map_err(js_error)
            };
        let writable = JsFuture::from(call(&handle, "createWritable", None)?)
            .await
            .map_err(js_error)?;
        JsFuture::from(call(&writable, "write", Some(&bytes))?)
            .await
            .map_err(js_error)?;
        JsFuture::from(call(&writable, "close", None)?)
            .await
            .map_err(js_error)?;
        Ok(Reflect::get(&handle, &"name".into())
            .ok()
            .and_then(|name| name.as_string()))
    }

    /// rfd's `set_download_link`, clicked: a Blob of the bytes behind an `<a download>`.
    fn download(name: &str, bytes: &Uint8Array) -> Result<(), Error> {
        let document = document()?;
        let parts = Array::of1(bytes);
        let options = BlobPropertyBag::new();
        options.set_type("application/octet-stream");
        let blob =
            Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(js_error)?;
        let url = Url::create_object_url_with_blob(&blob).map_err(js_error)?;
        let anchor: HtmlAnchorElement = document
            .create_element("a")
            .and_then(|element| element.dyn_into().map_err(JsValue::from))
            .map_err(js_error)?;
        anchor.set_href(&url);
        anchor.set_download(name);
        let body = document.body().ok_or(Error::NoWindow)?;
        body.append_child(&anchor).map_err(js_error)?;
        anchor.click();
        anchor.remove();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use parallax::widgets::jiff::civil::date;

    use super::*;

    /// file_selector_web's utils_test.dart `acceptedTypesToString` group: (test name, filters, accept). Its
    /// `throws for a type group that does not support web` row becomes "a filter with neither offers every file".
    #[test]
    fn accepted_types_to_string() {
        let ext = |name: &str, exts: &[&str]| {
            PathFilter::new(name.to_string()).extensions(exts.iter().copied())
        };
        let mime = |name: &str, mimes: &[&str]| {
            PathFilter::new(name.to_string()).mime(mimes.iter().copied())
        };
        let rows: [(&str, Vec<PathFilter>, &str); 6] = [
            (
                "works",
                vec![
                    mime("images", &["images/*"]),
                    ext("jpgs", &["jpg", "jpeg"]),
                    mime("pngs", &["image/png"]),
                ],
                "images/*,.jpg,.jpeg,image/png",
            ),
            ("works with an empty list", vec![], ""),
            (
                "works with extensions",
                vec![ext("jpgs", &["jpeg", "jpg"]), ext("pngs", &["png"])],
                ".jpeg,.jpg,.png",
            ),
            (
                "works with mime types",
                vec![
                    mime("jpgs", &["image/jpeg", "image/jpg"]),
                    mime("pngs", &["image/png"]),
                ],
                "image/jpeg,image/jpg,image/png",
            ),
            (
                "works with web wild cards",
                vec![
                    mime("images", &["image/*"]),
                    mime("audios", &["audio/*"]),
                    mime("videos", &["video/*"]),
                ],
                "image/*,audio/*,video/*",
            ),
            (
                "a filter with neither offers every file",
                vec![ext("jpgs", &["jpg"]), PathFilter::new("all")],
                "",
            ),
        ];
        for (name, filters, want) in rows {
            assert_eq!(accept(&filters), want, "{name}");
        }
    }

    /// The input's type and value per mode, and the answer read back with the initial value's other half.
    #[test]
    fn date_input_rows() {
        let initial = date(2026, 12, 3).at(9, 30, 0, 0);
        // (mode, type, value written, value answered, picked)
        let rows = [
            (
                DateMode::Date,
                "date",
                "2026-12-03",
                "2026-12-24",
                Some(date(2026, 12, 24).at(9, 30, 0, 0)),
            ),
            (
                DateMode::Time,
                "time",
                "09:30",
                "13:45",
                Some(date(2026, 12, 3).at(13, 45, 0, 0)),
            ),
            (
                DateMode::DateTime,
                "datetime-local",
                "2026-12-03T09:30",
                "2027-01-02T08:05",
                Some(date(2027, 1, 2).at(8, 5, 0, 0)),
            ),
            (DateMode::Date, "date", "2026-12-03", "", None),
        ];
        for (mode, kind, written, answered, want) in rows {
            assert_eq!(input_type(mode), kind, "{mode:?}");
            assert_eq!(input_value(mode, initial), written, "{mode:?}");
            assert_eq!(
                picked(mode, initial, answered),
                want,
                "{mode:?} {answered:?}"
            );
        }
    }
}
