# Native islands: Parallax in a Swift or Kotlin app

Up: [SKILL.md](../SKILL.md) · See also: [which way round](which-way-round.md), [guide page](../../../guide/native-islands.md), [iOS](../../../docs/native-islands-ios.md), [Android](../../../docs/native-islands-android.md), [example](../../../examples/native-islands/)

A native island in three moves (iOS 17, Android API 28; not macOS yet):

1. In a `cdylib` crate: `parallax::native_islands!({ "counter" => Counter::new });` where
   `fn new(island: NativeIsland, window: &mut Window, cx: &mut Context<Self>) -> Self`. `island.arguments_json()`
   is the host's text, `island.on_message_from_host(cx, ..)` hears it, `island.send_message_to_host(name, json)` answers.
2. `cargo parallax build ios --native-islands-package` (a Swift package), or the same for `android` (a Maven repository).
3. In the app: `ParallaxNativeIsland("counter", argumentsJSON: "3", messageSender: sender, onMessageFromIsland: { name,
   json in … }) { ProgressView() }.frame(height: 160)`; in Compose the same names (`argumentsJson`). A map or list inside:
   `pointerInput: .islandOnly`.
