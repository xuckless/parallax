//! The device's sound into the asked channels and rate. Everything is allocated before the sound thread starts.
//!
//! Channels: with no more channels out than in, out `i` is the mean of every in channel `j` with `j % out == i` (one out:
//! the mean of all); with more, out `i` is in `i % in`. Rate: windowed sinc (a Hann window over 16 zero crossings a
//! side), its cutoff at the lower of the two Nyquist frequencies, read from a table with linear interpolation. The last
//! millisecond or two stays in the filter when the sound stops.

use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::{Error, RecordingOptions, State};

/// Frames converted at a time.
const BLOCK: usize = 1024;
/// The sinc's zero crossings a side.
const ZEROS: usize = 16;
/// Table entries between two crossings.
const STEPS: usize = 512;

/// Where converted blocks go.
pub(crate) type Sink = Box<dyn FnMut(&[f32]) + Send>;

/// The shape of the sound the app gets.
#[derive(Clone, Copy)]
pub(crate) struct Format {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
}

impl Format {
    /// What `options` ask of a device running at `device_rate`.
    pub(crate) fn new(options: RecordingOptions, device_rate: u32) -> Result<Self, Error> {
        if !(1..=32).contains(&options.channels) {
            return Err(Error::Os("channels must be 1 to 32".into()));
        }
        if options
            .sample_rate
            .is_some_and(|rate| !(8_000..=384_000).contains(&rate))
        {
            return Err(Error::Os("the sample rate must be 8000 to 384000".into()));
        }
        Ok(Self {
            sample_rate: options.sample_rate.unwrap_or(device_rate),
            channels: options.channels,
        })
    }
}

/// The sound thread's end: takes the device's samples, gives the sink blocks in the app's shape.
pub(crate) struct Feed {
    state: Arc<State>,
    sink: Sink,
    from_channels: usize,
    to_channels: usize,
    from_rate: u64,
    to_rate: u64,
    /// The device's samples not yet converted.
    input: Vec<f32>,
    /// Mixed frames the filter still reads.
    history: Vec<f32>,
    /// A resampled block.
    output: Vec<f32>,
    /// Half a sinc; empty when the rates match.
    kernel: Vec<f32>,
    /// The filter's reach a side, in frames of `history`.
    reach: usize,
    /// The next output frame's place in `history`, in `1 / to_rate` frames.
    at: u64,
}

impl Feed {
    pub(crate) fn new(
        state: Arc<State>,
        sink: Sink,
        from_channels: u16,
        from_rate: u32,
        to: Format,
    ) -> Self {
        let (from_channels, to_channels) =
            (usize::from(from_channels.max(1)), usize::from(to.channels));
        let (from_rate, to_rate) = (u64::from(from_rate.max(1)), u64::from(to.sample_rate));
        let resampled = from_rate != to_rate;
        let reach = match resampled {
            true => (ZEROS as u64 * from_rate.max(to_rate)).div_ceil(to_rate) as usize,
            false => 0,
        };
        let kernel = match resampled {
            true => (0..=ZEROS * STEPS)
                .map(|i| {
                    let x = i as f64 / STEPS as f64;
                    let sinc = match i {
                        0 => 1.0,
                        _ => (PI * x).sin() / (PI * x),
                    };
                    (sinc * (0.5 + 0.5 * (PI * x / ZEROS as f64).cos())) as f32
                })
                .collect(),
            false => Vec::new(),
        };
        let mut history = Vec::with_capacity((2 * reach + 1 + BLOCK) * to_channels);
        // Silence before the first sample, for the filter's left side.
        history.resize(reach * to_channels, 0.0);
        let frames_out = match resampled {
            true => ((BLOCK + reach) as u64 * to_rate / from_rate) as usize + 2,
            false => 0,
        };
        Self {
            state,
            sink,
            from_channels,
            to_channels,
            from_rate,
            to_rate,
            input: Vec::with_capacity(BLOCK * from_channels),
            history,
            output: Vec::with_capacity(frames_out * to_channels),
            kernel,
            reach,
            at: reach as u64 * to_rate,
        }
    }

    /// Whole frames of the device's samples.
    pub(crate) fn push(&mut self, samples: impl Iterator<Item = f32>) {
        if self.state.paused.load(Ordering::Relaxed) || self.state.failed.get().is_some() {
            return;
        }
        for sample in samples {
            self.input.push(sample);
            if self.input.len() == BLOCK * self.from_channels {
                self.flush();
            }
        }
        self.flush();
    }

    fn flush(&mut self) {
        let (from, to) = (self.from_channels, self.to_channels);
        for frame in self.input.chunks_exact(from) {
            for out in 0..to {
                self.history.push(match to <= from {
                    true => {
                        let picked = frame.iter().skip(out).step_by(to);
                        let count = picked.len();
                        picked.sum::<f32>() / count as f32
                    }
                    false => frame[out % from],
                });
            }
        }
        self.input.clear();
        if self.kernel.is_empty() {
            if !self.history.is_empty() {
                (self.sink)(&self.history);
                self.history.clear();
            }
            return;
        }
        let frames = self.history.len() / to;
        let cutoff = (self.to_rate as f64 / self.from_rate as f64).min(1.0);
        self.output.clear();
        while (self.at / self.to_rate) as usize + self.reach < frames {
            let place = self.at as f64 / self.to_rate as f64;
            let middle = (self.at / self.to_rate) as usize;
            let start = self.output.len();
            self.output.resize(start + to, 0.0);
            for n in (middle + 1).saturating_sub(self.reach)..=middle + self.reach {
                let x = (n as f64 - place).abs() * cutoff * STEPS as f64;
                let i = x as usize;
                if i >= ZEROS * STEPS {
                    continue;
                }
                let part = (x - i as f64) as f32;
                let weight =
                    (self.kernel[i] + (self.kernel[i + 1] - self.kernel[i]) * part) * cutoff as f32;
                for channel in 0..to {
                    self.output[start + channel] += self.history[n * to + channel] * weight;
                }
            }
            for sample in &mut self.output[start..] {
                *sample = sample.clamp(-1.0, 1.0);
            }
            self.at += self.from_rate;
        }
        let read = ((self.at / self.to_rate) as usize)
            .saturating_sub(self.reach)
            .min(frames);
        self.history.drain(..read * to);
        self.at -= read as u64 * self.to_rate;
        if !self.output.is_empty() {
            (self.sink)(&self.output);
        }
    }
}
