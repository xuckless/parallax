# Rust calls NativeUi's static methods over JNI by name and binds its natives with RegisterNatives; R8 cannot see
# either. The provider and the share receiver are named in the manifest (AAPT keeps them).
-keep class io.github.xuckless.parallax.nativeui.NativeUi { *; }
