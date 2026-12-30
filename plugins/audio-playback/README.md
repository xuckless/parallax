# parallax-audio-playback

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

Sound in a Parallax app. `ShortSound` is a click or an alert: kept in memory, played with little delay, over itself and
over other sound. `AudioPlayer` is one long sound, a file or a stream; dropping it stops it. Use both on the main thread.

| Target | Long sounds | Short sounds |
|---|---|---|
| Windows | Media Foundation's Media Engine | Media Foundation (lewton for OGG) and XAudio2 |
| Linux | the system's GStreamer (`playbin3`), opened at run time | GStreamer, mixed into one stream |
| macOS, iOS | AVPlayer | AVAudioPlayer |
| Android | media3 ExoPlayer | SoundPool |
| Web | `<audio>` | Web Audio |

`ShortSound` reads WAV, OGG Vorbis and MP3. `AudioPlayer` plays what the OS reads: on Linux what the installed
GStreamer plugins decode, and Windows without Microsoft's Web Media Extensions may not read OGG. From bytes, Apple reads
WAV, AIFF, CAF, FLAC, M4A, AMR, AAC and MP3.

## A click

```rust
use std::sync::Arc;

use parallax_audio_playback::ShortSound;

let loading = ShortSound::load(Arc::from(&include_bytes!("click.wav")[..]), cx);
// Keep the ShortSound it answers with, then, on each press:
click.play()?;
```

## A podcast that plays on, with media keys

`parallax-media-keys` is the lock screen and the keyboard's keys, and on Android the service that keeps the sound alive.
This crate does not depend on it.

```rust
use parallax_audio_playback::{AudioPlayer, AudioSource, PlayerEvent, PlayerOptions, PlayerState};
use parallax_media_keys::{MediaControlsConfig, MediaKey, NowPlaying, Playback, start_media_controls};

let opening = AudioPlayer::open(
    AudioSource::Url("https://example.com/episode.mp3".into()),
    PlayerOptions::new().play_in_background(true),
    |event, cx| match event {
        PlayerEvent::StateChanged(PlayerState::Playing) => {} // controls.set_playback(..)
        PlayerEvent::Failed(error) => {}                      // show it
        _ => {}
    },
    cx,
);
let config = MediaControlsConfig::new("com.example.podcasts", "Podcasts");
let starting = start_media_controls(config, window, |key, cx| {
    // MediaKey::Play => player.play(), MediaKey::Pause => player.pause(), MediaKey::SeekTo(to) => player.seek(to)
}, cx);
// Keep both. Once they answer:
controls.set_now_playing(&NowPlaying::new("Episode 12", "Example Show"))?;
player.play()?;
controls.set_playback(Playback::Playing { position: Some(player.position()) })?;
```

`open` answers as soon as the player exists, in `Loading`; a source that does not play is `PlayerEvent::Failed`.

## Interruptions

A call or another app's sound pauses the player: `StateChanged(Paused)`. When it is over, `InterruptionEnded { may_resume }`
says whether playing on is welcome; call `play` then. After a short one (a navigation prompt) Android goes on by itself.
`OutputLost`: the headphones went, and the player paused. Desktops and browsers send neither.

Without `play_in_background` a phone pauses the player when the app goes to the background, and the app starts it again.

## What the app must set

| Target | |
|---|---|
| iOS | To play on in the background: `UIBackgroundModes` with `audio` in the app's Info.plist. The crate never declares it. An `http:` address needs an App Transport Security exception |
| Android | Internet permissions come with the crate. To play on in the background: `PlayerOptions::play_in_background` and the playback service of `parallax-media-keys` |
| Linux | GStreamer 1.24 or later with its `base` and `good` plugins (MP3, WAV, OGG Vorbis, the output); other formats need their own plugins. Without GStreamer every call that opens a sound answers `Error::NotAvailable` and the log says why; without a sound server or device, `Error::NoOutput` |
| Windows | Nothing. Windows N needs its media feature pack |
| Web | Sound starts from a click: otherwise the player sends `PlayerEvent::NeedsPress` and `ShortSound::play` answers `Error::NeedsPress`. `AudioSource::File` is `NotAvailable`: use `Bytes` or `Url` |

## Limits

- Desktops and browsers ignore `PlayerOptions`: they play in the background and beside other sound.
- At most 32 short sounds at once on Windows and Linux; the oldest stops. Their output closes after 5 seconds of silence.
- Short sounds follow a phone's silent mode. Android cuts one at about 1 MB decoded (some 5 seconds of stereo).
- Speed is kept between 0.25 and 4.0. Apple may ignore more than 2 for some sources. On Linux the pitch holds only with
  GStreamer's `scaletempo` plugin.
- Safari on an iPhone ignores the volume.
- The iPhone's audio session is this crate's own: an app that also plays `parallax-inlay-video` may see one end the other's.

## Compatibility

| parallax-audio-playback | parallax | Rust |
|---|---|---|
| 0.11.x | 0.11.x | 1.100.0 |
