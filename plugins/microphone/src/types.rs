use std::path::PathBuf;
use std::time::Duration;

use crate::Error;

/// How the sound should come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecordingOptions {
    /// Samples a second, 8000 to 384000. `None`: the device's own. Any other rate than the device's is resampled.
    pub sample_rate: Option<u32>,
    /// 1 to 32. The device's channels are mixed down or spread to this many.
    pub channels: u16,
}

impl Default for RecordingOptions {
    /// The device's own rate, one channel.
    fn default() -> Self {
        Self {
            sample_rate: None,
            channels: 1,
        }
    }
}

impl RecordingOptions {
    /// Asks for this many samples a second.
    pub fn sample_rate(mut self, sample_rate: u32) -> Self {
        self.sample_rate = Some(sample_rate);
        self
    }

    /// Asks for this many channels.
    pub fn channels(mut self, channels: u16) -> Self {
        self.channels = channels;
        self
    }
}

/// A block of sound.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Samples<'a> {
    /// Interleaved, -1.0 to 1.0.
    pub samples: &'a [f32],
    /// Samples a second of each channel.
    pub sample_rate: u32,
    /// Channels interleaved in `samples`.
    pub channels: u16,
}

/// A finished recording: a WAV file's path on native targets, its bytes on the web.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RecordedSound {
    /// How long it plays.
    pub duration: Duration,
    /// The file, on native targets.
    pub path: Option<PathBuf>,
    /// The whole WAV file, on the web.
    pub bytes: Option<Vec<u8>>,
    /// What ended the sound before [`Recording::finish`](crate::Recording::finish), if anything did: unplugged, the disk
    /// full, 4 GB. The rest is what was kept until then.
    pub ended_early: Option<Error>,
}
