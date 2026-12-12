# Which way round: native code and Parallax

Up: [SKILL.md](../SKILL.md) · See also: [inlays](inlays.md), [native islands](native-islands.md), [web islands](web-islands.md), [guide page](../../../guide/which-way-round.md)

Ask who owns the app. Don't mix these up:

| The app is | You want | Use |
|---|---|---|
| Parallax | an OS view in the page | **inlay** ([inlays](../../../guide/inlays.md)) |
| Parallax | the OS to pop up an alert, menu, file picker, share sheet | **system UI**: `parallax_system::alert(..)` ([system](../../../guide/system.md)) |
| Parallax | a native view object you already hold | `NativeView` ([native-views-guide.md](../../../docs/native-views-guide.md)) |
| Swift, Kotlin | a Parallax view in one of its pages | **native island** ([native-islands](../../../guide/native-islands.md)) |
| a website | a Parallax view in the page | **web island** ([islands](../../../guide/islands.md)) |
