//! Android: `com.example.plugin_hello.PluginHello.greeting(Context)` over JNI, with the Activity showing the window as its
//! Context.

use parallax::gpui::Window;
use parallax::parallax_android::jni::JNIEnv;
use parallax::parallax_android::jni::objects::{JClass, JObject, JString, JValue};

use crate::Error;

/// The Java class, by its binary name.
const CLASS: &str = "com.example.plugin_hello.PluginHello";

pub fn greeting(window: &Window) -> Result<String, Error> {
    parallax::parallax_android::with_activity(window, |env, context| {
        let called = call(env, context);
        // A Java exception stays pending until cleared; clear it so the next JNI call works.
        if called.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        called
    })
    .map_err(|e| Error::Native(e.to_string()))?
    .map_err(|e| Error::Native(e.to_string()))
}

fn call(
    env: &mut JNIEnv,
    context: &JObject,
) -> parallax::parallax_android::jni::errors::Result<String> {
    // The app's class loader: JNI's FindClass on a thread without a Java frame sees only the system classes.
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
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
    let text = env
        .call_static_method(
            JClass::from(class),
            "greeting",
            "(Landroid/content/Context;)Ljava/lang/String;",
            &[JValue::Object(context)],
        )?
        .l()?;
    let text = JString::from(text);
    let greeting = env.get_string(&text)?.into();
    Ok(greeting)
}
