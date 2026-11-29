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

- hello sets no accessibility roles yet, so GPUI's tree is the window root alone: TalkBack finds one unnamed View and
  has nothing to read or activate. Wave 17's hello accessibility screens add the nodes and expected tables.
- With roles on hello's two buttons (a local, uncommitted check): the dump shows both as `android.widget.Button`
  with their labels and screen bounds; exploring one gives hover enter and TalkBack's accessibility focus;
  a double tap sends `ACTION_CLICK`, GPUI clicks the button (`trace: recording`). TalkBack off then on drops
  and rebuilds the tree.
- Cannot yet: anything GPUI's tree lacks (live regions and scroll actions wait for the core patches; text fields
  expose no text ranges, so no cursor movement by granularity), and what AccessKit's adapter never sets (below).

## Flutter oracle rows (`AccessibilityBridgeTest`, 3.50.1)

Batch 2 runs these on the emulator against hello's a11y screens; AccessKit's behaviour is the expected one where it
differs from Flutter's, noted here.

- **Rows:** `itDescribesNonTextFieldsWithAContentDescription`, `itTakesGlobalCoordinatesOfFlutterViewIntoAccount`,
  `itIgnoresUnfocusableNodeDuringHitTest`, `itHoverOverOutOfBoundsDoesNotCrash`,
  `itDoesNotCrashWhenHitTestingChildWithUninitializedTransform`, `itPerformsClearAccessibilityFocusCorrectly`,
  `itSetsFocusabilityBasedOnFlagsCorrectly`, `itSetsFocusedNodeBeforeSendingEvent`, `itClearsFocusedNodeBeforeSendingEvent`,
  `sendFocusAccessibilityEvent`, `SetSourceAndPackageNameForAccessibilityEvent`, `itSetsCheckedStateBasedOnFlagsCorrectly`,
  `itAddsScrollViewToClassName`, `itAddsProgressBarToClassName`, `itAddsComboBoxToClassName`, `itAddsMenuToClassName`,
  `itAddsMenuItemToClassName`, `itAddsMenuItemCheckboxToClassName`, `itAddsMenuItemRadioToClassName`,
  `itAddsListViewToClassName`, `itAddsRadioGroupToClassName`, `itAddsRangeInfoToProgressBar`,
  `itAddsRangeInfoToSlider_withPercentage`, `itAddsActionSetProgressForSlider`, `itOmitsActionSetProgressForProgressBar`,
  `itAddsRangeInfoToProgressBar_missingMinAndMaxValue`, `itCreatesURLSpanForlinkURL` (AccessKit: the `targetUrl` extra).
- **Once GPUI fields expose text runs:** `itCanPredictSetSelection`, `itCanPredictCursorMovementsWithGranularityWord`,
  `…WordUnicode`, `…Line`, `…Character`, `itAlsoFireSelectionEventWhenPredictCursorMovements`,
  `itDoesNotFireSelectionEventWhenPredictCursorMovementsDoesNotChangeSelection`.
- **Native views (batch 2):** `itProducesPlatformViewNodeForHybridComposition`, `itMakesPlatformViewImportantForAccessibility`,
  `itMakesPlatformViewNoImportantForAccessibility`, `itFindsPlatformViewsDuringHoverByDefault`,
  `itUnfocusesPlatformViewWhenPlatformViewGoesAway`, `itDoesNotCrashWhenEmbeddedViewIsNull`.
- **Differs by design:** `itAddsClickActionToSliderNodeInfo` (AccessKit #807 omits it: TalkBack's double tap then sets
  the middle).
- **Gaps (AccessKit sets none of it):** `itDescribesTextFieldsWithTextAndHint` (hint), `itSetsHeadingWhenHeadingLevelIsPositive`,
  `itAddsCollectionInfoAPI32/33`, `itAddsCollectionItemInfoAPI32/33`, `itSetsExpandedStateBasedOnFlagsCorrectly`,
  expand/collapse, `itCanPerformSetText`, `itSetsNodeImportantForAccessibility*`, `itSetsTraversalAfter`,
  `itSetsTooltipCorrectly`, `itSetsIdentifierCorrectly`, the API 36 checked/expanded content changes; nor the
  `clickable` flag (uiautomator shows `clickable="false"`; TalkBack reads the click action).
- **Not applicable:** channels, routes and announcements, locale spans, OS flags (bold text, invert colours, high
  contrast, animations: [os-settings.md](os-settings.md)), release.
