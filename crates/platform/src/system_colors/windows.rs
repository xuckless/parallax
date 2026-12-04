//! Windows' shell: `UISettings` colour types and element colours through react-native-windows' resolver
//! (`windows_names.rs`), the high contrast flag from `SystemParametersInfo(SPI_GETHIGHCONTRAST)` (RNW's
//! `IsInHighContrastWin32`), and `UISettings::ColorValuesChanged`, which WinRT raises on a background thread: the
//! handler only sends a signal, and the snapshot task reads on GPUI's foreground (RNW posts it to its UI dispatcher).

use futures::channel::mpsc::UnboundedSender;
use gpui::{App, Hsla, Window};
use windows::Foundation::TypedEventHandler;
use windows::UI::ViewManagement::{UIColorType, UIElementType, UISettings};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

use super::windows_names::{self, Ui};
use super::{Contrast, Scheme, Signal, roles};

#[derive(Debug, Clone, Copy)]
pub(super) struct State;

/// Nothing to keep: every read asks `UISettings`.
pub(super) const INITIAL: State = State;

pub(super) fn read(window: &Window, state: &State, name: &str) -> Option<Hsla> {
    let settings = UISettings::new().ok()?;
    let read = |ui: Ui| -> Option<u32> {
        let color = match ui {
            Ui::ColorType(n) => settings.GetColorValue(UIColorType(n)),
            Ui::ElementType(n) => settings.UIElementColor(UIElementType(n)),
        }
        .ok()?;
        Some(u32::from_be_bytes([color.A, color.R, color.G, color.B]))
    };
    let scheme = Scheme::of(window.appearance());
    windows_names::resolve(name, scheme, contrast(window, state), &read).map(roles::argb)
}

pub(super) fn contrast(_: &Window, _: &State) -> Contrast {
    let mut high_contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: SPI_GETHIGHCONTRAST writes one HIGHCONTRASTW, whose size cbSize states, into the pointer given.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            high_contrast.cbSize,
            Some((&raw mut high_contrast).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    match read.is_ok() && high_contrast.dwFlags.contains(HCF_HIGHCONTRASTON) {
        true => Contrast::More,
        false => Contrast::Standard,
    }
}

/// The `ColorValuesChanged` registration; dropping it removes the handler.
pub(super) struct Watch {
    registered: Option<(UISettings, i64)>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some((settings, token)) = self.registered.take() {
            let _ = settings.RemoveColorValuesChanged(token);
        }
    }
}

pub(super) fn watch(_: &Window, _: &App, send: UnboundedSender<Signal>) -> Watch {
    let register = || -> windows::core::Result<(UISettings, i64)> {
        let settings = UISettings::new()?;
        let token = settings.ColorValuesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.unbounded_send(Signal::Os(State));
            Ok(())
        }))?;
        Ok((settings, token))
    };
    let registered = register()
        .inspect_err(|error| log::warn!("parallax: cannot watch the system colours: {error}"))
        .ok();
    Watch { registered }
}
