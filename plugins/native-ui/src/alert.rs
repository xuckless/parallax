// Ported from microsoft/react-native-macos packages/react-native/React/CoreModules/RCTActionSheetManager.mm
// (`showActionSheetWithOptions:` and `presentMenu`: the cancel button is what dismissing chooses and is left out of
// a desktop menu, which opens under its anchor or at the pointer without one) @ react-native-macos@0.83.0.
// Copyright (c) Meta Platforms, Inc. and affiliates. MIT, see third_party/react-native/LICENSE.
//
// Dropped: RN's callbacks map, `disabledButtonIndices` and its index that skips the cancel button (a fix: each row
// keeps its action's own index). Ported as the rule only (`sheet_rows`, `desktop_sheet`); macos.rs, win32.rs,
// android.rs and ios/RCTActionSheetManager.mm show it.

//! Alerts and action sheets: a title, a message and a choice of buttons.

use parallax::gpui::{
    App, Bounds, Pixels, Point, PromptButton, PromptLevel, SharedString, Task, Window, px,
};

use crate::fallback::{self, Look};
use crate::menu::Row;
use crate::pending::{self, Answer, Guard, Outcome};
use crate::route::Drawn;
use crate::{Error, Item, native};

/// What a button does to the person's data: the OS styles it (iOS's cancel and destructive styles, macOS's
/// destructive action), the fallback colours it, and Escape or back choose the `Cancel` one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonRole {
    /// An ordinary choice.
    Default,
    /// Leaves things as they were; Escape, back and a press outside a sheet choose it.
    Cancel,
    /// Deletes or discards.
    Destructive,
}

/// One button of an [`Alert`] or one action of an [`ActionSheet`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AlertButton {
    /// Its label.
    pub label: SharedString,
    /// Its role.
    pub role: ButtonRole,
}

impl AlertButton {
    /// An ordinary button.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            role: ButtonRole::Default,
        }
    }

    /// The button that leaves things as they were.
    pub fn cancel(label: impl Into<SharedString>) -> Self {
        Self {
            role: ButtonRole::Cancel,
            ..Self::new(label)
        }
    }

    /// A button that deletes or discards.
    pub fn destructive(label: impl Into<SharedString>) -> Self {
        Self {
            role: ButtonRole::Destructive,
            ..Self::new(label)
        }
    }
}

/// An alert: [`alert`] shows it over the window and answers the index of the chosen button.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Alert {
    /// The question or statement.
    pub title: SharedString,
    /// More detail under the title.
    pub message: Option<SharedString>,
    /// The buttons, in the order the app gives them (each OS lays them out its own way).
    pub buttons: Vec<AlertButton>,
}

impl Alert {
    /// An alert with a title and no buttons yet.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            message: None,
            buttons: Vec::new(),
        }
    }

    /// Detail under the title.
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Adds a button after the others.
    pub fn button(mut self, button: AlertButton) -> Self {
        self.buttons.push(button);
        self
    }
}

/// An action sheet: a list of actions from the bottom of a phone's screen, or a popover at `anchor` on an iPad and
/// a desktop. [`action_sheet`] answers the index of the chosen action.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ActionSheet {
    /// A title above the actions.
    pub title: Option<SharedString>,
    /// Detail under the title.
    pub message: Option<SharedString>,
    /// The actions; one with the `Cancel` role is what dismissing chooses.
    pub actions: Vec<AlertButton>,
    /// The element it opened from, in window coordinates: where a popover points.
    pub anchor: Bounds<Pixels>,
}

impl ActionSheet {
    /// A sheet opened from `anchor` with no actions yet.
    pub fn new(anchor: Bounds<Pixels>) -> Self {
        Self {
            title: None,
            message: None,
            actions: Vec::new(),
            anchor,
        }
    }

    /// A title above the actions.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Detail under the title.
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Adds an action after the others.
    pub fn action(mut self, action: AlertButton) -> Self {
        self.actions.push(action);
        self
    }
}

fn index(answer: Answer) -> Option<Option<usize>> {
    match answer {
        Answer::Index(index) => Some(Some(index)),
        _ => None,
    }
}

/// Shows `alert` over `window`. Answers the chosen button's index; Escape and back choose the `Cancel` button,
/// and with none the alert stays until a button is chosen. `None` when the OS dismissed it without a choice.
pub fn alert(
    window: &mut Window,
    cx: &mut App,
    alert: Alert,
) -> Task<Result<Option<usize>, Error>> {
    pending::present(
        window,
        cx,
        Item::Alert,
        move |drawn, token, window, cx| match drawn {
            // The OS's alert through GPUI's own prompt (NSAlert, TaskDialog, UIAlertController, AlertDialog).
            Drawn::Native => {
                let destructive = alert
                    .buttons
                    .iter()
                    .any(|b| b.role == ButtonRole::Destructive);
                let level = match destructive {
                    true => PromptLevel::Warning,
                    false => PromptLevel::Info,
                };
                let buttons: Vec<PromptButton> = alert
                    .buttons
                    .iter()
                    .map(|button| match button.role {
                        ButtonRole::Cancel => PromptButton::cancel(button.label.clone()),
                        ButtonRole::Default | ButtonRole::Destructive => {
                            PromptButton::new(button.label.clone())
                        }
                    })
                    .collect();
                let chosen =
                    window.prompt(level, &alert.title, alert.message.as_deref(), &buttons, cx);
                cx.spawn(async move |_| {
                    let index = chosen.await.ok().map(Answer::Index);
                    pending::finish(token, Outcome::chosen(index));
                })
                .detach();
                Ok(())
            }
            Drawn::Fallback => {
                let guard = Guard::new(token);
                fallback::choice(
                    window,
                    cx,
                    Look::Alert,
                    Some(alert.title),
                    alert.message,
                    alert.buttons,
                    move |choice, _, _| guard.finish(Outcome::chosen(choice.map(Answer::Index))),
                )
            }
        },
        index,
        None,
    )
}

/// Shows `sheet` from its anchor. Answers the chosen action's index; dismissing it (Escape, back, a press outside)
/// chooses the `Cancel` action, or answers `None` when there is none. A sheet with no actions is
/// [`Error::Invalid`]: there would be nothing to choose and, on a phone, no way out.
pub fn action_sheet(
    window: &mut Window,
    cx: &mut App,
    sheet: ActionSheet,
) -> Task<Result<Option<usize>, Error>> {
    if sheet.actions.is_empty() {
        return Task::ready(Err(Error::Invalid {
            reason: "action_sheet: no actions".into(),
        }));
    }
    // Native on iOS (UIAlertController's action sheet, React Native's RCTActionSheetManager), macOS and Windows (a
    // menu at the anchor, `desktop_sheet`) and Android (the list dialog).
    pending::present(
        window,
        cx,
        Item::ActionSheet,
        move |drawn, token, window, cx| match drawn {
            Drawn::Native => native::action_sheet(token, window, cx, sheet),
            Drawn::Fallback => {
                let guard = Guard::new(token);
                fallback::choice(
                    window,
                    cx,
                    Look::Sheet,
                    sheet.title,
                    sheet.message,
                    sheet.actions,
                    move |choice, _, _| guard.finish(Outcome::chosen(choice.map(Answer::Index))),
                )
            }
        },
        index,
        None,
    )
}

/// React Native's action sheet rule (`RCTActionSheetManager.mm`, iOS and macOS): the first `Cancel` action is what
/// dismissing chooses, and every other action is a row that keeps its own index (RN-macos skips the index of the
/// cancel button; not copied). Answers the rows with their indices and the cancel index.
pub(crate) fn sheet_rows(actions: &[AlertButton]) -> (Vec<(usize, &AlertButton)>, Option<usize>) {
    let cancel = actions.iter().position(|a| a.role == ButtonRole::Cancel);
    let rows = actions
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != cancel)
        .collect();
    (rows, cancel)
}

/// RN-macos's desktop action sheet, for macOS and Windows: a menu under the anchor (its leading edge), or at the
/// `pointer` when the anchor is empty, one row per `sheet_rows` row whose command is its action's index; the title
/// (or else the message) heads the menu on macOS (macos.rs), as RN-macos names its menu with it. Answers where it
/// opens, its rows and the cancel index (what a press outside the menu chooses).
#[cfg_attr(not(any(target_os = "macos", windows, test)), allow(dead_code))]
pub(crate) fn desktop_sheet(
    sheet: &ActionSheet,
    pointer: Point<Pixels>,
) -> (Point<Pixels>, Vec<Row>, Option<usize>) {
    let at = match sheet.anchor.size.width > px(0.) && sheet.anchor.size.height > px(0.) {
        true => sheet.anchor.bottom_left(),
        false => pointer,
    };
    let (rows, cancel) = sheet_rows(&sheet.actions);
    let rows = rows
        .into_iter()
        .map(|(index, action)| Row::Choice {
            title: action.label.clone(),
            enabled: true,
            checked: false,
            command: Some(index),
        })
        .collect();
    (at, rows, cancel)
}

#[cfg(test)]
mod tests {
    use parallax::gpui::{Bounds, point, size};

    use super::*;

    fn actions(roles: &[(&str, ButtonRole)]) -> Vec<AlertButton> {
        roles
            .iter()
            .map(|(label, role)| AlertButton {
                role: *role,
                ..AlertButton::new(*label)
            })
            .collect()
    }

    /// RN's rule, for every port (macOS, Windows, Android, iOS): rows keep their indices, the first cancel is out.
    #[test]
    fn sheet_rows_rows() {
        use ButtonRole::{Cancel, Default, Destructive};
        // (name, actions, the rows' indices, the cancel index)
        let rows = [
            (
                "cancel last",
                actions(&[
                    ("Save", Default),
                    ("Delete", Destructive),
                    ("Cancel", Cancel),
                ]),
                vec![0, 1],
                Some(2),
            ),
            (
                "cancel first: later rows keep their index",
                actions(&[("Cancel", Cancel), ("Save", Default), ("Copy", Default)]),
                vec![1, 2],
                Some(0),
            ),
            (
                "no cancel: rows only",
                actions(&[("A", Default), ("B", Default)]),
                vec![0, 1],
                None,
            ),
            (
                "a second cancel is a row",
                actions(&[("Cancel", Cancel), ("Never mind", Cancel)]),
                vec![1],
                Some(0),
            ),
        ];
        for (name, actions, want_rows, want_cancel) in rows {
            let (rows, cancel) = sheet_rows(&actions);
            let indices: Vec<usize> = rows.iter().map(|(index, _)| *index).collect();
            assert_eq!(indices, want_rows, "{name}");
            assert_eq!(cancel, want_cancel, "{name}");
        }
    }

    /// The desktop sheet opens under its anchor, or at the pointer when the anchor is empty (macOS and Windows).
    #[test]
    fn desktop_sheet_rows() {
        let pointer = point(px(40.), px(50.));
        let anchored = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(30.)));
        // (name, anchor, where it opens)
        let rows = [
            ("under the anchor", anchored, point(px(10.), px(50.))),
            ("an empty anchor: the pointer", Bounds::default(), pointer),
            (
                "a zero-height anchor: the pointer",
                Bounds::new(point(px(10.), px(20.)), size(px(100.), px(0.))),
                pointer,
            ),
        ];
        for (name, anchor, want) in rows {
            let sheet = ActionSheet::new(anchor)
                .action(AlertButton::new("Save"))
                .action(AlertButton::cancel("Cancel"));
            let (at, rows, cancel) = desktop_sheet(&sheet, pointer);
            assert_eq!(at, want, "{name}");
            assert_eq!(
                rows,
                vec![Row::Choice {
                    title: "Save".into(),
                    enabled: true,
                    checked: false,
                    command: Some(0),
                }],
                "{name}: rows"
            );
            assert_eq!(cancel, Some(1), "{name}: cancel");
        }
    }
}
