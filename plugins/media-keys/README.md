# parallax-media-keys

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

Play, pause, next and what is playing: the keyboard's media keys, the lock screen, the media overlay, a headset's buttons.

| Target | What it uses |
|---|---|
| Windows, Mac, iPhone, Linux | [souvlaki](https://github.com/Sinono3/souvlaki) (a dependency): the media overlay, MPRemoteCommandCenter and MPNowPlayingInfoCenter, MPRIS over D-Bus with zbus (no libdbus) |
| Android | a media session, its media notification and a `mediaPlayback` foreground service |
| Web | `navigator.mediaSession`; a browser without it answers `Error::NotAvailable` |

```rust
use parallax_media_keys::{MediaControlsConfig, MediaKey, NowPlaying, Playback, start_media_controls};

let config = MediaControlsConfig::new("com.example.player", "Example Player");
let started = start_media_controls(config, window, |key, cx| match key {
    MediaKey::PlayPause => toggle(cx),
    MediaKey::Next => next_track(cx),
    _ => {}
}, cx);
// Keep the MediaControls it answers with, then, as the track changes:
controls.set_now_playing(&NowPlaying::new("Title", "Artist"))?;
controls.set_playback(Playback::Playing { position: Some(elapsed) })?;
```

The sound is not played here: play it with `parallax-audio-playback` or your own code, and keep the
`MediaControls` somewhere that lives as long as the sound.

## Android

- The notification has previous, play or pause, next and a seek bar. It shows the launcher icon, or the drawable you
  name with `MediaControlsConfig::android_small_icon`.
- While `Playback::Playing` the service is in the foreground, so the sound goes on in the background. Swiping the app from
  the recent apps ends it: `MediaKey::Stop` comes, and the service and its notification go. `Paused` leaves the foreground, and swiping the notification away sends
  `MediaKey::Stop`. `Stopped` or dropping the controls removes everything.
- Android 12 and newer may refuse to start the service while the app is in the background: `set_playback` then answers
  `Error::NotAllowedInBackground`.
- Android 13's notification permission is not needed: media notifications and controls work without it.
- Google Play: the app declares the `mediaPlayback` foreground service type in the Play Console (App content,
  Foreground service permissions), with a description and a video.
- Every Android app built with this crate gets the service and its two permissions. There is no switch to leave them out.
- An `https://` cover needs `android.permission.INTERNET` in the app. A cover that fails to load is only logged.
- One set of controls at a time: a newer one takes over.

## Web

Browsers show the controls once the page plays sound, and each shows the actions it knows. One set of controls per page:
a newer one takes over. The seek bar needs both a duration and a position.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `FOREGROUND_SERVICE` and `FOREGROUND_SERVICE_MEDIA_PLAYBACK` (added for you). Elsewhere none; an iPhone app that plays in the background declares the `audio` background mode (that is playing, not this crate) |
| Libraries | souvlaki; on Windows the `windows` crate and `raw-window-handle`; Android none; web `js-sys` and `wasm-bindgen` |
| Windows | the overlay belongs to a window; it shows once the app names what plays |
| Mac, iPhone | shown once audio plays through the app |
| Linux | an MPRIS service named after `app_id`; needs a session bus |

## Compatibility

| parallax-media-keys | parallax | Rust |
|---|---|---|
| 0.12.x | 0.12.x | 1.100.0 |
| 0.11.x | 0.11.x | 1.100.0 |
| 0.10.x | 0.10.x | 1.100.0 |
