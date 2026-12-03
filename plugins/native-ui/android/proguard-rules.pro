# Rust calls NativeUi's static methods over JNI by name and binds its natives with RegisterNatives; R8 cannot see
# either. The provider is named in the manifest (AAPT keeps it).
-keep class io.github.xuckless.parallax.nativeui.NativeUi { *; }
