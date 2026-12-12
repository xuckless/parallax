//! Windows' media overlay and media keys: what plays, and the person's play and pause.
//!
//! Ported from Sinono3/souvlaki src/platform/windows/mod.rs @ ba2b21e3188d6471cf6d70a37e5316d660c3e382. Copyright (c)
//! 2021 Aldo Acevedo. MIT, see third_party/souvlaki/LICENSE.

use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsDisplayUpdater,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, Ref, Result};

use super::engine::{Change, Engine};

/// The window's one set of controls, which the last player to name itself has.
pub struct Controls {
    controls: SystemMediaTransportControls,
    display_updater: SystemMediaTransportControlsDisplayUpdater,
    button_handler_token: i64,
}

impl Controls {
    pub fn new(hwnd: HWND, engine: &Engine) -> Result<Self> {
        let interop: ISystemMediaTransportControlsInterop = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >()?;
        // SAFETY: plain call with the app's own live window.
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd) }?;
        let display_updater = controls.DisplayUpdater()?;
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        display_updater.SetType(MediaPlaybackType::Video)?;
        let engine = engine.sender();
        let button_handler = TypedEventHandler::new(
            move |_, args: Ref<'_, SystemMediaTransportControlsButtonPressedEventArgs>| {
                let button = args.ok()?.Button()?;
                let playing = match button {
                    SystemMediaTransportControlsButton::Play => true,
                    SystemMediaTransportControlsButton::Pause => false,
                    // Not enabled, so never pressed.
                    _ => return Ok(()),
                };
                engine.send(Change::Person(playing)).ok();
                Ok(())
            },
        );
        let button_handler_token = controls.ButtonPressed(&button_handler)?;
        Ok(Self {
            controls,
            display_updater,
            button_handler_token,
        })
    }

    pub fn set(&self, title: &str, artist: &str, playing: bool) -> Result<()> {
        let properties = self.display_updater.VideoProperties()?;
        properties.SetTitle(&HSTRING::from(title))?;
        properties.SetSubtitle(&HSTRING::from(artist))?;
        self.display_updater.Update()?;
        self.controls.SetPlaybackStatus(match playing {
            true => MediaPlaybackStatus::Playing,
            false => MediaPlaybackStatus::Paused,
        })
    }
}

/// The overlay goes with the player.
impl Drop for Controls {
    fn drop(&mut self) {
        // The window may be gone already, and the controls with it.
        self.controls
            .RemoveButtonPressed(self.button_handler_token)
            .and_then(|()| self.controls.SetIsEnabled(false))
            .ok();
    }
}
