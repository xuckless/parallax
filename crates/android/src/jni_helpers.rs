//! Small JNI helpers a plugin's Rust calls its Java with, inside [`with_activity`](crate::with_activity): the ones
//! parallax-android's own services use (docs/plugins.md). Tier A: reached as `parallax::android::jni_helpers`.

use jni::{
    JNIEnv,
    errors::Result,
    objects::{JClass, JObject, JObjectArray, JString, JValue},
    sys::jint,
};

/// Local references a [`framed`] call may hold at once before the JVM grows the frame.
const FRAME_CAPACITY: jint = 16;

/// Runs `f` in a new local reference frame (capacity 16), so every local reference it makes is freed when it returns.
/// When `f` fails and a Java exception is pending, the exception is described (to logcat) and cleared, so the next
/// JNI call works; the error is returned. `T` must not hold local references: the frame frees them.
pub fn framed<'local, T>(
    env: &mut JNIEnv<'local>,
    f: impl FnOnce(&mut JNIEnv<'_>) -> Result<T>,
) -> Result<T> {
    let result = env.with_local_frame(FRAME_CAPACITY, f);
    // The call's own error is the one returned; a failure to describe or clear cannot replace it.
    if result.is_err() && env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result
}

/// The app's class `name` (`io.github.xuckless.parallax.InSurface`), through the class loader of `context` (the Activity,
/// a View's context). JNI's own lookup by name, which `call_static_method` and `new_object` do for a string, asks Android's
/// boot class loader when no Java of the app's is on the stack, as in a GPUI callback, and that one has no class of an app.
pub fn load_class<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject,
    name: &str,
) -> Result<JClass<'local>> {
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string(name)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    Ok(JClass::from(class))
}

/// A Java string of `text`, or null for `None`.
pub fn optional_string<'local>(
    env: &mut JNIEnv<'local>,
    text: Option<&str>,
) -> Result<JObject<'local>> {
    match text {
        Some(text) => env.new_string(text).map(JObject::from),
        None => Ok(JObject::null()),
    }
}

/// A Java `String[]` of `items`. Each element's local reference is deleted once stored, so a long array does not
/// fill the frame.
pub fn string_array<'local, 'a>(
    env: &mut JNIEnv<'local>,
    items: impl ExactSizeIterator<Item = &'a str>,
) -> Result<JObjectArray<'local>> {
    // A Java array holds at most i32::MAX elements; a longer one fails in the JVM, not here.
    let length = jint::try_from(items.len()).unwrap_or(jint::MAX);
    let array = env.new_object_array(length, "java/lang/String", JObject::null())?;
    for (index, item) in (0..).zip(items) {
        let item = env.new_string(item)?;
        env.set_object_array_element(&array, index, &item)?;
        env.delete_local_ref(item)?;
    }
    Ok(array)
}

/// The strings of a non-null Java `String[]`, in order. A null element is an error. Each element's local reference is
/// deleted once read.
pub fn read_string_array(env: &mut JNIEnv, array: &JObjectArray) -> Result<Vec<String>> {
    let length = env.get_array_length(array)?;
    let mut read = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
    for index in 0..length {
        let item = JString::from(env.get_object_array_element(array, index)?);
        read.push(String::from(env.get_string(&item)?));
        env.delete_local_ref(item)?;
    }
    Ok(read)
}
