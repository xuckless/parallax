//! Linux's shell: the desktop portal's `org.freedesktop.appearance` `accent-color` and `contrast` (through ashpd,
//! at gpui_linux's version), read once and then on each `SettingChanged`. The portal answers asynchronously, so its
//! values live in [`State`], which the snapshot task keeps; `system_color` has no portal answer to read.

use futures::channel::mpsc::UnboundedSender;
use futures::{StreamExt as _, stream};
use gpui::{App, Hsla, Task, Window};

use super::{Contrast, Signal, convert};

const NAMESPACE: &str = "org.freedesktop.appearance";

/// The portal's last answer.
#[derive(Debug, Clone, Copy)]
pub(super) struct State {
    accent: Option<Hsla>,
    contrast: Contrast,
}

/// Before the portal answers: no accent, standard contrast.
pub(super) const INITIAL: State = State {
    accent: None,
    contrast: Contrast::Standard,
};

/// The portal's one colour name.
pub(super) fn read(_: &Window, state: &State, name: &str) -> Option<Hsla> {
    match name {
        "accent-color" => state.accent,
        _ => None,
    }
}

pub(super) fn contrast(_: &Window, state: &State) -> Contrast {
    state.contrast
}

/// The portal listener; dropping it cancels the task and its D-Bus match rules.
pub(super) struct Watch {
    _listener: Task<()>,
}

pub(super) fn watch(_: &Window, cx: &App, send: UnboundedSender<Signal>) -> Watch {
    Watch {
        _listener: cx.background_executor().spawn(async move {
            if let Err(error) = listen(send).await {
                log::debug!("parallax: no desktop portal accent or contrast: {error}");
            }
        }),
    }
}

/// One portal change.
enum Change {
    Accent((f64, f64, f64)),
    Contrast(u32),
}

async fn listen(send: UnboundedSender<Signal>) -> Result<(), ashpd::Error> {
    let settings = ashpd::desktop::settings::Settings::new().await?;
    let mut state = INITIAL;
    if let Ok(accent) = settings
        .read::<(f64, f64, f64)>(NAMESPACE, "accent-color")
        .await
    {
        state.accent = convert::portal_accent(accent);
    }
    if let Ok(contrast) = settings.read::<u32>(NAMESPACE, "contrast").await {
        state.contrast = convert::portal_contrast(contrast);
    }
    if send.unbounded_send(Signal::Os(state)).is_err() {
        return Ok(());
    }
    let accents = settings
        .receive_setting_changed_with_args::<(f64, f64, f64)>(NAMESPACE, "accent-color")
        .await?
        .filter_map(|accent| async move { accent.ok().map(Change::Accent) });
    let contrasts = settings
        .receive_setting_changed_with_args::<u32>(NAMESPACE, "contrast")
        .await?
        .filter_map(|contrast| async move { contrast.ok().map(Change::Contrast) });
    let mut changes = stream::select(Box::pin(accents), Box::pin(contrasts));
    while let Some(change) = changes.next().await {
        match change {
            Change::Accent(accent) => state.accent = convert::portal_accent(accent),
            Change::Contrast(contrast) => state.contrast = convert::portal_contrast(contrast),
        }
        if send.unbounded_send(Signal::Os(state)).is_err() {
            break; // The observer was dropped.
        }
    }
    Ok(())
}
