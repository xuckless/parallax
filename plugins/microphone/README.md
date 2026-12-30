# parallax-microphone

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

The microphone: sound as it comes, or a recording into a WAV file (16 bit).

A recording with a level meter:

```rust
use parallax_microphone::{Recording, RecordingOptions, request_microphone_permission};

let asked = request_microphone_permission(cx);
cx.spawn(async move |cx| {
    if !asked.await?.may_use() {
        return Ok(());
    }
    let recording = cx.update(|cx| Recording::start(to, RecordingOptions::default(), cx)).await?;
    for _ in 0..100 {
        cx.background_executor().timer(Duration::from_millis(50)).await;
        println!("{:?} {}", recording.duration(), "#".repeat((recording.level() * 40.0) as usize));
    }
    let sound = cx.update(|cx| recording.finish(cx)).await?;
    anyhow::Ok(())
})
.detach();
```

`SampleStream::start` gives the samples themselves (`f32`, interleaved) on the sound thread.

## Per target

| Target | Sound | Permission | Notes |
|---|---|---|---|
| iPhone | cpal (CoreAudio) | `AVAudioApplication`, before iOS 17 `AVAudioSession` | the audio session is `playAndRecord`, mixing with others, while recording |
| Mac | cpal (CoreAudio) | `AVCaptureDevice` | |
| Android | cpal (AAudio) | `RECORD_AUDIO`, asked at run time | the default microphone |
| Windows | cpal (WASAPI) | none to ask; the privacy setting answers `Blocked` | |
| Linux | the system's GStreamer, opened at run time | none: `Allowed` | GStreamer 1.24 or later with its `base` and `good` plugins, else `NotAvailable`; nothing is needed to build |
| Web | getUserMedia, AudioWorklet (else ScriptProcessorNode) | `navigator.permissions`, getUserMedia | HTTPS or localhost; ask from a click |

## What the app sets

| Target | |
|---|---|
| iPhone, Mac | `NSMicrophoneUsageDescription` in your `info_plist`: the text the person reads. The build fails without it. |
| Mac, sandboxed or hardened | the entitlement `com.apple.security.device.audio-input` |
| Android | nothing: the crate declares `RECORD_AUDIO` |

## Limits

- The default microphone only; there is no list of devices.
- Another sample rate than the device's is resampled (windowed sinc, `src/convert.rs`).
- Pause drops the sound but keeps the microphone open, so the OS's recording mark stays.
- A microphone that goes away ends the sound: `pause` and `resume` say so, and `finish` answers with what was recorded
  until then and the reason in `RecordedSound::ended_early`. An iPhone moves to another microphone instead.
- A full disk and 4 GB (`TooLong`), a WAV file's end, are reasons too. The file's header is
  refreshed about once a second, so a crash loses little.
- On the web the recording is in memory, and the path given is ignored.
- Recording in the background is not covered: an iPhone needs the `audio` background mode, and Android gives a
  background app silence unless it runs a microphone foreground service.

## Compatibility

| parallax-microphone | parallax | Rust |
|---|---|---|
| 0.12.x | 0.12.x | 1.100.0 |
