# Android plugins: activity results

How plugin Java hears about Activity results and the Activity's end. Contract and metadata: [plugins.md](plugins.md).

Plugin Java that starts an Activity for a result (a picker, a share target) or must let go when the Activity goes
registers on `ParallaxActivity` (Java Tier A, Flutter's `ActivityPluginBinding` shape): `addActivityResultListener` /
`removeActivityResultListener` (`ParallaxActivity.ActivityResultListener.onActivityResult(requestCode, resultCode,
data)`, return `true` when it was yours; every listener sees every result) and `addOnDestroyListener` /
`removeOnDestroyListener` (runs before the Activity's GPUI window closes). Get the Activity with
`parallax::android::with_activity` and cast it; pick request codes of your own (parallax-android uses 4137 and 4138).
Main thread only. Example: [FilePicker.java](../crates/android/java/io/github/xuckless/parallax/FilePicker.java).

A plugin's dialog shows through `ParallaxActivity.dialogModule()` (React Native's `DialogModule`, its `KEY_` and
`ACTION_` constants public), so the Activity has one dialog up at a time: parallax-native-ui's action sheet does
([native-ui-android.md](native-ui-android.md)).


---
*Last updated: 2026-12-04 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
