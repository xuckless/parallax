//! The web: getUserMedia into an AudioWorklet whose module is a Blob URL, or a ScriptProcessorNode where worklets are
//! missing or the page's policy refuses the module. The sound arrives on the main thread.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use js_sys::{Array, Float32Array, Object, Reflect};
use parallax::gpui::{App, Task};
use parallax_permissions::PermissionAnswer;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AudioContext, AudioProcessingEvent, AudioWorkletNode, AudioWorkletNodeOptions, Blob,
    BlobPropertyBag, ChannelCountMode, MediaDevices, MediaStream, MediaStreamConstraints,
    MediaStreamTrack, MessageEvent, Url,
};

use crate::convert::{Feed, Format, Sink};
use crate::{Error, RecordingOptions, State};

/// Posts blocks of 2048 interleaved frames.
const WORKLET: &str = r#"
registerProcessor('parallax-microphone', class extends AudioWorkletProcessor {
  process(inputs) {
    const input = inputs[0];
    if (!input.length) return true;
    const channels = input.length, frames = input[0].length;
    this.block ??= new Float32Array(2048 * channels);
    this.filled ??= 0;
    for (let i = 0; i < frames; i++)
      for (let c = 0; c < channels; c++) this.block[this.filled++] = input[c][i];
    if (this.filled >= this.block.length) {
      this.port.postMessage(this.block, [this.block.buffer]);
      this.block = null;
      this.filled = 0;
    }
    return true;
  }
});
"#;

/// Frames a `ScriptProcessorNode` hands over at a time.
const SCRIPT_FRAMES: u32 = 4096;

thread_local! {
    /// The person said yes to this page. Some browsers cannot be asked what they remember.
    static GRANTED: Cell<bool> = const { Cell::new(false) };
}

fn devices() -> Result<MediaDevices, Error> {
    let navigator = web_sys::window().ok_or(Error::NotAvailable)?.navigator();
    // Missing outside a secure context.
    match Reflect::get(&navigator, &"mediaDevices".into()) {
        Ok(found) if !found.is_undefined() => Ok(found.unchecked_into()),
        _ => Err(Error::NotAvailable),
    }
}

fn text(value: &JsValue, key: &str) -> String {
    Reflect::get(value, &key.into())
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_default()
}

/// The browser's word on the microphone: `granted`, `denied`, `prompt`, or nothing where it cannot say.
async fn query() -> String {
    let Some(window) = web_sys::window() else {
        return String::new();
    };
    let Ok(permissions) = window.navigator().permissions() else {
        return String::new();
    };
    let name = Object::new();
    if Reflect::set(&name, &"name".into(), &"microphone".into()).is_err() {
        return String::new();
    }
    match permissions.query(&name) {
        Ok(promise) => JsFuture::from(promise)
            .await
            .map_or_else(|_| String::new(), |status| text(&status, "state")),
        Err(_) => String::new(),
    }
}

/// Stops the tracks, so the browser's recording mark goes away.
struct Tracks(MediaStream);

impl Drop for Tracks {
    fn drop(&mut self) {
        for track in self.0.get_tracks().iter() {
            track.unchecked_into::<MediaStreamTrack>().stop();
        }
    }
}

async fn user_media() -> Result<Tracks, Error> {
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&JsValue::TRUE);
    let promise = devices()?
        .get_user_media_with_constraints(&constraints)
        .map_err(refusal)?;
    match JsFuture::from(promise).await {
        Ok(stream) => {
            GRANTED.set(true);
            Ok(Tracks(stream.unchecked_into()))
        }
        Err(error) => Err(match text(&error, "name").as_str() {
            "NotAllowedError" | "SecurityError" => {
                Error::NotAllowed(match query().await.as_str() {
                    "denied" => PermissionAnswer::Blocked,
                    _ => PermissionAnswer::Refused,
                })
            }
            _ => refusal(error),
        }),
    }
}

/// The browser's error.
fn refusal(error: JsValue) -> Error {
    match text(&error, "name").as_str() {
        "NotFoundError" | "OverconstrainedError" => Error::NoMicrophone,
        "NotReadableError" => Error::Busy,
        "NotSupportedError" => Error::NotAvailable,
        _ => Error::Os(text(&error, "message")),
    }
}

pub(crate) fn permission(ask: bool, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    cx.spawn(async move |_| {
        devices()?;
        let now = match query().await.as_str() {
            "granted" => PermissionAnswer::Allowed,
            "denied" => PermissionAnswer::Blocked,
            _ if GRANTED.get() => PermissionAnswer::Allowed,
            _ => PermissionAnswer::NotAsked,
        };
        if !ask || now != PermissionAnswer::NotAsked {
            return Ok(now);
        }
        match user_media().await {
            Ok(_tracks) => Ok(PermissionAnswer::Allowed),
            Err(Error::NotAllowed(answer)) => Ok(answer),
            Err(error) => Err(error),
        }
    })
}

/// The audio context, closed when this goes.
struct Context(AudioContext);

impl Drop for Context {
    fn drop(&mut self) {
        // Nothing to do about a context that will not close.
        let _ = self.0.close();
    }
}

/// What feeds the sound to Rust, kept while the graph runs.
enum Node {
    Worklet {
        node: AudioWorkletNode,
        _message: Closure<dyn FnMut(MessageEvent)>,
    },
    Script {
        node: web_sys::ScriptProcessorNode,
        _process: Closure<dyn FnMut(AudioProcessingEvent)>,
    },
}

/// The running microphone.
pub(crate) struct Stream {
    tracks: Tracks,
    node: Node,
    _context: Context,
    _ended: Closure<dyn FnMut()>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        // The closures go with this: nothing may call them after.
        match &self.node {
            Node::Worklet { node, .. } => {
                if let Ok(port) = node.port() {
                    port.set_onmessage(None);
                }
                let _ = node.disconnect();
            }
            Node::Script { node, .. } => {
                node.set_onaudioprocess(None);
                let _ = node.disconnect();
            }
        }
        for track in self.tracks.0.get_tracks().iter() {
            track.unchecked_into::<MediaStreamTrack>().set_onended(None);
        }
    }
}

/// Loads the worklet; any error sends the caller to the older node.
async fn worklet(context: &AudioContext, channels: u32) -> Result<AudioWorkletNode, JsValue> {
    if !Reflect::has(context, &"audioWorklet".into())? {
        return Err(JsValue::UNDEFINED);
    }
    let parts = Array::of1(&WORKLET.into());
    let kind = BlobPropertyBag::new();
    kind.set_type("text/javascript");
    let blob = Blob::new_with_str_sequence_and_options(&parts, &kind)?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let loaded = match context.audio_worklet()?.add_module(&url) {
        Ok(promise) => JsFuture::from(promise).await,
        Err(error) => Err(error),
    };
    Url::revoke_object_url(&url)?;
    loaded?;
    let options = AudioWorkletNodeOptions::new();
    options.set_channel_count(channels);
    options.set_channel_count_mode(ChannelCountMode::Explicit);
    AudioWorkletNode::new_with_options(context, "parallax-microphone", &options)
}

pub(crate) fn open<T: 'static>(
    options: RecordingOptions,
    state: Arc<State>,
    gate: Task<Result<(), Error>>,
    make: impl FnOnce(Format) -> Result<(Sink, T), Error> + 'static,
    cx: &mut App,
) -> Task<Result<(Stream, T), Error>> {
    // Made now, while the caller's click still counts for the autoplay rule.
    let context = AudioContext::new().map(Context).map_err(refusal);
    cx.spawn(async move |_| {
        gate.await?;
        let context = context?;
        let tracks = user_media().await?;
        let audio = &context.0;
        // The context's own rate: a source at another is refused by some browsers.
        let rate = audio.sample_rate() as u32;
        let format = Format::new(options, rate)?;
        // The browser mixes to one or two; `Feed` spreads further.
        let channels = u32::from(format.channels.min(2));
        let (sink, kept) = make(format)?;
        let feed = Rc::new(RefCell::new(Feed::new(
            state.clone(),
            sink,
            channels as u16,
            rate,
            format,
        )));
        let source = audio
            .create_media_stream_source(&tracks.0)
            .map_err(refusal)?;
        let node = match worklet(audio, channels).await {
            Ok(node) => {
                let message = Closure::new(move |event: MessageEvent| {
                    let block: Float32Array = event.data().unchecked_into();
                    feed.borrow_mut().push(block.to_vec().into_iter());
                });
                node.port()
                    .map_err(refusal)?
                    .set_onmessage(Some(message.as_ref().unchecked_ref()));
                source.connect_with_audio_node(&node).map_err(refusal)?;
                // Silent; some browsers run only nodes that reach the output.
                node.connect_with_audio_node(&audio.destination())
                    .map_err(refusal)?;
                Node::Worklet {
                    node,
                    _message: message,
                }
            }
            Err(_) => {
                let node = audio
                    .create_script_processor_with_buffer_size_and_number_of_input_channels_and_number_of_output_channels(
                        SCRIPT_FRAMES,
                        channels,
                        1,
                    )
                    .map_err(refusal)?;
                let process = Closure::new(move |event: AudioProcessingEvent| {
                    let Ok(buffer) = event.input_buffer() else {
                        return;
                    };
                    let Ok(planes) = (0..channels)
                        .map(|channel| buffer.get_channel_data(channel))
                        .collect::<Result<Vec<_>, _>>()
                    else {
                        return;
                    };
                    let frames = planes.first().map_or(0, Vec::len);
                    feed.borrow_mut().push(
                        (0..frames).flat_map(|frame| planes.iter().map(move |plane| plane[frame])),
                    );
                });
                node.set_onaudioprocess(Some(process.as_ref().unchecked_ref()));
                source.connect_with_audio_node(&node).map_err(refusal)?;
                node.connect_with_audio_node(&audio.destination())
                    .map_err(refusal)?;
                Node::Script {
                    node,
                    _process: process,
                }
            }
        };
        // Unplugged, or taken back by the person. Our own `stop` does not fire it.
        let shared = state.clone();
        let ended: Closure<dyn FnMut()> = Closure::new(move || shared.fail(Error::NoMicrophone));
        for track in tracks.0.get_tracks().iter() {
            track
                .unchecked_into::<MediaStreamTrack>()
                .set_onended(Some(ended.as_ref().unchecked_ref()));
        }
        // A refusal shows as silence, and the capture itself lifts the autoplay rule.
        let _ = audio.resume().map_err(refusal)?;
        state.started.store(true, Ordering::Release);
        Ok((
            Stream {
                tracks,
                node,
                _context: context,
                _ended: ended,
            },
            kept,
        ))
    })
}
