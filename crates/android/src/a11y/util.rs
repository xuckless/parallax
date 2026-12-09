// Ported from AccessKit/accesskit platforms/android/src/util.rs @ accesskit_android-v0.7.5
// (c88605b96d04431f9c3c792464a0f2f253480e94). Copyright 2025 The AccessKit Authors. MIT OR Apache-2.0, see
// LICENSE-ACCESSKIT. Parallax changes: JNI failures return `Error` instead of panicking.
// From Flutter (BSD-3-Clause, see third_party/flutter/LICENSE): `Range::from_node`'s open ends for a progress bar, the
// expand and collapse constants, `sdk_int`, `ACTION_SET_TEXT` and `bundle_get_string` (node.rs header).
//
// Fixes from AccessKit main, one commit each: #806 (a63f202, integer range type) through `Range`; #807 (d5abbd7, adjusting sliders); #803 (c4e9eeb) `is_accessibility_enabled`, asked per raise rather than kept in a global.

// Copyright 2025 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::Role;
use accesskit_consumer::{FullNodeId, NodeRef};
use jni::{
    JNIEnv,
    objects::JObject,
    sys::{jfloat, jint},
};
use std::collections::HashMap;

use crate::Error;

pub(crate) const ACTION_FOCUS: jint = 1 << 0;
pub(crate) const ACTION_CLICK: jint = 1 << 4;
pub(crate) const ACTION_ACCESSIBILITY_FOCUS: jint = 1 << 6;
pub(crate) const ACTION_CLEAR_ACCESSIBILITY_FOCUS: jint = 1 << 7;
pub(crate) const ACTION_NEXT_AT_MOVEMENT_GRANULARITY: jint = 1 << 8;
pub(crate) const ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY: jint = 1 << 9;
pub(crate) const ACTION_SCROLL_FORWARD: jint = 1 << 12;
pub(crate) const ACTION_SCROLL_BACKWARD: jint = 1 << 13;
pub(crate) const ACTION_SET_SELECTION: jint = 1 << 17;
// Parallax, from Flutter: expand and collapse.
pub(crate) const ACTION_EXPAND: jint = 1 << 18;
pub(crate) const ACTION_COLLAPSE: jint = 1 << 19;
pub(crate) const ACTION_SET_TEXT: jint = 1 << 21;
pub(crate) const ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE: &str =
    "ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE";
pub(crate) const ACTION_SET_PROGRESS: jint = 0x0102003d;
// Parallax, from Flutter's AccessibilityBridge: a custom action's Android id is its id plus this ("Value is derived
// from ACTION_TYPE_MASK in AccessibilityNodeInfo.java"), above every standard action id.
pub(crate) const FIRST_RESOURCE_ID: jint = 267386881;

pub(crate) const ACTION_ARGUMENT_MOVEMENT_GRANULARITY_INT: &str =
    "ACTION_ARGUMENT_MOVEMENT_GRANULARITY_INT";
pub(crate) const ACTION_ARGUMENT_EXTEND_SELECTION_BOOLEAN: &str =
    "ACTION_ARGUMENT_EXTEND_SELECTION_BOOLEAN";
pub(crate) const ACTION_ARGUMENT_SELECTION_START_INT: &str = "ACTION_ARGUMENT_SELECTION_START_INT";
pub(crate) const ACTION_ARGUMENT_SELECTION_END_INT: &str = "ACTION_ARGUMENT_SELECTION_END_INT";
pub(crate) const ACTION_ARGUMENT_PROGRESS_VALUE: &str =
    "android.view.accessibility.action.ARGUMENT_PROGRESS_VALUE";

pub(crate) const CONTENT_CHANGE_TYPE_SUBTREE: jint = 1 << 0;

pub(crate) const EVENT_VIEW_CLICKED: jint = 1;
pub(crate) const EVENT_VIEW_SELECTED: jint = 1 << 2;
pub(crate) const EVENT_VIEW_FOCUSED: jint = 1 << 3;
pub(crate) const EVENT_VIEW_TEXT_CHANGED: jint = 1 << 4;
pub(crate) const EVENT_VIEW_HOVER_ENTER: jint = 1 << 7;
pub(crate) const EVENT_VIEW_HOVER_EXIT: jint = 1 << 8;
pub(crate) const EVENT_VIEW_SCROLLED: jint = 1 << 12;
pub(crate) const EVENT_VIEW_TEXT_SELECTION_CHANGED: jint = 1 << 13;
pub(crate) const EVENT_VIEW_ACCESSIBILITY_FOCUSED: jint = 1 << 15;
pub(crate) const EVENT_VIEW_ACCESSIBILITY_FOCUS_CLEARED: jint = 1 << 16;
pub(crate) const EVENT_VIEW_TEXT_TRAVERSED_AT_MOVEMENT_GRANULARITY: jint = 1 << 17;
pub(crate) const EVENT_WINDOW_CONTENT_CHANGED: jint = 1 << 11;

pub(crate) const FOCUS_INPUT: jint = 1;
pub(crate) const FOCUS_ACCESSIBILITY: jint = 2;

pub(crate) const HOST_VIEW_ID: jint = -1;

pub(crate) const LIVE_REGION_NONE: jint = 0;
pub(crate) const LIVE_REGION_POLITE: jint = 1;
pub(crate) const LIVE_REGION_ASSERTIVE: jint = 2;

pub(crate) const MOTION_ACTION_HOVER_MOVE: jint = 7;
pub(crate) const MOTION_ACTION_HOVER_ENTER: jint = 9;
pub(crate) const MOTION_ACTION_HOVER_EXIT: jint = 10;

pub(crate) const MOVEMENT_GRANULARITY_CHARACTER: jint = 1 << 0;
pub(crate) const MOVEMENT_GRANULARITY_WORD: jint = 1 << 1;
pub(crate) const MOVEMENT_GRANULARITY_LINE: jint = 1 << 2;
pub(crate) const MOVEMENT_GRANULARITY_PARAGRAPH: jint = 1 << 3;

// Parallax, from Flutter: `AccessibilityNodeInfo.EXPANDED_STATE_*` (API 36).
pub(crate) const EXPANDED_STATE_COLLAPSED: jint = 1;
pub(crate) const EXPANDED_STATE_FULL: jint = 3;
/// The first API level with `AccessibilityNodeInfo.setExpandedState`.
pub(crate) const API_EXPANDED_STATE: jint = 36;
/// Parallax's: the first API level with `AccessibilityNodeInfo.setFieldRequired`.
pub(crate) const API_FIELD_REQUIRED: jint = 36;

pub(crate) const RANGE_TYPE_INT: jint = 0;
pub(crate) const RANGE_TYPE_FLOAT: jint = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range {
    pub(crate) current: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: Option<f64>,
}

impl Range {
    pub(crate) fn from_node(node: &NodeRef) -> Option<Self> {
        if node.has_value() {
            return None;
        }
        // Parallax, from Flutter's ProgressBarRoleConfigurator: a progress bar without a minimum or a maximum has
        // open ends (negative and positive infinity); other ranges need both.
        let open = matches!(node.role(), Role::ProgressIndicator | Role::Meter);
        let end = |value: Option<f64>, open_end: f64| value.or(open.then_some(open_end));
        Some(Self {
            current: node.numeric_value()?,
            min: end(node.min_numeric_value(), f64::NEG_INFINITY)?,
            max: end(node.max_numeric_value(), f64::INFINITY)?,
            step: node.numeric_value_step(),
        })
    }

    pub(crate) fn range_type(&self) -> jint {
        let is_integral = |value: f64| value.fract() == 0.0;
        if is_integral(self.current)
            && is_integral(self.min)
            && is_integral(self.max)
            && self.step.is_none_or(is_integral)
        {
            RANGE_TYPE_INT
        } else {
            RANGE_TYPE_FLOAT
        }
    }

    pub(crate) fn current_item_index(&self) -> jint {
        if self.max > self.min && self.current >= self.min && self.current <= self.max {
            ((self.current - self.min) * 100.0 / (self.max - self.min)) as jint
        } else {
            0
        }
    }

    pub(crate) fn to_java<'local>(
        self,
        env: &mut JNIEnv<'local>,
    ) -> Result<JObject<'local>, Error> {
        let range_info_class =
            env.find_class("android/view/accessibility/AccessibilityNodeInfo$RangeInfo")?;
        Ok(env
            .call_static_method(
                &range_info_class,
                "obtain",
                "(IFFF)Landroid/view/accessibility/AccessibilityNodeInfo$RangeInfo;",
                &[
                    self.range_type().into(),
                    (self.min as f32).into(),
                    (self.max as f32).into(),
                    (self.current as f32).into(),
                ],
            )?
            .l()?)
    }
}

#[derive(Debug, Default)]
pub(crate) struct NodeIdMap {
    java_to_accesskit: HashMap<jint, FullNodeId>,
    accesskit_to_java: HashMap<FullNodeId, jint>,
    next_java_id: jint,
}

impl NodeIdMap {
    pub(crate) fn get_accesskit_id(&self, java_id: jint) -> Option<FullNodeId> {
        self.java_to_accesskit.get(&java_id).copied()
    }

    pub(crate) fn get_or_create_java_id(&mut self, node: &NodeRef) -> jint {
        if node.is_root() {
            return HOST_VIEW_ID;
        }
        let accesskit_id = node.id();
        if let Some(id) = self.accesskit_to_java.get(&accesskit_id) {
            return *id;
        }
        let java_id = self.next_java_id;
        self.next_java_id += 1;
        self.accesskit_to_java.insert(accesskit_id, java_id);
        self.java_to_accesskit.insert(java_id, accesskit_id);
        java_id
    }
}

pub(crate) fn bundle_contains_key(
    env: &mut JNIEnv,
    bundle: &JObject,
    key: &str,
) -> Result<bool, Error> {
    let key = env.new_string(key)?;
    Ok(env
        .call_method(
            bundle,
            "containsKey",
            "(Ljava/lang/String;)Z",
            &[(&key).into()],
        )?
        .z()?)
}

pub(crate) fn bundle_get_int(env: &mut JNIEnv, bundle: &JObject, key: &str) -> Result<jint, Error> {
    let key = env.new_string(key)?;
    Ok(env
        .call_method(bundle, "getInt", "(Ljava/lang/String;)I", &[(&key).into()])?
        .i()?)
}

pub(crate) fn bundle_get_float(
    env: &mut JNIEnv,
    bundle: &JObject,
    key: &str,
) -> Result<jfloat, Error> {
    let key = env.new_string(key)?;
    Ok(env
        .call_method(
            bundle,
            "getFloat",
            "(Ljava/lang/String;)F",
            &[(&key).into()],
        )?
        .f()?)
}

/// Parallax, for `ACTION_SET_TEXT`: a char sequence argument as a string.
pub(crate) fn bundle_get_string(
    env: &mut JNIEnv,
    bundle: &JObject,
    key: &str,
) -> Result<String, Error> {
    let key = env.new_string(key)?;
    let text = env
        .call_method(
            bundle,
            "getCharSequence",
            "(Ljava/lang/String;)Ljava/lang/CharSequence;",
            &[(&key).into()],
        )?
        .l()?;
    if text.is_null() {
        return Ok(String::new());
    }
    let text = env
        .call_method(&text, "toString", "()Ljava/lang/String;", &[])?
        .l()?;
    Ok(env.get_string(&text.into())?.into())
}

pub(crate) fn bundle_get_bool(
    env: &mut JNIEnv,
    bundle: &JObject,
    key: &str,
) -> Result<bool, Error> {
    let key = env.new_string(key)?;
    Ok(env
        .call_method(
            bundle,
            "getBoolean",
            "(Ljava/lang/String;)Z",
            &[(&key).into()],
        )?
        .z()?)
}

fn get_context<'local>(env: &mut JNIEnv<'local>, view: &JObject) -> Result<JObject<'local>, Error> {
    Ok(env
        .call_method(view, "getContext", "()Landroid/content/Context;", &[])?
        .l()?)
}

/// `Build.VERSION.SDK_INT`.
pub(crate) fn sdk_int(env: &mut JNIEnv) -> Result<jint, Error> {
    Ok(env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
        .i()?)
}

pub(crate) fn get_package_name<'local>(
    env: &mut JNIEnv<'local>,
    view: &JObject,
) -> Result<JObject<'local>, Error> {
    let context = get_context(env, view)?;
    Ok(env
        .call_method(&context, "getPackageName", "()Ljava/lang/String;", &[])?
        .l()?)
}

// AccessKit keeps the manager in a `OnceLock` global; Parallax asks the view's context for it on each raise (two JNI
// calls), so no process-wide state holds a JNI reference (AGENTS.md, no implicit state).
fn accessibility_manager<'local>(
    env: &mut JNIEnv<'local>,
    view: &JObject,
) -> Result<JObject<'local>, Error> {
    let context = get_context(env, view)?;
    let service_name = env.new_string("accessibility")?;
    Ok(env
        .call_method(
            &context,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[(&service_name).into()],
        )?
        .l()?)
}

pub(crate) fn is_accessibility_enabled(env: &mut JNIEnv, view: &JObject) -> Result<bool, Error> {
    let manager = accessibility_manager(env, view)?;
    Ok(env.call_method(&manager, "isEnabled", "()Z", &[])?.z()?)
}
