# Host finds a kind's class by the name Rust gives it and calls its (Context) constructor, in any plugin's package. The
# rest of what Rust looks up is in io.github.xuckless.parallax, which parallax-android's rules keep whole.
-keep class * extends io.github.xuckless.parallax.inlay.InlayObject { <init>(android.content.Context); }
# Android makes a Fragment again from its class name when it restores an Activity.
-keep class io.github.xuckless.parallax.inlay.PermissionFragment { <init>(); }
