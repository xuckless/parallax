//! Android's own UI (docs/system-android.md): the action sheet as the Activity's list dialog, popup menus on a
//! 1×1 anchor, the date and time picker dialogs, the share chooser and the photo picker. Each is a static method of
//! `SystemUi` (android/java/.../system/SystemUi.java), called over JNI with the presentation's token; the answer
//! comes back later through one of the natives bound here, on the main thread GPUI runs on.

#[cfg(any(target_os = "android", test))]
use crate::{DateMode, ImageKinds};

/// Date mode → SystemUi's `MODE_*`. Exhaustive: a new mode is a compile error here and needs its constant in
/// SystemUi.java.
#[cfg(any(target_os = "android", test))]
fn mode(mode: DateMode) -> i32 {
    match mode {
        DateMode::Date => 0,
        DateMode::Time => 1,
        DateMode::DateTime => 2,
    }
}

/// Image kinds → image-picker's `mediaType`. Exhaustive, as `mode`.
#[cfg(any(target_os = "android", test))]
fn media_type(kinds: ImageKinds) -> &'static str {
    match kinds {
        ImageKinds::Images => "photo",
        ImageKinds::Videos => "video",
        ImageKinds::Both => "mixed",
    }
}

#[cfg(target_os = "android")]
pub(crate) use jni_shell::*;

/// The JNI shell: every Java call and answer, decided by the pure rules (alert.rs's `sheet_rows`, menu.rs's
/// `rn_menu_actions`, date.rs's UTC milliseconds).
#[cfg(target_os = "android")]
mod jni_shell {
    use std::ffi::c_void;
    use std::path::PathBuf;

    use parallax::android::jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
    use parallax::android::jni::sys::{jint, jlong};
    use parallax::android::jni::{JNIEnv, NativeMethod, errors};
    use parallax::android::jni_helpers::{
        framed, optional_string, read_string_array, string_array,
    };
    use parallax::gpui::{App, Pixels, Point, Window};

    use super::{media_type, mode};
    use crate::alert::sheet_rows;
    use crate::date::{from_utc_millis, utc_millis};
    use crate::menu::{Grouping, rn_menu_actions};
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{
        ActionSheet, DatePick, Error, FileSource, ImagePick, MenuItemId, NativeMenuItem,
        PickedFile, Share, ShareOutcome,
    };

    /// The Java class, by its binary name.
    const CLASS: &str = "io.github.xuckless.parallax.system.SystemUi";

    /// SystemUi's natives → Rust. Bound on every call with RegisterNatives (a plugin rlib's `#[no_mangle]` symbols
    /// may be dropped from the app's library). To add one: declare it in SystemUi.java and add a row.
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
            row(
                "nativeShared",
                "(JLjava/lang/String;)V",
                shared as *mut c_void,
            ),
            row(
                "nativeFiles",
                "(J[Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;)V",
                files as *mut c_void,
            ),
        ]
    }

    /// Runs `show` (a SystemUi call) with the window's Activity and the class, natives bound, in a local frame that
    /// clears a Java exception (parallax-android's `framed`). `false` from Java (the Activity is finishing) is
    /// `NoWindow`.
    fn call(
        window: &Window,
        show: impl FnOnce(&mut JNIEnv, &JClass, &JObject) -> errors::Result<bool>,
    ) -> Result<(), Error> {
        let shown = parallax::android::with_activity(window, |env, activity| {
            framed(env, |env| {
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
            })
        })
        .map_err(|error| Error::Os(error.to_string()))?
        .map_err(|error| Error::Os(error.to_string()))?;
        match shown {
            true => Ok(()),
            false => Err(Error::NoWindow),
        }
    }

    /// The action sheet as the Activity's list dialog: `sheet_rows`' rows (with their app indices) as items, the
    /// `Cancel` action as the negative button, which back chooses.
    pub(crate) fn action_sheet(
        token: Token,
        window: &mut Window,
        _: &mut App,
        sheet: ActionSheet,
    ) -> Result<(), Error> {
        let (rows, cancel) = sheet_rows(&sheet.actions);
        let index_of: Vec<i32> = rows.iter().map(|(index, _)| *index as i32).collect();
        let cancel_label = cancel.map(|index| sheet.actions[index].label.as_ref());
        call(window, |env, class, activity| {
            let title = optional_string(env, sheet.title.as_deref())?;
            let items = string_array(env, rows.iter().map(|(_, action)| action.label.as_ref()))?;
            let index_array = env.new_int_array(index_of.len() as i32)?;
            env.set_int_array_region(&index_array, 0, &index_of)?;
            let cancel_label = optional_string(env, cancel_label)?;
            env.call_static_method(
                class,
                "actionSheet",
                "(Landroid/app/Activity;JLjava/lang/String;[Ljava/lang/String;[ILjava/lang/String;I)Z",
                &[
                    JValue::Object(activity),
                    JValue::Long(token.raw() as i64),
                    JValue::Object(&title),
                    JValue::Object(&items),
                    JValue::Object(&index_array),
                    JValue::Object(&cancel_label),
                    JValue::Int(cancel.map_or(-1, |index| index as i32)),
                ],
            )?
            .z()
        })
    }

    /// The popup menu on a 1×1 anchor at `position` (window coordinates; the anchor's are device pixels of the
    /// Activity's content, which an island is only a part of).
    pub(crate) fn popup_menu(
        token: Token,
        window: &mut Window,
        _: &mut App,
        (position, items): (Point<Pixels>, Vec<NativeMenuItem>),
    ) -> Result<(), Error> {
        let scale = window.scale_factor();
        let view = parallax::android::gpui_view_position_in_activity_content(window)
            .map_err(|error| Error::Os(error.to_string()))?;
        let x = view.x.0 as f32 + f32::from(position.x) * scale;
        let y = view.y.0 as f32 + f32::from(position.y) * scale;
        let actions = rn_menu_actions(&items, Grouping::SeparatorRows).to_string();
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

    /// The date, time, or date-then-time dialogs. The pickers read the values in GMT (`utc_millis`), so the day
    /// and time shown are these; a value out of Java's range is refused, as `min` and `max` are.
    pub(crate) fn pick_date(
        token: Token,
        window: &mut Window,
        _: &mut App,
        pick: DatePick,
    ) -> Result<(), Error> {
        let in_range = |at| {
            utc_millis(at).ok_or_else(|| Error::Invalid {
                reason: format!("pick_date: {at} is out of Android's range"),
            })
        };
        let value = in_range(pick.initial)?;
        let min = pick.min.map(in_range).transpose()?;
        let max = pick.max.map(in_range).transpose()?;
        call(window, |env, class, activity| {
            env.call_static_method(
                class,
                "pickDate",
                "(Landroid/app/Activity;JIJZJZJI)Z",
                &[
                    JValue::Object(activity),
                    JValue::Long(token.raw() as i64),
                    JValue::Int(mode(pick.mode)),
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
    pub(crate) fn share(
        token: Token,
        window: &mut Window,
        _: &mut App,
        share: Share,
    ) -> Result<(), Error> {
        let body = share.body();
        let message = (!body.is_empty()).then_some(body);
        let files: Vec<String> = share
            .files
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        call(window, |env, class, activity| {
            let message = optional_string(env, message.as_deref())?;
            let files = string_array(env, files.iter().map(String::as_str))?;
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
    pub(crate) fn pick_images(
        token: Token,
        window: &mut Window,
        _: &mut App,
        pick: ImagePick,
    ) -> Result<(), Error> {
        // image-picker's selectionLimit: 0 is no limit.
        let limit = pick
            .limit
            .map_or(0, |limit| i32::try_from(limit).unwrap_or(i32::MAX));
        call(window, |env, class, activity| {
            let media = env.new_string(media_type(pick.kinds))?;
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
        let index = usize::try_from(index).ok().map(Answer::Index);
        finish(token, Outcome::chosen(index));
    }

    extern "system" fn menu_item(mut env: JNIEnv, _class: JClass, token: jlong, id: JString) {
        let outcome = match env.get_string(&id) {
            Ok(id) => Outcome::Done(Answer::MenuItem(MenuItemId::from(String::from(id)))),
            Err(error) => Outcome::Failed(Error::Os(error.to_string())),
        };
        finish(token, outcome);
    }

    extern "system" fn date(_env: JNIEnv, _class: JClass, token: jlong, millis: jlong) {
        let outcome = match from_utc_millis(millis) {
            Some(date) => Outcome::Done(Answer::Date(date)),
            None => Outcome::Failed(Error::Os(format!("no date at {millis} ms"))),
        };
        finish(token, outcome);
    }

    /// The chooser closed: the chosen target's component (share_plus's `EXTRA_CHOSEN_COMPONENT`), or null when the
    /// person chose none.
    extern "system" fn shared(mut env: JNIEnv, _class: JClass, token: jlong, target: JString) {
        let outcome = match target.is_null() {
            true => Outcome::Done(Answer::Share(ShareOutcome::Dismissed)),
            false => match env.get_string(&target) {
                Ok(target) => Outcome::Done(Answer::Share(ShareOutcome::Shared {
                    target: Some(String::from(target).into()),
                })),
                Err(error) => Outcome::Failed(Error::Os(error.to_string())),
            },
        };
        finish(token, outcome);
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
            let paths = read_string_array(&mut env, &paths)?;
            let names = read_string_array(&mut env, &names)?;
            let types = read_string_array(&mut env, &types)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_rows() {
        // (mode, SystemUi's MODE_*)
        for (m, want) in [
            (DateMode::Date, 0),
            (DateMode::Time, 1),
            (DateMode::DateTime, 2),
        ] {
            assert_eq!(mode(m), want, "{m:?}");
        }
        // (kinds, image-picker's mediaType)
        let media = [
            (ImageKinds::Images, "photo"),
            (ImageKinds::Videos, "video"),
            (ImageKinds::Both, "mixed"),
        ];
        for (kinds, want) in media {
            assert_eq!(media_type(kinds), want, "{kinds:?}");
        }
    }
}
