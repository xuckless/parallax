// Ported from AccessKit/accesskit platforms/android/src/node.rs @ accesskit_android-v0.7.5
// (c88605b96d04431f9c3c792464a0f2f253480e94). Copyright 2025 The AccessKit Authors. MIT OR Apache-2.0, see
// LICENSE-ACCESSKIT; derived from Chromium, see LICENSE-ACCESSKIT-CHROMIUM. Parallax changes: JNI failures return
// `Error` instead of panicking; `is_checked` reads `toggled()` without unwrapping it.
// Added: the `native_view` argument, a node's real Android View child (docs/android-a11y.md#native-views).
//
// AccessKit #841 (main d62a496, "Avoid disclosing the content of password inputs") masks password text inside
// accesskit_consumer (0.39); this crate reads consumer 0.38, so GPUI masks every password (and every grafted tree)
// before the adapter sees it (patch 0081), and the adapter's SET_TEXT prediction masks its text (adapter.rs).
//
// Fixes from AccessKit main, one commit each: #795 (c978212, live regions) in `content_description`, `text`; #806 (a63f202, integer range type) through `Range`; #807 (d5abbd7, adjusting sliders).

// Gaps AccessKit leaves, from Flutter's engine/src/flutter/shell/platform/android/io/flutter/view/
// BaseRoleConfigurator.java and its role configurators @ 3.50.1 (Copyright 2014 The Flutter Authors,
// BSD-3-Clause, see third_party/flutter/LICENSE), one commit each:
// - `MenuRoleConfigurator`, `ComboBoxRoleConfigurator`: a menu is a `Spinner`; both can open a popup (`can_open_popup`).
// - `ProgressBarRoleConfigurator`: a progress bar without bounds has open ends (`Range::from_node`, util.rs).
// - `configureTappable`: a node with the click action is clickable (`has_click_action`).
// - `configureHeading`: a heading is one (`is_heading`).
// - `configureLabelAndValue`, `SemanticsNode.getTextFieldHint`: a text field's label and placeholder are its hint, not its description (`hint`).
// - `configureCollection`, `configureCollectionItem`: a set's container and items get collection info (`collection`, `collection_item`), from GPUI's set size and positions.
// - `configureExpanded`, `performAction`'s `ACTION_EXPAND` / `ACTION_COLLAPSE`: an expandable node's state and actions from API 36 (`expanded_state`), and the actions reach GPUI (adapter.rs).
// - `configureCustomActions`, `performAction`'s default branch, `FIRST_RESOURCE_ID` (AccessibilityBridge.java): each
//   AccessKit custom action is an `AccessibilityAction(id + FIRST_RESOURCE_ID, description)`, and that id performed
//   asks GPUI for the custom action (`custom_actions`, adapter.rs).
// - `createAccessibilityNodeInfo`'s `setViewIdResourceName(semanticsNode.identifier)`: a node's author id is its
//   resource id, which uiautomator and Espresso find it by (`view_id_resource_name`).
// - `configureClipboard`, `performSetText`: an editable field takes `ACTION_SET_TEXT` (`supports_set_text`), which sets its value and is predicted in the adapter's tree (action.rs, adapter.rs).
//
// Parallax's, for GPUI patch 0108's setters (neither AccessKit nor Flutter maps them on Android): any node with
// `has_popup` can open a popup; `invalid` is `setContentInvalid` (TalkBack reads "invalid"); `required` is
// `setFieldRequired` from API 36 (`is_content_invalid`, `is_field_required`).

// Copyright 2025 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from Chromium's accessibility abstraction.
// Copyright 2018 The Chromium Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use accesskit::{Action, Live, Role, Toggled};
use accesskit_consumer::NodeRef;
use jni::{
    JNIEnv,
    objects::{GlobalRef, JObject},
    sys::jint,
};

use super::{filter, util::*};
use crate::Error;

pub(crate) fn add_action(env: &mut JNIEnv, node_info: &JObject, action: jint) -> Result<(), Error> {
    // Note: We're using the deprecated addAction signature.
    // But this one is much easier to call from JNI since it uses
    // a simple integer constant. Revisit if Android ever gets strict
    // about prohibiting deprecated methods for applications targeting
    // newer SDKs.
    env.call_method(node_info, "addAction", "(I)V", &[action.into()])?;
    Ok(())
}

/// Parallax's seam for native views: the app's real Android `View` that a node stands for, if any.
pub(crate) type NativeViewOf<'a> = &'a dyn Fn(&NodeRef) -> Option<GlobalRef>;

/// Parallax's seam for hovers: whether a node stands for a native `View` (whose own hover handling reads it).
pub(crate) type IsNativeView<'a> = &'a dyn Fn(&NodeRef) -> bool;

pub(crate) struct NodeWrapper<'a>(pub(crate) &'a NodeRef<'a>);

/// A list's size in a node info's `CollectionInfo` (never hierarchical).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Collection {
    pub(crate) rows: jint,
    pub(crate) columns: jint,
}

/// An item's place in its list: a `CollectionItemInfo` spanning one row and one column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CollectionItem {
    pub(crate) row: jint,
    pub(crate) column: jint,
}

/// Whether `node` scrolls sideways only (Flutter: `SCROLL_LEFT` or `SCROLL_RIGHT`, no vertical scrolling).
fn is_horizontal(node: &NodeRef) -> bool {
    let supports = |action| node.supports_action(action, &filter);
    (supports(Action::ScrollLeft) || supports(Action::ScrollRight))
        && !(supports(Action::ScrollUp) || supports(Action::ScrollDown))
}

impl NodeWrapper<'_> {
    fn is_editable(&self) -> bool {
        self.0.is_text_input() && !self.0.is_read_only()
    }

    fn is_enabled(&self) -> bool {
        !self.0.is_disabled()
    }

    pub(crate) fn is_focusable(&self) -> bool {
        self.0.is_focusable(&filter) && self.0.role() != Role::ScrollView
    }

    fn is_focused(&self) -> bool {
        self.0.is_focused()
    }

    fn is_password(&self) -> bool {
        self.0.role() == Role::PasswordInput
    }

    pub(crate) fn is_checkable(&self) -> bool {
        self.0.toggled().is_some()
    }

    pub(crate) fn is_checked(&self) -> bool {
        match self.0.toggled() {
            None | Some(Toggled::False) => false,
            Some(Toggled::True) => true,
            Some(Toggled::Mixed) => true,
        }
    }

    fn is_scrollable(&self) -> bool {
        self.0.supports_action(Action::ScrollDown, &filter)
            || self.0.supports_action(Action::ScrollLeft, &filter)
            || self.0.supports_action(Action::ScrollRight, &filter)
            || self.0.supports_action(Action::ScrollUp, &filter)
    }

    fn is_selected(&self) -> bool {
        self.0.is_selected().unwrap_or(false)
    }

    pub(crate) fn range(&self) -> Option<Range> {
        Range::from_node(self.0)
    }

    pub(crate) fn supports_set_progress(&self) -> bool {
        self.range().is_some() && self.0.supports_action(Action::SetValue, &filter)
    }

    fn is_range_control(&self) -> bool {
        self.0.supports_increment(&filter) || self.0.supports_decrement(&filter)
    }

    pub(crate) fn content_description(&self) -> Option<String> {
        if self.0.label_comes_from_value() {
            self.0.value()
        } else {
            self.0.label()
        }
    }

    /// Flutter's `setViewIdResourceName(identifier)`: the author id (GPUI's `accessibility_id`), empty without one.
    pub(crate) fn view_id_resource_name(&self) -> &str {
        self.0.author_id().unwrap_or_default()
    }

    pub(crate) fn url(&self) -> Option<&str> {
        if self.0.supports_url() || self.0.role() == Role::Image {
            self.0.url()
        } else {
            None
        }
    }

    pub(crate) fn text(&self) -> Option<String> {
        let mut value = None;
        if !self.0.label_comes_from_value() {
            value = self.0.value();
        }
        value.or_else(|| {
            self.0
                .supports_text_ranges()
                .then(|| self.0.document_range().text())
        })
    }

    pub(crate) fn text_selection(&self) -> Option<(usize, usize)> {
        if !self.is_focused() {
            return None;
        }
        self.0.text_selection().map(|range| {
            (
                range.start().to_global_utf16_index(),
                range.end().to_global_utf16_index(),
            )
        })
    }

    /// AccessKit's role → Android widget class table. To extend: add the role to its class's arm.
    pub(crate) fn class_name(&self) -> &str {
        match self.0.role() {
            Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::EmailInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::PhoneNumberInput
            | Role::UrlInput => "android.widget.EditText",
            Role::Slider => "android.widget.SeekBar",
            Role::ColorWell
            | Role::ComboBox
            | Role::Menu
            | Role::EditableComboBox
            | Role::DateInput
            | Role::DateTimeInput
            | Role::WeekInput
            | Role::MonthInput
            | Role::TimeInput => "android.widget.Spinner",
            Role::Button => {
                if self.0.supports_toggle() {
                    "android.widget.ToggleButton"
                } else {
                    "android.widget.Button"
                }
            }
            Role::PdfActionableHighlight => "android.widget.Button",
            Role::CheckBox => "android.widget.CheckBox",
            Role::RadioButton => "android.widget.RadioButton",
            Role::RadioGroup => "android.widget.RadioGroup",
            Role::Switch => "android.widget.ToggleButton",
            Role::Canvas | Role::Image | Role::SvgRoot => "android.widget.ImageView",
            Role::Meter | Role::ProgressIndicator => "android.widget.ProgressBar",
            Role::TabList => "android.widget.TabWidget",
            Role::Grid | Role::Table | Role::TreeGrid => "android.widget.GridView",
            Role::DescriptionList | Role::List | Role::ListBox | Role::ScrollView => {
                "android.widget.ListView"
            }
            Role::Dialog | Role::AlertDialog => "android.app.Dialog",
            Role::RootWebArea => "android.webkit.WebView",
            Role::MenuItem | Role::MenuItemCheckBox | Role::MenuItemRadio => {
                "android.view.MenuItem"
            }
            Role::Label => "android.widget.TextView",
            _ => "android.view.View",
        }
    }

    /// Flutter's `configureLabelAndValue`: a text field's hint is its label and placeholder, joined by ", "
    /// (`getTextFieldHint`), in place of a content description. `None` for other nodes.
    pub(crate) fn hint(&self) -> Option<String> {
        if !self.0.is_text_input() {
            return None;
        }
        let words = [
            self.0.label(),
            self.0.data().placeholder().map(str::to_string),
        ];
        let words: Vec<String> = words
            .into_iter()
            .flatten()
            .filter(|word| !word.is_empty())
            .collect();
        (!words.is_empty()).then(|| words.join(", "))
    }

    /// Flutter's `configureCollection`: a container of a set of more than one item (GPUI's set size, from
    /// `aria_size_of_set`) is a one-column list, or a one-row one when it scrolls sideways.
    pub(crate) fn collection(&self) -> Option<Collection> {
        let count = self.0.size_of_set().filter(|count| *count > 1)? as jint;
        Some(if is_horizontal(self.0) {
            Collection {
                rows: 1,
                columns: count,
            }
        } else {
            Collection {
                rows: count,
                columns: 1,
            }
        })
    }

    /// Flutter's `configureCollectionItem`: an item with a position in a container's set (`aria_position_in_set`)
    /// is that row of a list, or that column of a sideways one.
    pub(crate) fn collection_item(&self) -> Option<CollectionItem> {
        let index = self.0.position_in_set()? as jint;
        let mut parent = self.0.filtered_parent(&filter);
        while let Some(container) = parent {
            if let Some(collection) = NodeWrapper(&container).collection() {
                return Some(if collection.rows == 1 {
                    CollectionItem {
                        row: 0,
                        column: index,
                    }
                } else {
                    CollectionItem {
                        row: index,
                        column: 0,
                    }
                });
            }
            parent = container.filtered_parent(&filter);
        }
        None
    }

    /// Flutter's `configureExpanded` (API 36): an expandable node's `EXPANDED_STATE_*`, `None` for one that is not.
    pub(crate) fn expanded_state(&self) -> Option<jint> {
        self.0.data().is_expanded().map(|expanded| {
            if expanded {
                EXPANDED_STATE_FULL
            } else {
                EXPANDED_STATE_COLLAPSED
            }
        })
    }

    /// Flutter's `configureClipboard` (`ACTION_SET_TEXT`): an editable field GPUI can set the value of.
    pub(crate) fn supports_set_text(&self) -> bool {
        self.is_editable() && self.0.supports_action(Action::SetValue, &filter)
    }

    /// Flutter's `configureCustomActions`: each custom action as its Android action id (`id + FIRST_RESOURCE_ID`) and
    /// label. An id that has no such Android id (negative, or past `jint`'s end) is left out: it would collide with
    /// a standard action.
    pub(crate) fn custom_actions(&self) -> impl Iterator<Item = (jint, &str)> + '_ {
        self.0.data().custom_actions().iter().filter_map(|action| {
            let android = action
                .id
                .checked_add(FIRST_RESOURCE_ID)
                .filter(|_| action.id >= 0)?;
            Some((android, &*action.description))
        })
    }

    /// Flutter's `configureHeading` (`headingLevel > 0`): AccessKit's heading role.
    pub(crate) fn is_heading(&self) -> bool {
        self.0.role() == Role::Heading
    }

    fn can_focus(&self) -> bool {
        self.is_focusable() && !self.0.is_focused()
    }

    /// Whether the node info gets the click action, and with it (Flutter's `configureTappable`) the clickable flag.
    pub(crate) fn has_click_action(&self) -> bool {
        // Without a click action, TalkBack handles a double-tap on a range
        // control by tapping its center which can be useful to quickly
        // set a slider value in the middle.
        self.0.is_clickable(&filter) || (self.can_focus() && !self.is_range_control())
    }

    /// Flutter's `ComboBoxRoleConfigurator` and `MenuRoleConfigurator`: a combo box or a menu opens a popup; so
    /// does any node that says it has one (`aria_has_popup`: a menu button, a date field).
    pub(crate) fn can_open_popup(&self) -> bool {
        matches!(
            self.0.role(),
            Role::ComboBox | Role::EditableComboBox | Role::Menu
        ) || self.0.has_popup().is_some()
    }

    /// `setContentInvalid`: the node's value is invalid (`aria_invalid`).
    pub(crate) fn is_content_invalid(&self) -> bool {
        self.0.data().invalid().is_some()
    }

    /// `setFieldRequired` (API 36): the user must fill the node in (`aria_required`).
    pub(crate) fn is_field_required(&self) -> bool {
        self.0.is_required()
    }

    pub(crate) fn scroll_x(&self) -> Option<jint> {
        self.0
            .scroll_x()
            .map(|value| (value - self.0.scroll_x_min().unwrap_or(0.0)) as jint)
    }

    pub(crate) fn max_scroll_x(&self) -> Option<jint> {
        self.0
            .scroll_x_max()
            .map(|value| (value - self.0.scroll_x_min().unwrap_or(0.0)) as jint)
    }

    pub(crate) fn scroll_y(&self) -> Option<jint> {
        self.0
            .scroll_y()
            .map(|value| (value - self.0.scroll_y_min().unwrap_or(0.0)) as jint)
    }

    pub(crate) fn max_scroll_y(&self) -> Option<jint> {
        self.0
            .scroll_y_max()
            .map(|value| (value - self.0.scroll_y_min().unwrap_or(0.0)) as jint)
    }

    pub(crate) fn populate_node_info(
        &self,
        env: &mut JNIEnv,
        host: &JObject,
        id_map: &mut NodeIdMap,
        node_info: &JObject,
        native_view: NativeViewOf,
    ) -> Result<(), Error> {
        for child in self.0.filtered_children(&filter) {
            // Parallax: a node that stands for a native view is that View itself, so services read the View's own
            // tree in place (docs/android-a11y.md#native-views).
            if let Some(view) = native_view(&child) {
                env.call_method(
                    node_info,
                    "addChild",
                    "(Landroid/view/View;)V",
                    &[view.as_obj().into()],
                )?;
                continue;
            }
            env.call_method(
                node_info,
                "addChild",
                "(Landroid/view/View;I)V",
                &[host.into(), id_map.get_or_create_java_id(&child).into()],
            )?;
        }
        if let Some(parent) = self.0.filtered_parent(&filter) {
            if parent.is_root() {
                env.call_method(
                    node_info,
                    "setParent",
                    "(Landroid/view/View;)V",
                    &[host.into()],
                )?;
            } else {
                env.call_method(
                    node_info,
                    "setParent",
                    "(Landroid/view/View;I)V",
                    &[host.into(), id_map.get_or_create_java_id(&parent).into()],
                )?;
            }
        }

        if let Some(rect) = self.0.bounding_box() {
            let location = env.new_int_array(2)?;
            env.call_method(host, "getLocationOnScreen", "([I)V", &[(&location).into()])?;
            let mut location_buf = [0; 2];
            env.get_int_array_region(&location, 0, &mut location_buf)?;
            let host_screen_x = location_buf[0];
            let host_screen_y = location_buf[1];
            let android_rect_class = env.find_class("android/graphics/Rect")?;
            let android_rect = env.new_object(
                &android_rect_class,
                "(IIII)V",
                &[
                    ((rect.x0 as jint) + host_screen_x).into(),
                    ((rect.y0 as jint) + host_screen_y).into(),
                    ((rect.x1 as jint) + host_screen_x).into(),
                    ((rect.y1 as jint) + host_screen_y).into(),
                ],
            )?;
            env.call_method(
                node_info,
                "setBoundsInScreen",
                "(Landroid/graphics/Rect;)V",
                &[(&android_rect).into()],
            )?;
        }

        if self.is_checkable() {
            env.call_method(node_info, "setCheckable", "(Z)V", &[true.into()])?;
            env.call_method(node_info, "setChecked", "(Z)V", &[self.is_checked().into()])?;
        }
        env.call_method(
            node_info,
            "setEditable",
            "(Z)V",
            &[self.is_editable().into()],
        )?;
        env.call_method(node_info, "setEnabled", "(Z)V", &[self.is_enabled().into()])?;
        env.call_method(
            node_info,
            "setFocusable",
            "(Z)V",
            &[self.is_focusable().into()],
        )?;
        env.call_method(node_info, "setFocused", "(Z)V", &[self.is_focused().into()])?;
        env.call_method(
            node_info,
            "setPassword",
            "(Z)V",
            &[self.is_password().into()],
        )?;
        env.call_method(
            node_info,
            "setScrollable",
            "(Z)V",
            &[self.is_scrollable().into()],
        )?;
        env.call_method(
            node_info,
            "setSelected",
            "(Z)V",
            &[self.is_selected().into()],
        )?;
        // TBD: When, if ever, should the visible-to-user property be false?
        env.call_method(node_info, "setVisibleToUser", "(Z)V", &[true.into()])?;
        let resource_name = env.new_string(self.view_id_resource_name())?;
        env.call_method(
            node_info,
            "setViewIdResourceName",
            "(Ljava/lang/String;)V",
            &[(&resource_name).into()],
        )?;
        if let Some(hint) = self.hint() {
            let hint = env.new_string(hint)?;
            env.call_method(
                node_info,
                "setHintText",
                "(Ljava/lang/CharSequence;)V",
                &[(&hint).into()],
            )?;
        } else if let Some(desc) = self.content_description() {
            let desc = env.new_string(desc)?;
            env.call_method(
                node_info,
                "setContentDescription",
                "(Ljava/lang/CharSequence;)V",
                &[(&desc).into()],
            )?;
        }

        if let Some(text) = self.text() {
            let text = env.new_string(text)?;
            env.call_method(
                node_info,
                "setText",
                "(Ljava/lang/CharSequence;)V",
                &[(&text).into()],
            )?;
        }
        if let Some((start, end)) = self.text_selection() {
            env.call_method(
                node_info,
                "setTextSelection",
                "(II)V",
                &[(start as jint).into(), (end as jint).into()],
            )?;
        }

        if let Some(url) = self.url() {
            let extras = env
                .call_method(node_info, "getExtras", "()Landroid/os/Bundle;", &[])?
                .l()?;
            let key = env.new_string("AccessibilityNodeInfo.targetUrl")?;
            let value = env.new_string(url)?;
            env.call_method(
                &extras,
                "putString",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[(&key).into(), (&value).into()],
            )?;
        }

        env.call_method(node_info, "setHeading", "(Z)V", &[self.is_heading().into()])?;
        let expanded_state = match self.expanded_state() {
            Some(state) if sdk_int(env)? >= API_EXPANDED_STATE => Some(state),
            Some(_) | None => None,
        };
        if let Some(state) = expanded_state {
            env.call_method(node_info, "setExpandedState", "(I)V", &[state.into()])?;
            if self.0.supports_action(Action::Expand, &filter) {
                add_action(env, node_info, ACTION_EXPAND)?;
            }
            if self.0.supports_action(Action::Collapse, &filter) {
                add_action(env, node_info, ACTION_COLLAPSE)?;
            }
        }
        if let Some(Collection { rows, columns }) = self.collection() {
            let class =
                env.find_class("android/view/accessibility/AccessibilityNodeInfo$CollectionInfo")?;
            let info = env
                .call_static_method(
                    &class,
                    "obtain",
                    "(IIZ)Landroid/view/accessibility/AccessibilityNodeInfo$CollectionInfo;",
                    &[rows.into(), columns.into(), false.into()],
                )?
                .l()?;
            env.call_method(
                node_info,
                "setCollectionInfo",
                "(Landroid/view/accessibility/AccessibilityNodeInfo$CollectionInfo;)V",
                &[(&info).into()],
            )?;
        }
        if let Some(CollectionItem { row, column }) = self.collection_item() {
            let class = env.find_class(
                "android/view/accessibility/AccessibilityNodeInfo$CollectionItemInfo",
            )?;
            let info = env
                .call_static_method(
                    &class,
                    "obtain",
                    "(IIIIZ)Landroid/view/accessibility/AccessibilityNodeInfo$CollectionItemInfo;",
                    &[
                        row.into(),
                        1.into(),
                        column.into(),
                        1.into(),
                        self.is_heading().into(),
                    ],
                )?
                .l()?;
            env.call_method(
                node_info,
                "setCollectionItemInfo",
                "(Landroid/view/accessibility/AccessibilityNodeInfo$CollectionItemInfo;)V",
                &[(&info).into()],
            )?;
        }
        if self.can_open_popup() {
            env.call_method(node_info, "setCanOpenPopup", "(Z)V", &[true.into()])?;
        }
        if self.is_content_invalid() {
            env.call_method(node_info, "setContentInvalid", "(Z)V", &[true.into()])?;
        }
        if self.is_field_required() && sdk_int(env)? >= API_FIELD_REQUIRED {
            env.call_method(node_info, "setFieldRequired", "(Z)V", &[true.into()])?;
        }

        let class_name = env.new_string(self.class_name())?;
        env.call_method(
            node_info,
            "setClassName",
            "(Ljava/lang/CharSequence;)V",
            &[(&class_name).into()],
        )?;

        let can_focus = self.can_focus();
        if self.has_click_action() {
            add_action(env, node_info, ACTION_CLICK)?;
            env.call_method(node_info, "setClickable", "(Z)V", &[true.into()])?;
        }
        if can_focus {
            add_action(env, node_info, ACTION_FOCUS)?;
        }
        if self.supports_set_text() {
            add_action(env, node_info, ACTION_SET_TEXT)?;
        }
        if self.0.supports_text_ranges() {
            add_action(env, node_info, ACTION_SET_SELECTION)?;
            add_action(env, node_info, ACTION_NEXT_AT_MOVEMENT_GRANULARITY)?;
            add_action(env, node_info, ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY)?;
            env.call_method(
                node_info,
                "setMovementGranularities",
                "(I)V",
                &[(MOVEMENT_GRANULARITY_CHARACTER
                    | MOVEMENT_GRANULARITY_WORD
                    | MOVEMENT_GRANULARITY_LINE
                    | MOVEMENT_GRANULARITY_PARAGRAPH)
                    .into()],
            )?;
        }
        if self.0.supports_action(Action::ScrollLeft, &filter)
            || self.0.supports_action(Action::ScrollUp, &filter)
            || self.0.supports_decrement(&filter)
        {
            add_action(env, node_info, ACTION_SCROLL_BACKWARD)?;
        }
        if self.0.supports_action(Action::ScrollRight, &filter)
            || self.0.supports_action(Action::ScrollDown, &filter)
            || self.0.supports_increment(&filter)
        {
            add_action(env, node_info, ACTION_SCROLL_FORWARD)?;
        }

        if let Some(range) = self.range() {
            let range_info = range.to_java(env)?;
            env.call_method(
                node_info,
                "setRangeInfo",
                "(Landroid/view/accessibility/AccessibilityNodeInfo$RangeInfo;)V",
                &[(&range_info).into()],
            )?;
        }
        if self.supports_set_progress() {
            let action_class = env.find_class(
                "android/view/accessibility/AccessibilityNodeInfo$AccessibilityAction",
            )?;
            let action = env
                .get_static_field(
                    &action_class,
                    "ACTION_SET_PROGRESS",
                    "Landroid/view/accessibility/AccessibilityNodeInfo$AccessibilityAction;",
                )?
                .l()?;
            env.call_method(
                node_info,
                "addAction",
                "(Landroid/view/accessibility/AccessibilityNodeInfo$AccessibilityAction;)V",
                &[(&action).into()],
            )?;
        }

        for (id, label) in self.custom_actions() {
            let action_class = env.find_class(
                "android/view/accessibility/AccessibilityNodeInfo$AccessibilityAction",
            )?;
            let label = env.new_string(label)?;
            let action = env.new_object(
                &action_class,
                "(ILjava/lang/CharSequence;)V",
                &[id.into(), (&label).into()],
            )?;
            env.call_method(
                node_info,
                "addAction",
                "(Landroid/view/accessibility/AccessibilityNodeInfo$AccessibilityAction;)V",
                &[(&action).into()],
            )?;
        }

        let live = match self.0.live() {
            Live::Off => LIVE_REGION_NONE,
            Live::Polite => LIVE_REGION_POLITE,
            Live::Assertive => LIVE_REGION_ASSERTIVE,
        };
        env.call_method(node_info, "setLiveRegion", "(I)V", &[live.into()])?;
        Ok(())
    }
}
