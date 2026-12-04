//! Android's shell: a resource path (`@android:color/…`, `?android:attr/…`, `?attr/…`) through React Native's
//! `ColorPropConverter.resolveResourcePath`, ported as Java, with the window's Activity as the context; contrast is
//! Android 14's `UiModeManager.getContrast()` (`SystemColors.contrast` in Java). No watcher here: the manifest handles
//! `uiMode`, so a dark mode change reaches `onConfigurationChanged` and parallax-android reports it as GPUI's
//! appearance change, and a contrast change (no configuration change) reaches it through `UiModeManager`'s
//! contrast listener (`SystemColors.watchContrast`, API 34), as the same signal; a wallpaper (dynamic colour) change recreates the Activity, whose new window reads afresh.

use futures::channel::mpsc::UnboundedSender;
use gpui::{App, Hsla, Window};
use parallax_android::jni::JNIEnv;
use parallax_android::jni::errors::Result as JniResult;
use parallax_android::jni::objects::{JObject, JValue};

use super::{Contrast, Signal, convert, roles};

const CONVERTER: &str = "io/github/xuckless/parallax/ColorPropConverter";
const SYSTEM_COLORS: &str = "io/github/xuckless/parallax/SystemColors";

#[derive(Debug, Clone, Copy)]
pub(super) struct State;

/// Nothing to keep: every read asks the Activity's resources and theme.
pub(super) const INITIAL: State = State;

/// `f` with the window's Activity in a local frame; a Java exception is logged and cleared.
fn call<R>(
    window: &Window,
    what: &str,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<R>,
) -> Option<R> {
    let result = parallax_android::with_activity(window, |env, activity| {
        let result = env.with_local_frame(8, |env| f(env, activity));
        if result.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        result
    });
    match result {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            log::warn!("parallax: cannot read {what}: {error}");
            None
        }
        Err(error) => {
            log::warn!("parallax: cannot read {what}: {error}");
            None
        }
    }
}

pub(super) fn read(window: &Window, _: &State, name: &str) -> Option<Hsla> {
    let argb = call(window, name, |env, activity| {
        let path = JObject::from(env.new_string(name)?);
        let color = env
            .call_static_method(
                CONVERTER,
                "resolveResourcePath",
                "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/Integer;",
                &[JValue::Object(activity), JValue::Object(&path)],
            )?
            .l()?;
        match color.is_null() {
            true => Ok(None),
            false => Ok(Some(env.call_method(&color, "intValue", "()I", &[])?.i()?)),
        }
    })??;
    Some(roles::argb(argb as u32))
}

pub(super) fn contrast(window: &Window, _: &State) -> Contrast {
    let level = call(window, "the contrast level", |env, activity| {
        env.call_static_method(
            SYSTEM_COLORS,
            "contrast",
            "(Landroid/content/Context;)F",
            &[JValue::Object(activity)],
        )?
        .f()
    });
    level.map_or(Contrast::Standard, convert::android_contrast)
}

/// Nothing to remove: configuration changes reach GPUI's appearance observer.
pub(super) struct Watch;

pub(super) fn watch(_: &Window, _: &App, _: UnboundedSender<Signal>) -> Watch {
    Watch
}
