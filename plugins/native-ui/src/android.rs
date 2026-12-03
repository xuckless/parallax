//! Android's own UI (docs/native-ui-android.md): the action sheet as the Activity's list dialog, popup menus on a
//! 1×1 anchor, the date and time picker dialogs, the share chooser and the photo picker. Each is a static method of
//! `NativeUi` (android/java/.../nativeui/NativeUi.java), called over JNI with the presentation's token; the answer
//! comes back later through one of the natives bound here, on the main thread GPUI runs on.

#[cfg(any(target_os = "android", test))]
use parallax::widgets::jiff::{Timestamp, civil::DateTime, tz::Offset};

#[cfg(any(target_os = "android", test))]
use crate::menu::{NativeMenuItem, RowKind};
#[cfg(any(target_os = "android", test))]
use crate::{AlertButton, ButtonRole, DateMode, ImageKinds};

/// An action sheet as Android's list dialog: every action but the first `Cancel` one is a row (`index_of` maps a
/// row to the app's index); the `Cancel` action is the negative button, and back chooses it.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, PartialEq)]
pub(crate) struct SheetLayout {
    pub(crate) items: Vec<String>,
    pub(crate) index_of: Vec<i32>,
    pub(crate) cancel: Option<(String, i32)>,
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn sheet_layout(actions: &[AlertButton]) -> SheetLayout {
    let cancel = actions
        .iter()
        .position(|action| action.role == ButtonRole::Cancel);
    let rows = actions
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != cancel);
    SheetLayout {
        items: rows
            .clone()
            .map(|(_, action)| action.label.to_string())
            .collect(),
        index_of: rows.map(|(index, _)| index as i32).collect(),
        cancel: cancel.map(|index| (actions[index].label.to_string(), index as i32)),
    }
}

/// `rows` as MenuView's JSON (react-native-menu's action shape). A separator starts a new group; Android nests
/// one level of submenus, so a submenu's own separators and submenus are left out.
#[cfg(any(target_os = "android", test))]
pub(crate) fn menu_json(rows: &[NativeMenuItem], top: bool) -> serde_json::Value {
    let actions = rows.iter().filter_map(|row| match &row.kind {
        RowKind::Choice {
            id,
            enabled,
            checked,
            destructive,
        } => {
            let mut action = serde_json::json!({
                "id": id.as_str(),
                "title": row.label.as_ref(),
                "attributes": {"disabled": !enabled, "destructive": destructive},
            });
            if let Some(checked) = checked {
                action["state"] = match checked {
                    true => "on",
                    false => "off",
                }
                .into();
            }
            Some(action)
        }
        RowKind::Separator if top => Some(serde_json::json!({"separator": true})),
        RowKind::Submenu(rows) if top => Some(serde_json::json!({
            "title": row.label.as_ref(),
            "subactions": menu_json(rows, false),
        })),
        RowKind::Separator | RowKind::Submenu(_) => None,
    });
    serde_json::Value::Array(actions.collect())
}

/// Date mode → NativeUi's `MODE_*`. To add a mode: a row here and its constant in NativeUi.java.
#[cfg(any(target_os = "android", test))]
const MODES: [(DateMode, i32); 3] = [
    (DateMode::Date, 0),
    (DateMode::Time, 1),
    (DateMode::DateTime, 2),
];

/// Image kinds → image-picker's `mediaType`. To add a kind: a row.
#[cfg(any(target_os = "android", test))]
const MEDIA_TYPES: [(ImageKinds, &str); 3] = [
    (ImageKinds::Images, "photo"),
    (ImageKinds::Videos, "video"),
    (ImageKinds::Both, "mixed"),
];

#[cfg(any(target_os = "android", test))]
fn lookup<K: PartialEq + Copy, V: Copy>(table: &[(K, V)], key: K, fallback: V) -> V {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(fallback, |(_, v)| *v)
}

/// A civil time as Java's milliseconds: the pickers read it in GMT, so the day and time shown are these.
#[cfg(any(target_os = "android", test))]
pub(crate) fn millis(at: DateTime) -> Option<i64> {
    Offset::UTC
        .to_timestamp(at)
        .ok()
        .map(|at| at.as_millisecond())
}

/// A picker's answer back as a civil time.
#[cfg(any(target_os = "android", test))]
pub(crate) fn civil(millis: i64) -> Option<DateTime> {
    Timestamp::from_millisecond(millis)
        .ok()
        .map(|at| Offset::UTC.to_datetime(at))
}

#[cfg(target_os = "android")]
pub(crate) use jni_shell::*;

/// The JNI shell: every Java call and answer, decided by the pure functions above.
#[cfg(target_os = "android")]
mod jni_shell {
    use std::ffi::c_void;
    use std::path::PathBuf;

    use parallax::android::jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
    use parallax::android::jni::sys::{jint, jlong};
    use parallax::android::jni::{JNIEnv, NativeMethod, errors};
    use parallax::gpui::{Pixels, Point, Window};

    use super::{MEDIA_TYPES, MODES, civil, lookup, menu_json, millis, sheet_layout};
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{
        ActionSheet, DatePick, Error, FileSource, ImagePick, MenuItemId, NativeMenuItem,
        PickedFile, Share, ShareOutcome,
    };

    /// The Java class, by its binary name.
    const CLASS: &str = "io.github.xuckless.parallax.nativeui.NativeUi";

    /// NativeUi's natives → Rust. Bound on every call with RegisterNatives (a plugin rlib's `#[no_mangle]` symbols
    /// may be dropped from the app's library). To add one: declare it in NativeUi.java and add a row.
    fn natives() -> [NativeMethod; 7] {
        let row = |name: &str, sig: &str, fn_ptr: *mut c_void| NativeMethod {
            name: name.into(),
            sig: sig.into(),
            fn_ptr,
        };
        [
            row("nativeCancelled", "(J)V", cancelled as *mut c_void),
            row(
                "nativeFailed",
                "(JLjava/lang/String;)V",
                failed as *mut c_void,
            ),
            row("nativeIndex", "(JI)V", index as *mut c_void),
            row(
                "nativeMenuItem",
                "(JLjava/lang/String;)V",
                menu_item as *mut c_void,
            ),
            row("nativeDate", "(JJ)V", date as *mut c_void),
            row("nativeShared", "(J)V", shared as *mut c_void),
            row(
                "nativeFiles",
                "(J[Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;)V",
                files as *mut c_void,
            ),
        ]
    }

    /// Runs `show` (a NativeUi call) with the window's Activity and the class, natives bound. `false` from Java (the
    /// Activity is finishing) is `NoWindow`.
    fn call(
        window: &Window,
        show: impl FnOnce(&mut JNIEnv, &JClass, &JObject) -> errors::Result<bool>,
    ) -> Result<(), Error> {
        let shown = parallax::android::with_activity(window, |env, activity| {
            let shown = env.with_local_frame(16, |env| -> errors::Result<bool> {
                // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
                let loader = env
                    .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
                    .l()?;
                let name = env.new_string(CLASS)?;
                let class = env
                    .call_method(
                        &loader,
                        "loadClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        &[JValue::Object(&name)],
                    )?
                    .l()?;
                let class = JClass::from(class);
                env.register_native_methods(&class, &natives())?;
                show(env, &class, activity)
            });
            // A Java exception stays pending until cleared; clear it so the next JNI call works.
            if shown.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            shown
        })
        .map_err(|error| Error::Os(error.to_string()))?
        .map_err(|error| Error::Os(error.to_string()))?;
        match shown {
            true => Ok(()),
            false => Err(Error::NoWindow),
        }
    }

    fn optional<'local>(
        env: &mut JNIEnv<'local>,
        text: Option<&str>,
    ) -> errors::Result<JObject<'local>> {
        match text {
            Some(text) => Ok(env.new_string(text)?.into()),
            None => Ok(JObject::null()),
        }
    }

    fn strings<'local>(
        env: &mut JNIEnv<'local>,
        texts: &[String],
    ) -> errors::Result<JObjectArray<'local>> {
        let array =
            env.new_object_array(texts.len() as i32, "java/lang/String", JObject::null())?;
        for (index, text) in texts.iter().enumerate() {
            let text = env.new_string(text)?;
            env.set_object_array_element(&array, index as i32, text)?;
        }
        Ok(array)
    }

    fn read_strings(env: &mut JNIEnv, array: &JObjectArray) -> errors::Result<Vec<String>> {
        let length = env.get_array_length(array)?;
        (0..length)
            .map(|index| {
                let text = JString::from(env.get_object_array_element(array, index)?);
                let read = String::from(env.get_string(&text)?);
                env.delete_local_ref(text)?;
                Ok(read)
            })
            .collect()
    }

    /// The action sheet as the Activity's list dialog.
    pub(crate) fn action_sheet(
        window: &Window,
        token: Token,
        sheet: &ActionSheet,
    ) -> Result<(), Error> {
        let layout = sheet_layout(&sheet.actions);
        call(window, |env, class, activity| {
            let title = optional(env, sheet.title.as_deref())?;
            let items = strings(env, &layout.items)?;
            let index_of = env.new_int_array(layout.index_of.len() as i32)?;
            env.set_int_array_region(&index_of, 0, &layout.index_of)?;
            let cancel = optional(env, layout.cancel.as_ref().map(|(label, _)| label.as_str()))?;
            let cancel_index = layout.cancel.as_ref().map_or(-1, |(_, index)| *index);
            env.call_static_method(
                class,
                "actionSheet",
                "(Landroid/app/Activity;JLjava/lang/String;[Ljava/lang/String;[ILjava/lang/String;I)Z",
                &[
                    JValue::Object(activity),
                    JValue::Long(token.raw() as i64),
                    JValue::Object(&title),
                    JValue::Object(&items),
                    JValue::Object(&index_of),
                    JValue::Object(&cancel),
                    JValue::Int(cancel_index),
                ],
            )?
            .z()
        })
    }

    /// The popup menu on a 1×1 anchor at `position` (window coordinates; the anchor's are device pixels).
    pub(crate) fn popup_menu(
        window: &Window,
        token: Token,
        position: Point<Pixels>,
        items: &[NativeMenuItem],
    ) -> Result<(), Error> {
        let scale = window.scale_factor();
        let (x, y) = (f32::from(position.x) * scale, f32::from(position.y) * scale);
        let actions = menu_json(items, true).to_string();
        call(window, |env, class, activity| {
            let actions = env.new_string(actions)?;
            env.call_static_method(
                class,
                "popupMenu",
                "(Landroid/app/Activity;JFFLjava/lang/String;)Z",
                &[
                    JValue::Object(activity),
                    JValue::Long(token.raw() as i64),
                    JValue::Float(x),
                    JValue::Float(y),
                    JValue::Object(&actions),
                ],
            )?
            .z()
        })
    }

    /// The date, time, or date-then-time dialogs.
    pub(crate) fn pick_date(window: &Window, token: Token, pick: DatePick) -> Result<(), Error> {
        let out_of_range = || Error::Os(format!("{} is out of Android's range", pick.initial));
        let value = millis(pick.initial).ok_or_else(out_of_range)?;
        let min = pick.min.and_then(millis);
        let max = pick.max.and_then(millis);
        let mode = lookup(&MODES, pick.mode, 0);
        call(window, |env, class, activity| {
            env.call_static_method(
                class,
                "pickDate",
                "(Landroid/app/Activity;JIJZJZJI)Z",
                &[
                    JValue::Object(activity),
                    JValue::Long(token.raw() as i64),
                    JValue::Int(mode),
                    JValue::Long(value),
                    JValue::Bool(min.is_some().into()),
                    JValue::Long(min.unwrap_or_default()),
                    JValue::Bool(max.is_some().into()),
                    JValue::Long(max.unwrap_or_default()),
                    JValue::Int(pick.minute_interval.into()),
                ],
            )?
            .z()
        })
    }

    /// The share chooser: the text and link as one message, the files as content URIs.
    pub(crate) fn share(window: &Window, token: Token, share: &Share) -> Result<(), Error> {
        let body = share.body();
        let message = (!body.is_empty()).then_some(body);
        let files: Vec<String> = share
            .files
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        call(window, |env, class, activity| {
            let message = optional(env, message.as_deref())?;
            let files = strings(env, &files)?;
            env.call_static_method(
                class,
                "share",
                "(Landroid/app/Activity;JLjava/lang/String;[Ljava/lang/String;)Z",
                &[
                    JValue::Object(activity),
                    JValue::Long(token.raw() as i64),
                    JValue::Object(&message),
                    JValue::Object(&files),
                ],
            )?
            .z()
        })
    }

    /// The photo picker (`ACTION_PICK_IMAGES`, else the OEM's or the document picker).
    pub(crate) fn pick_images(window: &Window, token: Token, pick: ImagePick) -> Result<(), Error> {
        let media = lookup(&MEDIA_TYPES, pick.kinds, "mixed");
        // image-picker's selectionLimit: 0 is no limit.
        let limit = pick
            .limit
            .map_or(0, |limit| i32::try_from(limit).unwrap_or(i32::MAX));
        call(window, |env, class, activity| {
            let media = env.new_string(media)?;
            env.call_static_method(
                class,
                "pickImages",
                "(Landroid/app/Activity;JLjava/lang/String;I)Z",
                &[
                    JValue::Object(activity),
                    JValue::Long(token.raw() as i64),
                    JValue::Object(&media),
                    JValue::Int(limit),
                ],
            )?
            .z()
        })
    }

    fn finish(token: jlong, outcome: Outcome) {
        pending::finish(Token::from_raw(token as u64), outcome);
    }

    extern "system" fn cancelled(_env: JNIEnv, _class: JClass, token: jlong) {
        finish(token, Outcome::Cancelled);
    }

    extern "system" fn failed(mut env: JNIEnv, _class: JClass, token: jlong, reason: JString) {
        let reason = env
            .get_string(&reason)
            .map(String::from)
            .unwrap_or_default();
        finish(token, Outcome::Failed(Error::Os(reason)));
    }

    extern "system" fn index(_env: JNIEnv, _class: JClass, token: jlong, index: jint) {
        let outcome = match usize::try_from(index) {
            Ok(index) => Outcome::Done(Answer::Index(index)),
            Err(_) => Outcome::Cancelled,
        };
        finish(token, outcome);
    }

    extern "system" fn menu_item(mut env: JNIEnv, _class: JClass, token: jlong, id: JString) {
        let outcome = match env.get_string(&id) {
            Ok(id) => Outcome::Done(Answer::MenuItem(MenuItemId::from(String::from(id)))),
            Err(error) => Outcome::Failed(Error::Os(error.to_string())),
        };
        finish(token, outcome);
    }

    extern "system" fn date(_env: JNIEnv, _class: JClass, token: jlong, millis: jlong) {
        let outcome = match civil(millis) {
            Some(date) => Outcome::Done(Answer::Date(date)),
            None => Outcome::Failed(Error::Os(format!("no date at {millis} ms"))),
        };
        finish(token, outcome);
    }

    extern "system" fn shared(_env: JNIEnv, _class: JClass, token: jlong) {
        // Android does not say whether a target was chosen (docs/native-ui-android.md).
        finish(
            token,
            Outcome::Done(Answer::Share(ShareOutcome::Shared { target: None })),
        );
    }

    extern "system" fn files(
        mut env: JNIEnv,
        _class: JClass,
        token: jlong,
        paths: JObjectArray,
        names: JObjectArray,
        types: JObjectArray,
    ) {
        let read = (|| -> errors::Result<Vec<PickedFile>> {
            let paths = read_strings(&mut env, &paths)?;
            let names = read_strings(&mut env, &names)?;
            let types = read_strings(&mut env, &types)?;
            Ok(paths
                .into_iter()
                .zip(names)
                .zip(types)
                .map(|((path, name), mime)| PickedFile {
                    name,
                    mime: Some(mime),
                    source: FileSource::Path(PathBuf::from(path)),
                })
                .collect())
        })();
        let outcome = match read {
            Ok(files) => Outcome::Done(Answer::Files(files)),
            Err(error) => Outcome::Failed(Error::Os(error.to_string())),
        };
        finish(token, outcome);
    }
}

/// Off Android no route reaches these: each answers `Unavailable`, so the items' calls read the same everywhere.
#[cfg(not(target_os = "android"))]
#[cfg_attr(any(target_os = "ios", target_os = "macos", windows), allow(dead_code))]
mod off_android {
    use parallax::gpui::{Pixels, Point, Window};

    use crate::pending::Token;
    use crate::{ActionSheet, DatePick, Error, ImagePick, NativeMenuItem, Share};

    fn not_android() -> Error {
        Error::Unavailable {
            reason: "Android's own dialogs exist only on Android".into(),
        }
    }

    pub(crate) fn action_sheet(_: &Window, _: Token, _: &ActionSheet) -> Result<(), Error> {
        Err(not_android())
    }

    pub(crate) fn popup_menu(
        _: &Window,
        _: Token,
        _: Point<Pixels>,
        _: &[NativeMenuItem],
    ) -> Result<(), Error> {
        Err(not_android())
    }

    pub(crate) fn pick_date(_: &Window, _: Token, _: DatePick) -> Result<(), Error> {
        Err(not_android())
    }

    pub(crate) fn share(_: &Window, _: Token, _: &Share) -> Result<(), Error> {
        Err(not_android())
    }

    pub(crate) fn pick_images(_: &Window, _: Token, _: ImagePick) -> Result<(), Error> {
        Err(not_android())
    }
}

#[cfg(not(target_os = "android"))]
#[cfg_attr(target_os = "ios", allow(unused_imports))]
pub(crate) use off_android::*;

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::widgets::jiff::civil::date;

    #[test]
    fn sheet_layout_rows() {
        let actions = |roles: &[(&str, ButtonRole)]| -> Vec<AlertButton> {
            roles
                .iter()
                .map(|(label, role)| match role {
                    ButtonRole::Cancel => AlertButton::cancel(*label),
                    ButtonRole::Destructive => AlertButton::destructive(*label),
                    _ => AlertButton::new(*label),
                })
                .collect()
        };
        use ButtonRole::{Cancel, Default, Destructive};
        // (name, actions, rows, their app indices, the negative button)
        let rows = [
            (
                "cancel last becomes the negative button",
                actions(&[
                    ("Save", Default),
                    ("Delete", Destructive),
                    ("Cancel", Cancel),
                ]),
                vec!["Save", "Delete"],
                vec![0, 1],
                Some(("Cancel", 2)),
            ),
            (
                "cancel first keeps the others' indices",
                actions(&[("Cancel", Cancel), ("Save", Default)]),
                vec!["Save"],
                vec![1],
                Some(("Cancel", 0)),
            ),
            (
                "no cancel: rows only",
                actions(&[("A", Default), ("B", Default)]),
                vec!["A", "B"],
                vec![0, 1],
                None,
            ),
            (
                "a second cancel is a row",
                actions(&[("Cancel", Cancel), ("Never mind", Cancel)]),
                vec!["Never mind"],
                vec![1],
                Some(("Cancel", 0)),
            ),
        ];
        for (name, actions, items, index_of, cancel) in rows {
            let want = SheetLayout {
                items: items.into_iter().map(String::from).collect(),
                index_of,
                cancel: cancel.map(|(label, index)| (label.to_string(), index)),
            };
            assert_eq!(sheet_layout(&actions), want, "{name}");
        }
    }

    #[test]
    fn menu_json_rows() {
        let rows = vec![
            NativeMenuItem::new("copy", "Copy"),
            NativeMenuItem::new("wrap", "Word wrap").checked(true),
            NativeMenuItem::new("off", "Off")
                .checked(false)
                .disabled(true),
            NativeMenuItem::separator(),
            NativeMenuItem::new("delete", "Delete").destructive(),
            NativeMenuItem::submenu(
                "Share",
                vec![
                    NativeMenuItem::new("mail", "Mail"),
                    NativeMenuItem::separator(),
                    NativeMenuItem::submenu("More", vec![]),
                ],
            ),
        ];
        let off = serde_json::json!({"disabled": false, "destructive": false});
        let want = serde_json::json!([
            {"id": "copy", "title": "Copy", "attributes": off},
            {"id": "wrap", "title": "Word wrap", "attributes": off, "state": "on"},
            {"id": "off", "title": "Off", "attributes": {"disabled": true, "destructive": false}, "state": "off"},
            {"separator": true},
            {"id": "delete", "title": "Delete", "attributes": {"disabled": false, "destructive": true}},
            // Android nests one level: the submenu's separator and submenu are left out.
            {"title": "Share", "subactions": [{"id": "mail", "title": "Mail", "attributes": off}]},
        ]);
        assert_eq!(menu_json(&rows, true), want);
    }

    #[test]
    fn date_rows() {
        // (name, civil time, Java's milliseconds)
        let rows = [
            ("the epoch", date(1970, 1, 1).at(0, 0, 0, 0), 0),
            (
                "the example's initial",
                date(2026, 12, 3).at(9, 30, 0, 0),
                1_796_290_200_000,
            ),
            (
                "before the epoch (DatePicker's 1900 floor)",
                date(1900, 1, 1).at(0, 0, 0, 0),
                -2_208_988_800_000,
            ),
        ];
        for (name, at, ms) in rows {
            assert_eq!(millis(at), Some(ms), "{name}: to Java");
            assert_eq!(civil(ms), Some(at), "{name}: back");
        }
    }

    #[test]
    fn table_rows() {
        for mode in [DateMode::Date, DateMode::Time, DateMode::DateTime] {
            assert!(MODES.iter().any(|(m, _)| *m == mode), "{mode:?} has a row");
        }
        let media = [
            (ImageKinds::Images, "photo"),
            (ImageKinds::Videos, "video"),
            (ImageKinds::Both, "mixed"),
        ];
        for (kinds, want) in media {
            assert_eq!(lookup(&MEDIA_TYPES, kinds, ""), want, "{kinds:?}");
        }
    }
}
