# Code ported from audio_service

audio_service ([ryanheise/audio_service](https://github.com/ryanheise/audio_service)) is MIT (see `LICENSE` here).
Rows follow AGENTS.md porting rules 4 and 10. A crate carrying a port declares `MIT` and ships `LICENSE-AUDIO-SERVICE`.

| audio_service path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `audio_service/android/src/main/java/com/ryanheise/audioservice/AudioService.java` (the media session, the MediaStyle notification and delete intent, entering and leaving the foreground, small art) | `19a4bbb` | `plugins/media-keys/android/java/io/github/xuckless/parallax/mediakeys/MediaKeys.java` | port | the Flutter plugin and its channels, the media browser, queue, ratings, repeat and shuffle modes, custom actions, remote volume, the wake lock, the art cache, content URIs, `MediaButtonReceiver`. Changed: the platform's `android.media.session` in place of androidx.media's compat classes; notification buttons are intents to the service |
