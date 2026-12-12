# Code ported from Google Pay's Android quickstart

[google-pay/android-quickstart](https://github.com/google-pay/android-quickstart) is Apache-2.0 (`LICENSE` here). The pay
button on Android takes the shape of its requests. Pinned commit: `fd898fe31e616d2948b2bb445ad565bf3fcce781`. Every file that
ports it gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when Google changes the request's `apiVersion`, read the source path below.

| Quickstart path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `kotlin/app/src/main/java/com/google/android/gms/samples/pay/util/PaymentsUtil.kt` | `fd898fe` | `plugins/inlay-pay-button/android/kotlin/io/github/xuckless/parallax/pay/PaymentsUtil.kt` | port | shipping and billing addresses, its constants (a `PayRequest`), direct tokenization. Added: line items, the callback that keeps the sheet open |
