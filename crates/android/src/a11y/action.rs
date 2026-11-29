// Ported from AccessKit/accesskit platforms/android/src/action.rs @ accesskit_android-v0.7.5
// (c88605b96d04431f9c3c792464a0f2f253480e94). Copyright 2025 The AccessKit Authors. MIT OR Apache-2.0, see
// LICENSE-ACCESSKIT. Parallax changes: JNI failures return `Error` instead of panicking.
//
// Fixes from AccessKit main, one commit each: #807 (d5abbd7, adjusting sliders).
// From Flutter (BSD-3-Clause, see third_party/flutter/LICENSE): `SetText` (node.rs header).

// Copyright 2025 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use jni::{
    JNIEnv,
    objects::JObject,
    sys::{jfloat, jint},
};

use super::util::*;
use crate::Error;

#[derive(Debug)]
pub(crate) enum PlatformActionInner {
    Simple {
        action: jint,
    },
    SetTextSelection {
        anchor: jint,
        focus: jint,
    },
    CollapseTextSelection,
    TraverseText {
        granularity: jint,
        forward: bool,
        extend_selection: bool,
    },
    SetProgress {
        value: jfloat,
    },
    /// Parallax, from Flutter's `performSetText`: `ACTION_SET_TEXT`'s text (empty without one).
    SetText {
        text: String,
    },
}

#[derive(Debug)]
pub(crate) struct PlatformAction(pub(crate) PlatformActionInner);

impl PlatformAction {
    pub(crate) fn from_java(
        env: &mut JNIEnv,
        action: jint,
        arguments: &JObject,
    ) -> Result<Option<Self>, Error> {
        match action {
            ACTION_SET_SELECTION => {
                if !(!arguments.is_null()
                    && bundle_contains_key(env, arguments, ACTION_ARGUMENT_SELECTION_START_INT)?
                    && bundle_contains_key(env, arguments, ACTION_ARGUMENT_SELECTION_END_INT)?)
                {
                    return Ok(Some(Self(PlatformActionInner::CollapseTextSelection)));
                }
                let anchor = bundle_get_int(env, arguments, ACTION_ARGUMENT_SELECTION_START_INT)?;
                let focus = bundle_get_int(env, arguments, ACTION_ARGUMENT_SELECTION_END_INT)?;
                Ok(Some(Self(PlatformActionInner::SetTextSelection {
                    anchor,
                    focus,
                })))
            }
            ACTION_NEXT_AT_MOVEMENT_GRANULARITY | ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY => {
                if arguments.is_null()
                    || !bundle_contains_key(
                        env,
                        arguments,
                        ACTION_ARGUMENT_MOVEMENT_GRANULARITY_INT,
                    )?
                {
                    return Ok(None);
                }
                let granularity =
                    bundle_get_int(env, arguments, ACTION_ARGUMENT_MOVEMENT_GRANULARITY_INT)?;
                let forward = action == ACTION_NEXT_AT_MOVEMENT_GRANULARITY;
                let extend_selection =
                    bundle_get_bool(env, arguments, ACTION_ARGUMENT_EXTEND_SELECTION_BOOLEAN)?;
                Ok(Some(Self(PlatformActionInner::TraverseText {
                    granularity,
                    forward,
                    extend_selection,
                })))
            }
            ACTION_SET_PROGRESS => {
                if arguments.is_null()
                    || !bundle_contains_key(env, arguments, ACTION_ARGUMENT_PROGRESS_VALUE)?
                {
                    return Ok(None);
                }
                let value = bundle_get_float(env, arguments, ACTION_ARGUMENT_PROGRESS_VALUE)?;
                Ok(Some(Self(PlatformActionInner::SetProgress { value })))
            }
            ACTION_SET_TEXT => {
                let text = if !arguments.is_null()
                    && bundle_contains_key(env, arguments, ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE)?
                {
                    bundle_get_string(env, arguments, ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE)?
                } else {
                    String::new()
                };
                Ok(Some(Self(PlatformActionInner::SetText { text })))
            }
            _ => Ok(Some(Self(PlatformActionInner::Simple { action }))),
        }
    }
}
