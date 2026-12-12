# Code ported from react-native-passkey

[react-native-passkey](https://github.com/f-23/react-native-passkey) (not react-native-passkeys, its neighbour here) is
MIT (`LICENSE` here, shipped as `LICENSE-REACT-NATIVE-PASSKEY`). Pinned tag: `v3.7.1`
(`d10c6126d072a619816bae29189fec171698e422`). Every file that ports it gets one row with what it left out (AGENTS.md
porting rules 3, 4, 10 and 11).

Sync rule: when a new iOS or Android changes passkeys, diff each row's source path against the newest tag.

| Source path | Parallax path | Kind | Dropped parts |
|---|---|---|---|
| `ios/Passkey.swift` (`endRequest`, `handleErrorCode`) | `plugins/passkeys/src/apple.rs` (`OpenSheet`, `request_error`) | port (Swift → Rust) | the timeout, immediate mediation and its "no credential" signs, codes 1, 31 and 1005 (the OS's words stay). Added: a missing domain link told by the OS's words |
| `android/src/main/java/com/reactnativepasskey/PasskeyModule.kt` (`handleRegistrationException`, `handleAuthenticationException`, `mapDomError`) | `plugins/passkeys/android/kotlin/io/github/xuckless/parallax/passkeys/Passkeys.kt` | port | restore credentials, the Signal API, the timeout, immediate mediation, `printStackTrace`. Changed: WebAuthn's error names instead of its own words |
