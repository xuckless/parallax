//! Targets with no media controls here.

use crate::{Error, MediaControlsConfig, MediaKey, NowPlaying, Playback};

pub(crate) struct Backend;

impl Backend {
    pub(crate) fn new(
        _config: &MediaControlsConfig,
        _hwnd: Option<isize>,
        _on_key: impl Fn(MediaKey) + Send + 'static,
    ) -> Result<Self, Error> {
        Err(Error::NotAvailable)
    }

    pub(crate) fn set_now_playing(&self, _now: &NowPlaying) -> Result<(), Error> {
        Err(Error::NotAvailable)
    }

    pub(crate) fn set_playback(&self, _playback: Playback) -> Result<(), Error> {
        Err(Error::NotAvailable)
    }
}
