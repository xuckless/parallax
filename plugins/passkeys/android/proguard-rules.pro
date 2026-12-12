# Rust makes the request and calls its methods over JNI by name, and binds its native with RegisterNatives; R8 cannot see
# either.
-keep class io.github.xuckless.parallax.passkeys.PasskeyRequest { *; }
# CredentialManager finds Google Play services' provider by name
# (https://developer.android.com/identity/credential-manager/prerequisites).
-if class androidx.credentials.CredentialManager
-keep class androidx.credentials.playservices.** { *; }
