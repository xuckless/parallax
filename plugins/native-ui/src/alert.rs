//! Alerts and action sheets: a title, a message and a choice of buttons.

use parallax::gpui::{App, Bounds, Pixels, PromptButton, PromptLevel, SharedString, Task, Window};

use crate::fallback::{self, Look};
#[cfg(any(windows, test))]
use crate::menu::{MenuItemId, NativeMenuItem};
use crate::pending::{self, Answer, Outcome};
use crate::route::{Drawn, require};
use crate::{Error, Item};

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
    let drawn = match require(Item::Alert, window) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::Alert,
        move |token, window, cx| match drawn {
            // The OS's alert through GPUI's own prompt (NSAlert, TaskDialog).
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
                    let outcome = match chosen.await {
                        Ok(index) => Outcome::Done(Answer::Index(index)),
                        Err(_) => Outcome::Cancelled,
                    };
                    pending::finish(token, outcome);
                })
                .detach();
                Ok(())
            }
            Drawn::Fallback => fallback::choice(
                window,
                cx,
                Look::Alert,
                Some(alert.title),
                alert.message,
                alert.buttons,
                move |choice, _, _| pending::finish(token, chosen(choice)),
            ),
        },
        index,
        None,
    )
}

/// Shows `sheet` from its anchor. Answers the chosen action's index; dismissing it (Escape, back, a press outside)
/// chooses the `Cancel` action, or answers `None` when there is none.
pub fn action_sheet(
    window: &mut Window,
    cx: &mut App,
    sheet: ActionSheet,
) -> Task<Result<Option<usize>, Error>> {
    // Native on iOS (UIAlertController's action sheet, React Native's RCTActionSheetManager), macOS (an NSMenu at
    // the anchor, RN-macos's rule), Windows (a popup menu at the anchor, the same rule) and Android (the list
    // dialog).
    let drawn = match require(Item::ActionSheet, window) {
        Ok(drawn) => drawn,
        Err(error) => return Task::ready(Err(error)),
    };
    pending::present(
        window,
        cx,
        Item::ActionSheet,
        move |token, window, cx| match drawn {
            #[cfg(target_os = "ios")]
            Drawn::Native => crate::ios::action_sheet(token, window, &sheet),
            #[cfg(target_os = "macos")]
            Drawn::Native => crate::macos::action_sheet(token, window, cx, sheet),
            #[cfg(windows)]
            Drawn::Native => {
                let (at, rows) = (sheet.anchor.bottom_left(), sheet_menu(&sheet));
                crate::win32::popup_menu(token, window, cx, at, rows, move |id| {
                    chosen(sheet_choice(&sheet, id))
                })
            }
            #[cfg(not(any(target_os = "ios", target_os = "macos", windows)))]
            Drawn::Native => crate::android::action_sheet(window, token, &sheet),
            Drawn::Fallback => sheet_fallback(token, window, cx, sheet),
        },
        index,
        None,
    )
}

fn sheet_fallback(
    token: pending::Token,
    window: &mut Window,
    cx: &mut App,
    sheet: ActionSheet,
) -> Result<(), Error> {
    fallback::choice(
        window,
        cx,
        Look::Sheet,
        sheet.title,
        sheet.message,
        sheet.actions,
        move |choice, _, _| pending::finish(token, chosen(choice)),
    )
}

/// React Native macOS's rule (`RCTActionSheetManager.mm`): on a desktop an action sheet is a popup menu under its
/// anchor, one row per action, the `Cancel` action left out (pressing outside the menu is the cancel); the title
/// and message are the menu's unshown title. A row's id is its action's index.
#[cfg(any(windows, test))]
fn sheet_menu(sheet: &ActionSheet) -> Vec<NativeMenuItem> {
    let rows = sheet.actions.iter().enumerate();
    rows.filter(|(_, action)| action.role != ButtonRole::Cancel)
        .map(|(index, action)| {
            let row = NativeMenuItem::new(index.to_string(), action.label.clone());
            match action.role {
                ButtonRole::Destructive => row.destructive(),
                ButtonRole::Default | ButtonRole::Cancel => row,
            }
        })
        .collect()
}

/// The chosen row's action index; a dismissed menu chooses the `Cancel` action, or nothing without one.
#[cfg(any(windows, test))]
fn sheet_choice(sheet: &ActionSheet, chosen: Option<MenuItemId>) -> Option<usize> {
    match chosen {
        Some(id) => id.as_str().parse().ok(),
        None => sheet
            .actions
            .iter()
            .position(|a| a.role == ButtonRole::Cancel),
    }
}

/// A fallback's choice as an outcome: an index, or dismissed with no cancel button.
fn chosen(choice: Option<usize>) -> Outcome {
    match choice {
        Some(index) => Outcome::Done(Answer::Index(index)),
        None => Outcome::Cancelled,
    }
}

#[cfg(test)]
mod tests {
    use parallax::gpui::Bounds;

    use super::*;

    fn photo() -> ActionSheet {
        ActionSheet::new(Bounds::default())
            .title("Photo")
            .action(AlertButton::new("Save"))
            .action(AlertButton::destructive("Delete"))
            .action(AlertButton::cancel("Cancel"))
    }

    #[test]
    fn sheet_menu_leaves_out_cancel() {
        let rows = sheet_menu(&photo());
        let want = vec![
            NativeMenuItem::new("0", "Save"),
            NativeMenuItem::new("1", "Delete").destructive(),
        ];
        assert_eq!(rows, want);
    }

    #[test]
    fn sheet_choice_rows() {
        let no_cancel = ActionSheet::new(Bounds::default()).action(AlertButton::new("Save"));
        // (name, sheet, chosen row, answer)
        let rows = [
            ("a row answers its action", photo(), Some("1"), Some(1)),
            ("dismissed chooses Cancel", photo(), None, Some(2)),
            ("dismissed without Cancel", no_cancel, None, None),
        ];
        for (name, sheet, row, want) in rows {
            assert_eq!(
                sheet_choice(&sheet, row.map(MenuItemId::from)),
                want,
                "{name}"
            );
        }
    }
}
