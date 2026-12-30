# Rust calls the class by name and binds nativeKey with RegisterNatives; R8 cannot see either.
-keep class io.github.xuckless.parallax.mediakeys.MediaKeys { *; }
-keep class io.github.xuckless.parallax.mediakeys.MediaKeys$Playback
