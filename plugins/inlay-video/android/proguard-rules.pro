# The inlay runtime makes each kind from its class name (Host.supports in plugins/inlay's Runtime.kt).
-keep class io.github.xuckless.parallax.video.*Inlay { <init>(android.content.Context); }
# Android makes a Fragment again from its class name when it restores an Activity.
-keep class io.github.xuckless.parallax.video.PictureInPicture { <init>(); }
