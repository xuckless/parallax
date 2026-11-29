# Android accessibility checks

How [Android accessibility](android-a11y.md) is checked on the emulator, what TalkBack does on `examples/hello` today,
and which of Flutter's `AccessibilityBridgeTest` cases become oracle rows. Host tests:
[a11y/tests.rs](../crates/android/src/a11y/tests.rs) (`cargo test -p parallax-android a11y`).

## Emulator

TalkBack ships only in Google Play system images: AVD `parallax_talkback_35` (`system-images;android-35;google_apis_playstore;x86_64`,
Pixel 7). Start it headless, as [gate-1.md](gate-1.md) does, then `cargo parallax run android`. With the app running,
[`scripts/android-a11y.sh`](../scripts/android-a11y.sh):

- `talkback on|off`: TalkBack through `settings put secure enabled_accessibility_services` (grants its notification
  permission first, whose prompt would cover the app).
- `dump [table]`: the app's nodes as uiautomator sees them, one row each: class, content description, text, set flags,
  tab-separated. With a table file (rows in the same format, `#` comments) it diffs. Keep TalkBack on while dumping:
  uiautomator is itself an accessibility client that connects, reads and disconnects, so without TalkBack the tree
  is activated by the dump and dropped right after; the first dump can see only the root (GPUI sends its nodes with
  its next frame).
- `activate <label> <log line>`: holds a finger on the node (the emulator console's touchscreen, `adb emu event
  mouse`: TalkBack's touch explorer ignores `adb shell input`), then double taps, and waits for the app's log line.
  It proves hover routing, accessibility focus and `ACTION_CLICK` reaching GPUI.

Never run `uiautomator events` alongside TalkBack: a UiAutomation connection suspends every accessibility service, and
only one may exist (a second `uiautomator` fails). Logcat shows GPUI's `Accessibility activated` / `deactivated` and
any `parallax: accessibility: …` JNI failure.

## TalkBack on hello today (2026-11-28, wave-17)

- hello's main screen (merged wave-17): its three text fields as `EditText` (the password one `password`) and the
  **Accessibility** button. `activate Accessibility` (hover, TalkBack's focus, a double tap's `ACTION_CLICK`) opens
  the accessibility screen, which dumps as a scrollable
  `ListView` with every control of [examples-a11y.md](examples-a11y.md) (`Button`, `CheckBox`, `ToggleButton`,
  `SeekBar`, `EditText`, `ImageView`, the `Rows` list as a scrollable `ListView`; uiautomator leaves out the rows
  scrolled off screen). Headings, the counter and list rows are plain `View`s (AccessKit sets no heading or
  collection item info, below). TalkBack off then on drops and rebuilds the tree.
- Cannot yet: what AccessKit's adapter never sets (below).

## Flutter oracle rows (`AccessibilityBridgeTest`, 3.50.1)

[a11y/oracle.rs](../crates/android/src/a11y/oracle.rs) runs them on the host against the ported adapter, one named row
each: Flutter's semantics node becomes the AccessKit node GPUI sends, and the row checks the adapter's decision (the
node info's values, the queued events, GPUI's requests). Copying a decision into the Java node info is JNI, which the
emulator's dump checks. AccessKit's behaviour is the expected one where it differs from Flutter's, noted in the row.

- **Host rows:** `itDescribesNonTextFieldsWithAContentDescription`, `itIgnoresUnfocusableNodeDuringHitTest`,
  `itHoverOverOutOfBoundsDoesNotCrash`, `itDoesNotCrashWhenHitTestingChildWithUninitializedTransform`,
  `itPerformsClearAccessibilityFocusCorrectly`, `itSetsFocusabilityBasedOnFlagsCorrectly` (AccessKit: focusable means
  GPUI's focus action), `itSetsFocusedNodeBeforeSendingEvent`, `itClearsFocusedNodeBeforeSendingEvent`,
  `sendFocusAccessibilityEvent`, `itSetsCheckedStateBasedOnFlagsCorrectly` (mixed reads checked before API 36), the
  class-name rows (`itAddsScrollViewToClassName`: AccessKit's `ListView`; `ProgressBar`, `ComboBox`, `MenuItem`,
  `MenuItemCheckbox`, `MenuItemRadio`, `ListView`, `RadioGroup`; `Menu` and the popup flag from Flutter, below), `itAddsRangeInfoToProgressBar`,
  `itAddsRangeInfoToSlider_withPercentage` (numbers, not strings), `itAddsActionSetProgressForSlider`,
  `itOmitsActionSetProgressForProgressBar`, `itCreatesURLSpanForlinkURL` (AccessKit: the `targetUrl` extra).
- **Text runs** (GPUI's fields send one `TextRun` per line, `text_field_a11y`): `itCanPredictSetSelection`,
  `itCanPredictCursorMovementsWithGranularityCharacter`, `…Line` (AccessKit moves by Android's text segments: the caret
  ends at the far end of the line it reads), `itAlsoFireSelectionEventWhenPredictCursorMovements`,
  `itDoesNotFireSelectionEventWhenPredictCursorMovementsDoesNotChangeSelection`. Not yet: `…WithGranularityWord` and
  `…WordUnicode`: the runs carry no `word_starts`, so word steps have no words to stop at.
- **Native views:** `itProducesPlatformViewNodeForHybridComposition`, `itMakesPlatformViewImportantForAccessibility`,
  `itMakesPlatformViewNoImportantForAccessibility`, `itUnfocusesPlatformViewWhenPlatformViewGoesAway` (Android clears
  the focus inside a View made `NO_HIDE_DESCENDANTS`), `itIgnoresPlatformViewsDuringHoverIfRequested` (GPUI's view is
  always the overlay), `itFindsPlatformViewsDuringHoverByDefault` (a placeholder without a View),
  `itDoesNotCrashWhenEmbeddedViewIsNull`; and a grafted tree's hover and click.
- **Emulator only (JNI):** `itTakesGlobalCoordinatesOfFlutterViewIntoAccount` (bounds plus the view's screen position:
  `activate` lands on the node), `SetSourceAndPackageNameForAccessibilityEvent` (event.rs sets both on every event).
- **Differs by design:** `itAddsClickActionToSliderNodeInfo` (AccessKit #807 omits it: TalkBack's double tap then sets
  the middle).
- **Filled from Flutter** (AccessKit sets none of it; ported from `BaseRoleConfigurator` and its role configurators,
  one commit each, listed in [a11y/node.rs](../crates/android/src/a11y/node.rs)'s header): `itAddsMenuToClassName`
  and the popup flag, `itAddsRangeInfoToProgressBar_missingMinAndMaxValue`, the
  `clickable` flag with the click action (`configureTappable`), `itSetsHeadingWhenHeadingLevelIsPositive`,
  `itDescribesTextFieldsWithTextAndHint` (a field's label is its hint, as an `EditText`'s), `itAddsCollectionInfoAPI32/33`
  and `itAddsCollectionItemInfoAPI32/33` (from GPUI's set size and positions; Flutter's rule for nested scroll views,
  which keys off the accessibility focus, is not ported), `itSetsExpandedStateBasedOnFlagsCorrectly` and expand / collapse
  (from API 36, as Flutter: the emulator's API 35 shows none), `itCanPerformSetText` (predicted, as Flutter).
- **Gaps (AccessKit sets none of it):** `itSetsNodeImportantForAccessibility*`, `itSetsTraversalAfter`,
  `itSetsTooltipCorrectly`, `itSetsIdentifierCorrectly`, the API 36 checked/expanded content changes.
- **Not applicable:** channels, routes and announcements, locale spans, OS flags (bold text, invert colours, high
  contrast, animations: [os-settings.md](os-settings.md)), release.
