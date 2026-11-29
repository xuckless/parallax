# iOS accessibility: Flutter oracle rows

Flutter 3.50.1's iOS accessibility tests ([SemanticsObjectTest.mm](https://github.com/flutter/flutter/blob/3.50.1/engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObjectTest.mm),
60 cases; [accessibility_bridge_test.mm](https://github.com/flutter/flutter/blob/3.50.1/engine/src/flutter/shell/platform/darwin/ios/framework/Source/accessibility_bridge_test.mm),
44) sorted for porting as `parallax-ios` test rows (AGENTS.md porting rule 6), run on the simulator like AccessKit's
own ([ios-a11y.md](ios-a11y.md)). Each row builds a `TreeUpdate`, asks the adapter's elements, and checks what
Flutter checks. "Differs" rows are expected to fail first: each is a finding to fix (by a patch to our copy) or to
record as a deliberate difference. Wiring: [ios-a11y-wiring.md](ios-a11y-wiring.md).

## SemanticsObjectTest.mm

| Group | Cases | Status |
|---|---|---|
| Hit testing | `testAccessibilityHitTestFocusAtLeaf`, `testAccessibilityHitTestOutOfRect`, `testAccessibilityHitTestNoFocusableItem` | usable now. Differs: AccessKit takes the topmost (last) child where Flutter takes the first in hit-test order; an unlabelled leaf is still an element in AccessKit, nil in Flutter |
| Traits | `testPlainSemanticsObjectWithLabelHasStaticTextTrait`, `…WithHeadingLevelHasHeaderTrait`, `testIntresetingSemanticsObjectWithLabelHasStaticTextTrait` (and `1`, `2`) | usable now (static text, header, none for a container or text field, button) |
| Toggles | `testFlutterSwitchSemanticsObjectMatchesUISwitch`, `…MatchesUISwitchDisabled`, `testFlutterSemanticsObjectOfRadioButton` | usable now: compare with a real `UISwitch` on the simulator. Differs likely: a toggled radio gets a value and the toggle trait in AccessKit; Flutter gives button, no value |
| Containers | `testSemanticsObjectContainerAccessibilityFrameCoversEntireScreen`, `…UsesScreenOfBridgeViewWindow`, `testRootSemanticsObjectContainerAccessibilityContainerIsBridgeView`, `testChildSemanticsObjectContainerAccessibilityContainerIsParentContainer` | usable now (`frame_source`, `resolve_container`) |
| Lifetime | `testUIFocusSystemMethodsDoNotCrashWhenBridgeIsDead`, `testFlutterSemanticsObjectReturnsNilContainerWhenBridgeIsNotAlive`, `testSemanticsObjectDeallocated` | usable now: an element outliving its adapter answers nil (weak `Context`) |
| Identity, locale | `testFlutterSemanticsObjectHasIdentifier`, `…HasLocale`, `…LocaleNil` | usable now (`author_id`, `language`). `…UseDefaultLocale`, `…PrioritizedSectionLocale`: gap, AccessKit has no app locale |
| Labels | `testFlutterSemanticsObjectMergeTooltipToLabel`, `testSemanticsObjectBuildsAttributedString`, `testFlutterSemanticsObjectAttributedStringsDoNotCrashWhenEmpty` | gap: AccessKit's iOS adapter reads no tooltip and no attributed strings |
| Live region | `testShouldTriggerAnnouncement` | usable now through `update_if_active` (event.rs, #782) |
| Scroll to visible | `testAccessibilityScrollToVisible`, `…WithChild`, `testShouldDispatchShowOnScreenActionForHeader`, `…ForHidden` | gap: AccessKit sends no `ScrollIntoView` when VoiceOver focuses a node; needs core scroll a11y (batch 1, lane A) |
| Slider | `testSliderSemanticsObject` | differs: Flutter activates a slider, AccessKit only clickable nodes |
| Text field | `testTextInputSemanticsObject`, `…_canPerformAction`, `…_editActions` | batch 2, with the `TextInputSemanticsObject` port |
| Platform views | `testFlutterPlatformViewSemanticsContainer`, `testAccessibilityHitTestSearchCanReturnPlatformView` | batch 2, native views |
| Dropped | `testCreate`, `testSetChildren`, `testOldParentDoesNotDetachReparentedChild`, `testSetChildrenInHitTestOrderDoesNotModifyParent`, `testReplaceChildAtIndex`, the 9 `*FlutterScrollableSemanticsObject*`, `testNodeWithImplicitScroll*` (2), `testCanHandle*ScrollExtent*` (2), the 4 `testUIFocusItem*` | Flutter's object graph, its `UIScrollView` stand-ins and `UIFocusSystem` items; AccessKit builds none of these |

## accessibility_bridge_test.mm

| Group | Cases | Status |
|---|---|---|
| Tree updates | `testUpdateSemanticsEmpty`, `testUpdateSemanticsOneNode`, `testScrollableSemanticsContainerReturnsCorrectChildren` | usable now (adapter `accessibility_elements`) |
| Layout and focus events | `testLayoutChangeWithNonAccessibilityElement`, `testLayoutChangeDoesCallNativeAccessibility`, `…WhenFocusChanged`, `testAnnouncesLayoutChangeWithNilIfLastFocusIsRemoved`, `…WithTheSameItemFocused`, `…WhenFocusMovedOutside`, `testAccessibilityObjectDidBecomeFocused` | usable once the notification post is observable (a test hook on `QueuedEvents`); `EventGenerator` already models them |
| Toggles, interaction | `testRadioButtonIsNotSwitchButton`; `testSemanticObjectWithNoAccessibilityFlag…`, `…WithAccessibilityFlagsMarked…`, `testLabeledParentAndChildNotInteractive` | radio usable (differs, as above); `accessibilityRespondsToUserInteraction`: gap |
| Lifetime | `testIsVoiceOverRunning`, `testSemanticsObjectAndContainerAccessAfterBridgeDestruction`, `testAccessibilityMessageAfterDeletion` | usable now |
| Scroll | `testAnnouncesScrollChangeWithLastFocused`, `testAnnouncesScrollChangeDoesCallNativeAccessibility` | gap until core scroll a11y (lane A) gives scroll offsets |
| Dropped | `testCreate`, route announcements (5), modal ignores (3), view-controller rebinding (5), hot restart, channels, platform-view destructor, `testSemanticsDeallocated*`, `testReplacedSemanticsDoesNotCleanupChildren`, `testScrollableSemanticsDeallocated`, `testBridgeReplacesSemanticsNode`, `testHandleEvent`, `testWeakViewController`, `testFlutterSemanticsScrollViewManagedObjectLifecycleCorrectly` | Flutter's bridge, channels and routes |

About 30 + 15 rows are usable; the gaps feed batch 2 and later AccessKit patches.
