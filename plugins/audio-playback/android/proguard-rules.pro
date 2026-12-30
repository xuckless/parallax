# Rust makes these, calls their methods by name and binds their natives with RegisterNatives; R8 cannot see any of it.
-keep class io.github.xuckless.parallax.audio.AudioPlayer { *; }
-keep class io.github.xuckless.parallax.audio.ShortSound { *; }
