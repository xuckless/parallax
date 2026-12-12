# Code ported from react-native-passkeys

[react-native-passkeys](https://github.com/peterferguson/react-native-passkeys) is MIT (`LICENSE` here, shipped as
`LICENSE-REACT-NATIVE-PASSKEYS`). Pinned tag: `v0.4.2` (`4a95249a3870c0fae713c685918138f612ff4354`). Every file that
ports it gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when a new iOS or Android changes passkeys, diff each row's source path against the newest tag.

| Source path | Parallax path | Kind | Dropped parts |
|---|---|---|---|
| `ios/ReactNativePasskeysModule.swift` (`preparePlatformRegistrationRequest`, `preparePlatformAssertionRequest`), `ios/PasskeyDelegate.swift` | `plugins/passkeys/src/apple.rs` | port (Swift → Rust over objc2) | security keys, large blob and PRF extensions, the biometrics check, the module and its one pending promise. Changed: GPUI's window is the anchor; macOS too |
| `ios/PasskeyOptions.swift`, `ios/PasskeyResponses.swift`, `ios/Shared.swift`, `ios/PublicKey.swift` (`getPublicKey`) | `plugins/passkeys/src/webauthn_json.rs` | port (Swift → Rust) | extensions, `ios/Cbor.swift` (ciborium instead). Changed: `publicKey` is a SubjectPublicKeyInfo, `authenticatorData`, `publicKeyAlgorithm` and `transports` are filled, as WebAuthn says |
| `android/src/main/java/expo/modules/passkeys/ReactNativePasskeysModule.kt` (`create`, `get`) | `plugins/passkeys/android/kotlin/io/github/xuckless/parallax/passkeys/Passkeys.kt` | port | the Gson round trip and its option classes, coroutines (the callback API, which can be cancelled). Fixed: errors named by `javaClass.simpleName`, which R8 renames |
| `src/ReactNativePasskeysModule.web.ts` | `plugins/passkeys/src/web.rs` (`decode_fields`, `response_json`) | port (TypeScript → Rust) | extensions and the warnings about them. Only for browsers without WebAuthn's own JSON functions |
