# The inlay runtime makes each kind from its class name (Host.supports in plugins/inlay's Runtime.kt).
-keep class io.github.xuckless.parallax.camera.*Inlay { <init>(android.content.Context); }
# ML Kit makes its components from names in the manifest; its own rules keep the classes but R8's full mode drops their
# constructors.
-keep class * implements com.google.firebase.components.ComponentRegistrar { void <init>(); }
