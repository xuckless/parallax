# parallax-audio-playback

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

Sound in a Parallax app. `ShortSound` is a click or an alert: decoded once, kept in memory, played over itself and over
other sound. `AudioPlayer` is one long sound, a file or a stream; dropping it stops it.

| Target | Long sounds | Short sounds |
|---|---|---|
| Windows | Media Foundation's Media Engine | Media Foundation (lewton for OGG) and XAudio2 |
| Linux | the system's GStreamer (`playbin3`), opened at run time | GStreamer, mixed into one stream |
| macOS, iOS | AVPlayer | AVAudioPlayer |
| Android | media3 ExoPlayer | SoundPool |
| Web | `<audio>` | Web Audio |

`ShortSound` reads WAV, OGG Vorbis and MP3. `AudioPlayer` plays what the OS reads: on Linux what the installed
GStreamer plugins decode, and Windows without Microsoft's Web Media Extensions may not read OGG.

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

## What the app must set

| Target | |
|---|---|
| iOS | To play on in the background: `UIBackgroundModes` with `audio` in the app's Info.plist. The crate never declares it |
| Android | Internet permissions come with the crate. To play on in the background: `PlayerOptions::play_in_background` and the playback service of `parallax-media-keys` |
| Linux | GStreamer 1.24 or later with its `base` and `good` plugins (MP3, WAV, OGG Vorbis, the output); other formats need their own plugins. Without GStreamer every call that opens a sound answers `Error::NotAvailable` and the log says why |
| Windows | Nothing. Windows N needs its media feature pack |
| Web | Sound starts from a click (`Error::NeedsPress` otherwise) |

## Limits

- Windows and Linux ignore `PlayerOptions`: a desktop app plays in the background and beside other sound. They never
  send `Interrupted` or `OutputLost`.
- At most 32 short sounds at once; the oldest stops.
- The first `ShortSound::play` waits for the output to open. The output closes after 5 seconds of silence.
- Speed is kept between 0.25 and 4.0. On Linux the pitch holds only with GStreamer's `scaletempo` plugin.

## Compatibility

| parallax-audio-playback | parallax | Rust |
|---|---|---|
| 0.11.x | 0.11.x | 1.100.0 |
