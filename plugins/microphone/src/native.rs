//! A microphone on a thread of its own: cpal's stream is not `Send` on every target, and GStreamer's is read by polling.
//! The device's own rate, channels and sample format; `convert` does the rest, so no device setting changes under other
//! apps.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::thread;

use futures_channel::oneshot;
use parallax::gpui::{App, Task};

use crate::convert::{Format, Sink};
use crate::{Error, RecordingOptions, State, backend, device};

/// The running microphone: its thread stops it when this goes.
pub(crate) struct Stream {
    _stop: mpsc::Sender<()>,
}

/// Waits for `gate`, then starts the microphone; `make` gives the sink for the sound's shape, and what the caller keeps.
pub(crate) fn open<T: Send + 'static>(
    options: RecordingOptions,
    state: Arc<State>,
    gate: Task<Result<(), Error>>,
    make: impl FnOnce(Format) -> Result<(Sink, T), Error> + Send + 'static,
    cx: &mut App,
) -> Task<Result<(Stream, T), Error>> {
    cx.spawn(async move |_| {
        gate.await?;
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, answer) = oneshot::channel();
        thread::Builder::new()
            .name("parallax-microphone".into())
            .spawn(move || {
                // Before the stream, so it ends after it.
                let _session = match backend::session() {
                    Ok(session) => session,
                    Err(error) => {
                        // Nobody waits for a start that was given up.
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                match device::Device::start(options, &state, make) {
                    Ok((device, kept)) => {
                        state.started.store(true, Ordering::Release);
                        if ready.send(Ok(kept)).is_ok() {
                            device.run(&stopped);
                        }
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
            })
            .map_err(|error| Error::Os(error.to_string()))?;
        let kept = answer
            .await
            .unwrap_or(Err(Error::Os("the sound thread ended".into())))?;
        Ok((Stream { _stop: stop }, kept))
    })
}
