//! The WAV file: 16 bit PCM behind a 44 byte header. Native targets write it from a thread of its own, fed by a lock free
//! ring; the web keeps it in memory.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::convert::{Format, Sink};
use crate::{Error, State};

/// The most sound a file holds: its sizes are 32 bit and count the header's last 36 bytes too.
const LIMIT: u32 = u32::MAX - 36;

fn header(format: Format, data: u32) -> [u8; 44] {
    let align = format.channels * 2;
    let mut header = [0; 44];
    let fields: [&[u8]; 13] = [
        b"RIFF",
        &(data + 36).to_le_bytes(),
        b"WAVE",
        b"fmt ",
        &16u32.to_le_bytes(),
        &1u16.to_le_bytes(), // PCM
        &format.channels.to_le_bytes(),
        &format.sample_rate.to_le_bytes(),
        &(format.sample_rate * u32::from(align)).to_le_bytes(),
        &align.to_le_bytes(),
        &16u16.to_le_bytes(),
        b"data",
        &data.to_le_bytes(),
    ];
    let mut at = 0;
    for field in fields {
        header[at..at + field.len()].copy_from_slice(field);
        at += field.len();
    }
    header
}

fn pcm(sample: f32) -> [u8; 2] {
    ((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes()
}

/// Counts a block for `duration` and `level`.
fn measure(state: &State, format: Format, block: &[f32]) {
    let peak = block.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    state
        .level
        .store(peak.min(1.0).to_bits(), Ordering::Relaxed);
    state.frames.fetch_add(
        (block.len() / usize::from(format.channels)) as u64,
        Ordering::Relaxed,
    );
}

#[cfg(not(target_family = "wasm"))]
pub(crate) use native::{Output, complete, writer};
#[cfg(target_family = "wasm")]
pub(crate) use web::{Output, complete, writer};

#[cfg(not(target_family = "wasm"))]
mod native {
    use std::fs::{self, File};
    use std::io::{self, Seek, SeekFrom, Write};
    use std::thread;
    use std::time::Duration;

    use futures_channel::oneshot;
    use ringbuf::HeapRb;
    use ringbuf::traits::{Consumer, Observer, Producer, Split};

    use super::*;

    /// Sound the ring holds while the disk is slow.
    const RING_SECONDS: usize = 4;

    /// Answers once the file is complete.
    pub(crate) type Output = oneshot::Receiver<()>;

    /// Creates the file and its writer; the sink only copies into the ring.
    pub(crate) fn writer(
        to: &Path,
        format: Format,
        state: Arc<State>,
    ) -> Result<(Sink, Output), Error> {
        let os = |error: io::Error| Error::Os(error.to_string());
        let mut file = File::create(to).map_err(os)?;
        file.write_all(&header(format, 0)).map_err(os)?;
        let (mut put, mut take) = HeapRb::<f32>::new(
            format.sample_rate as usize * usize::from(format.channels) * RING_SECONDS,
        )
        .split();
        let (done, output) = oneshot::channel();
        let (path, shared) = (to.to_owned(), state.clone());
        thread::Builder::new()
            .name("parallax-microphone-file".into())
            .spawn(move || {
                let second = format.sample_rate * u32::from(format.channels) * 2;
                // Whole frames only.
                let limit = LIMIT - LIMIT % (u32::from(format.channels) * 2);
                let (mut written, mut in_header) = (0u32, 0u32);
                let mut samples = [0.0f32; 4096];
                let mut bytes = [0u8; 8192];
                let put_header = |file: &mut File, data: u32| -> io::Result<()> {
                    file.seek(SeekFrom::Start(0))?;
                    file.write_all(&header(format, data))?;
                    file.seek(SeekFrom::End(0))?;
                    Ok(())
                };
                // The file takes no more: it is at its limit, or a write failed.
                let mut full = false;
                loop {
                    // Read before draining: whatever was put before the sink went is still taken.
                    let open = take.write_is_held();
                    loop {
                        let count = take.pop_slice(&mut samples);
                        if count == 0 {
                            break;
                        }
                        // Once full, the ring is still emptied.
                        if full {
                            continue;
                        }
                        for (out, sample) in bytes.chunks_exact_mut(2).zip(&samples[..count]) {
                            out.copy_from_slice(&pcm(*sample));
                        }
                        let room = (limit - written) as usize;
                        let length = (count * 2).min(room);
                        match file.write_all(&bytes[..length]) {
                            Ok(()) => written += length as u32,
                            Err(error) => {
                                shared.fail(Error::Os(error.to_string()));
                                full = true;
                            }
                        }
                        if length < count * 2 {
                            shared.fail(Error::TooLong);
                            full = true;
                        }
                    }
                    // The sink's news, told from here: making the words allocates.
                    if shared.lost.load(Ordering::Relaxed) {
                        shared.fail(Error::Os("the disk fell behind; sound was lost".into()));
                    }
                    if !open {
                        break;
                    }
                    // Now and then, so a crash loses little.
                    if written - in_header >= second {
                        match put_header(&mut file, written) {
                            Ok(()) => in_header = written,
                            Err(error) => shared.fail(Error::Os(error.to_string())),
                        }
                    }
                    thread::sleep(Duration::from_millis(20));
                }
                if let Err(error) = put_header(&mut file, written).and_then(|()| file.flush()) {
                    shared.fail(Error::Os(error.to_string()));
                }
                drop(file);
                // The microphone never started: an empty file would pass for a recording.
                if !shared.started.load(Ordering::Acquire)
                    && let Err(error) = fs::remove_file(&path)
                {
                    shared.fail(Error::Os(error.to_string()));
                }
                // Nobody waits after a plain drop.
                let _ = done.send(());
            })
            .map_err(os)?;
        let sink: Sink = Box::new(move |block: &[f32]| {
            // After a loss nothing more is taken: the file has no hole.
            if state.lost.load(Ordering::Relaxed) || put.vacant_len() < block.len() {
                state.lost.store(true, Ordering::Relaxed);
                return;
            }
            put.push_slice(block);
            measure(&state, format, block);
        });
        Ok((sink, output))
    }

    /// Waits for the file. `None`: it is at its path.
    pub(crate) async fn complete(output: Output, state: &State) -> Result<Option<Vec<u8>>, Error> {
        output
            .await
            .map_err(|_| Error::Os("the file's writer ended early".into()))?;
        state.check().map(|()| None)
    }
}

#[cfg(target_family = "wasm")]
mod web {
    use std::sync::{Mutex, PoisonError};

    use super::*;

    /// The file so far, and its shape.
    pub(crate) type Output = (Arc<Mutex<Vec<u8>>>, Format);

    pub(crate) fn writer(
        _to: &Path,
        format: Format,
        state: Arc<State>,
    ) -> Result<(Sink, Output), Error> {
        let file = Arc::new(Mutex::new(header(format, 0).to_vec()));
        let shared = file.clone();
        let sink: Sink = Box::new(move |block: &[f32]| {
            let mut file = shared.lock().unwrap_or_else(PoisonError::into_inner);
            if (file.len() - 44) as u64 + block.len() as u64 * 2 > u64::from(LIMIT) {
                state.fail(Error::TooLong);
                return;
            }
            file.extend(block.iter().flat_map(|s| pcm(*s)));
            measure(&state, format, block);
        });
        Ok((sink, (file, format)))
    }

    /// The bytes, with the header completed. An early end loses them only when there are none.
    pub(crate) async fn complete(
        (file, format): Output,
        state: &State,
    ) -> Result<Option<Vec<u8>>, Error> {
        let mut bytes = std::mem::take(&mut *file.lock().unwrap_or_else(PoisonError::into_inner));
        if bytes.len() <= 44 {
            state.check()?;
        }
        let data = bytes.len().saturating_sub(44) as u32;
        if let Some(start) = bytes.get_mut(..44) {
            start.copy_from_slice(&header(format, data));
        }
        Ok(Some(bytes))
    }
}
