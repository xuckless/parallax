use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures_channel::mpsc::UnboundedSender;

use crate::Error;

/// Where a sound comes from.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum AudioSource {
    /// The bytes of a sound file, as `include_bytes!` gives them.
    Bytes(Arc<[u8]>),
    /// A file. The web has none ([`Error::NotAvailable`]): use `Bytes` or `Url`.
    File(PathBuf),
    /// An address: a file on a server, or a stream.
    Url(String),
}

/// How a player behaves beside the app's life and other apps' sound. The desktops always play in the background and
/// beside other sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PlayerOptions {
    /// Keeps playing when the app is not in front. iPhone and Android need the app's own settings too (README.md).
    /// Off, the sound pauses there as the app leaves the screen, and only the app starts it again.
    pub play_in_background: bool,
    /// Plays beside other apps' sound instead of stopping it.
    pub mix_with_others: bool,
}

impl PlayerOptions {
    /// Both off.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets [`play_in_background`](Self#structfield.play_in_background).
    pub fn play_in_background(mut self, yes: bool) -> Self {
        self.play_in_background = yes;
        self
    }

    /// Sets [`mix_with_others`](Self#structfield.mix_with_others).
    pub fn mix_with_others(mut self, yes: bool) -> Self {
        self.mix_with_others = yes;
        self
    }
}

/// Where a player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlayerState {
    /// The source is being opened.
    Loading,
    /// Loaded, and still or again at the start: not played yet, or stopped.
    Ready,
    /// Sound is coming out.
    Playing,
    /// Paused anywhere but at the start.
    Paused,
    /// Meant to play, waiting for the network.
    Buffering,
    /// At the end.
    Ended,
    /// The source did not play. The player does nothing more: drop it.
    Failed,
}

/// What a player tells the app.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum PlayerEvent {
    /// The state is another. Each change comes once, in order.
    StateChanged(PlayerState),
    /// How long the sound is. A live stream never says.
    DurationKnown(Duration),
    /// What took the sound away (a call, another app) is over. [`PlayerState::Paused`] came when it began. iPhone and
    /// Android.
    InterruptionEnded {
        /// The app may play again by itself. Android then does so without being told.
        may_resume: bool,
    },
    /// The output went: headphones came out. Pause if the sound was private.
    OutputLost,
    /// The browser plays nothing before the person has pressed something: call [`play`](crate::AudioPlayer::play) again
    /// from a click. The player is as it was. The web only.
    NeedsPress,
    /// The source did not play, and why. [`PlayerState::Failed`] follows.
    Failed(Error),
}

/// Where a backend sends a player's events; lib.rs hands them to the app on the main thread.
pub(crate) type Events = UnboundedSender<PlayerEvent>;
