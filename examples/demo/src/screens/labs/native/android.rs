//! Android (docs/native-view-android.md): a parentless `WebView` showing the shared page, under GPUI's surface.
//! Touches that start on it go to it as well as GPUI (`TouchForwarding::On`), so its field takes taps and the Labs
//! page still scrolls. The page counts its own frames on screen; Rust has no cheap way to read them, so `frames` is
//! `None`.

use std::ptr::NonNull;

use parallax::android::{
    self, TouchForwarding,
    jni::objects::{JObject, JValue},
    jni_helpers::framed,
};
use parallax::gpui::{App, NativeView, Window, rgb};

use super::{GROUND, Native, PAGE};

/// `loadDataWithBaseURL(baseUrl, data, mimeType, encoding, historyUrl)`.
const LOAD: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";

pub fn make(window: &mut Window, cx: &mut App) -> Result<Native, String> {
    let made = android::with_activity(window, |env, activity| {
        framed(env, |env| {
            let web = env.new_object(
                "android/webkit/WebView",
                "(Landroid/content/Context;)V",
                &[JValue::Object(activity)],
            )?;
            let settings = env
                .call_method(&web, "getSettings", "()Landroid/webkit/WebSettings;", &[])?
                .l()?;
            env.call_method(
                &settings,
                "setJavaScriptEnabled",
                "(Z)V",
                &[JValue::Bool(1)],
            )?;
            // Opaque ARGB: the WebView's own white would flash before the page draws.
            env.call_method(
                &web,
                "setBackgroundColor",
                "(I)V",
                &[JValue::Int((0xff00_0000 | GROUND) as i32)],
            )?;
            let label = env.new_string("A web page drawing its own frames")?;
            env.call_method(
                &web,
                "setContentDescription",
                "(Ljava/lang/CharSequence;)V",
                &[JValue::Object(&label)],
            )?;
            let (data, mime, encoding) = (
                env.new_string(PAGE)?,
                env.new_string("text/html")?,
                env.new_string("utf-8")?,
            );
            let none = JObject::null();
            env.call_method(
                &web,
                "loadDataWithBaseURL",
                LOAD,
                &[
                    JValue::Object(&none),
                    JValue::Object(&data),
                    JValue::Object(&mime),
                    JValue::Object(&encoding),
                    JValue::Object(&none),
                ],
            )?;
            env.new_global_ref(web)
        })
    });
    let web = made
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    let pointer = NonNull::new(web.as_obj().as_raw().cast()).ok_or("a null WebView")?;
    // SAFETY: a live global reference to a parentless View, kept by `Native` as long as the view.
    let view = unsafe { NativeView::new(pointer, window, cx) }
        .map_err(|error| format!("cannot attach the WebView: {error:#}"))?;
    view.set_background(rgb(GROUND), cx);
    view.set_accessibility_label("A web page drawing its own frames");
    if let Err(error) = android::forward_touches(window, web.as_obj(), TouchForwarding::On) {
        log::error!("paraphrase: labs: the WebView's touches stay GPUI's: {error}");
    }
    Ok(Native {
        view,
        frames: None,
        extra: None,
        _keep: Box::new(web),
    })
}
