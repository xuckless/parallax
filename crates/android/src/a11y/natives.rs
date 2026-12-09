//! The JNI half of Android accessibility: `ParallaxSurfaceView`'s `AccessibilityNodeProvider`, hover and
//! accessibility-state natives (rows in host.rs's `natives` table), and raising the adapter's events on the view.
//! Every call runs on the main thread, as GPUI does. The adapter is borrowed only while it answers, never while its
//! events are raised: raising may call the provider again (`ViewRootImpl` refreshes the focused node's info).

use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JClass, JObject},
    sys::{JNI_FALSE, JNI_TRUE, jboolean, jfloat, jint, jobject},
};

use super::{Hover, PlatformAction, QueuedEvents, util::MOTION_ACTION_HOVER_EXIT};
use crate::{Error, activity_window::ActivityWindow, host, lifecycle::ActivityId};

/// `activity`'s window; `None` (logged) once the Activity is destroyed, or before the host exists.
fn window(activity: jint) -> Option<std::rc::Rc<ActivityWindow>> {
    let window = host::shell().ok()?.window(ActivityId(activity));
    if window.is_none() {
        log::warn!("parallax: accessibility call from destroyed Activity {activity} ignored");
    }
    window
}

/// Local references one raise may make before they are freed: AccessKit makes a handful per event.
const LOCAL_FRAME_CAPACITY: i32 = 32;

/// `result`, or `None` after logging the failure and clearing the Java exception it may have left pending (Java's
/// caller must not see one).
fn logged<T>(env: &mut JNIEnv, what: &str, result: Result<T, Error>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            log::error!("parallax: accessibility: {what}: {error}");
            if env.exception_check().unwrap_or(false) && env.exception_clear().is_err() {
                log::error!("parallax: accessibility: cannot clear the Java exception");
            }
            None
        }
    }
}

/// Raises `events` on `host` (the view), in a local frame of their own.
fn raise(env: &mut JNIEnv, events: QueuedEvents, host: &JObject) {
    let raised = env.with_local_frame(LOCAL_FRAME_CAPACITY, |env| events.raise(env, host));
    logged(env, "raising events", raised);
}

/// [`raise`] for GPUI's frame (`a11y_tree_update`): the main thread's env, from the JVM.
pub(crate) fn raise_from(vm: &JavaVM, events: QueuedEvents, host: &GlobalRef) {
    match vm.get_env() {
        Ok(mut env) => raise(&mut env, events, host.as_obj()),
        Err(error) => log::error!("parallax: accessibility: no JNI env to raise events: {error}"),
    }
}

/// A node info from the adapter as Java takes it: the info, or null (failures logged).
fn info_or_null(env: &mut JNIEnv, what: &str, info: Option<Result<JObject, Error>>) -> jobject {
    match info.map(|info| logged(env, what, info)) {
        Some(Some(info)) => info.into_raw(),
        Some(None) | None => std::ptr::null_mut(),
    }
}

/// The view, kept to raise later events on (GPUI's frames); the first provider call activates the window.
fn keep(env: &mut JNIEnv, host: &JObject) -> Option<GlobalRef> {
    let global = env.new_global_ref(host).map_err(Error::from);
    logged(env, "keeping the view", global)
}

/// Runs `answer` with `activity`'s adapter, activating it first ([`super::A11y::serve`]); `None` if the Activity is
/// gone, GPUI has not bound accessibility, or the view could not be kept.
fn with_adapter<'local, T>(
    env: &mut JNIEnv<'local>,
    activity: jint,
    host: &JObject,
    answer: impl FnOnce(
        &mut JNIEnv<'local>,
        &mut super::Adapter,
        &mut super::Handlers,
        &ActivityWindow,
    ) -> T,
) -> Option<T> {
    let window = window(activity)?;
    let mut a11y = window.a11y.borrow_mut();
    let (adapter, handlers) = a11y.serve(|| keep(env, host))?;
    Some(answer(env, adapter, handlers, &window))
}

/// `AccessibilityNodeProvider.createAccessibilityNodeInfo`: the node's info, or null.
pub(crate) extern "system" fn create_node_info<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    activity: jint,
    host: JObject<'local>,
    virtual_view_id: jint,
) -> jobject {
    let info = with_adapter(
        &mut env,
        activity,
        &host,
        |env, adapter, handlers, window| {
            let native_view =
                |node: &accesskit_consumer::NodeRef<'_>| window.native_views.a11y_view(node);
            adapter.create_accessibility_node_info(
                handlers,
                env,
                &host,
                virtual_view_id,
                &native_view,
            )
        },
    );
    info_or_null(&mut env, "node info", info)
}

/// `AccessibilityNodeProvider.findFocus`: the input or accessibility focus's info, or null.
pub(crate) extern "system" fn find_focus<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    activity: jint,
    host: JObject<'local>,
    focus_type: jint,
) -> jobject {
    let info = with_adapter(
        &mut env,
        activity,
        &host,
        |env, adapter, handlers, window| {
            let native_view =
                |node: &accesskit_consumer::NodeRef<'_>| window.native_views.a11y_view(node);
            adapter.find_focus(handlers, env, &host, focus_type, &native_view)
        },
    );
    info_or_null(&mut env, "focus info", info)
}

/// `AccessibilityNodeProvider.performAction`: whether the adapter took it (its events raised).
pub(crate) extern "system" fn perform_action<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    activity: jint,
    host: JObject<'local>,
    virtual_view_id: jint,
    action: jint,
    arguments: JObject<'local>,
) -> jboolean {
    let parsed = PlatformAction::from_java(&mut env, action, &arguments);
    let Some(Some(action)) = logged(&mut env, "reading the action", parsed) else {
        return JNI_FALSE;
    };
    let events = with_adapter(&mut env, activity, &host, |_, adapter, handlers, _| {
        adapter.perform_action(handlers, virtual_view_id, &action)
    });
    match events.flatten() {
        Some(events) => {
            raise(&mut env, events, &host);
            JNI_TRUE
        }
        None => JNI_FALSE,
    }
}

/// `nativeA11yHover`'s answers, `ParallaxSurfaceView.HOVER_*`: what the view does with the hover.
const HOVER_TAKEN: jint = 0;
const HOVER_NATIVE_VIEW: jint = 1;
const HOVER_NOT_TAKEN: jint = 2;

/// `dispatchHoverEvent` while touch exploration is on: `HOVER_TAKEN` (the adapter's events raised),
/// `HOVER_NATIVE_VIEW` (over a stitched native View: the view declines it, so Android offers it to the View below)
/// or `HOVER_NOT_TAKEN` (Java hands it on to GPUI's pointer path).
pub(crate) extern "system" fn hover<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    activity: jint,
    host: JObject<'local>,
    action: jint,
    x: jfloat,
    y: jfloat,
) -> jint {
    let hover = with_adapter(&mut env, activity, &host, |_, adapter, handlers, window| {
        let is_native_view =
            |node: &accesskit_consumer::NodeRef<'_>| window.native_views.a11y_view(node).is_some();
        adapter.on_hover_event(handlers, action, x, y, &is_native_view)
    });
    let (events, answer) = match hover.flatten() {
        Some(Hover::Taken(events)) => (events, HOVER_TAKEN),
        Some(Hover::NativeView(events)) => (events, HOVER_NATIVE_VIEW),
        None => return HOVER_NOT_TAKEN,
    };
    raise(&mut env, events, &host);
    answer
}

/// `onTouchExplorationStateChanged(false)`: the hover ends (the last hovered node gets its hover exit), on an
/// active adapter only. Touch exploration going off is no service asking for the tree, so it never activates.
pub(crate) extern "system" fn touch_exploration_ended<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    activity: jint,
    host: JObject<'local>,
) {
    let Some(window) = window(activity) else {
        return;
    };
    let hover = window
        .a11y
        .borrow_mut()
        .active()
        .and_then(|(adapter, handlers)| {
            adapter.on_hover_event(handlers, MOTION_ACTION_HOVER_EXIT, 0.0, 0.0, &|_| false)
        });
    match hover {
        Some(Hover::Taken(events) | Hover::NativeView(events)) => raise(&mut env, events, &host),
        None => {}
    }
}

/// `AccessibilityManager`'s state listener, on accessibility turning off: AccessKit's copy of the tree goes, and
/// GPUI stops building it ([`super::A11y::deactivate`]).
pub(crate) extern "system" fn disabled(_env: JNIEnv, _class: JClass, activity: jint) {
    if let Some(window) = window(activity) {
        window.a11y.borrow_mut().deactivate();
    }
}
