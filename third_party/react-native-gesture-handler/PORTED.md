# Code ported from React Native Gesture Handler

React Native Gesture Handler ([software-mansion/react-native-gesture-handler](https://github.com/software-mansion/react-native-gesture-handler))
is MIT (see `LICENSE` here); `parallax-widgets` ships it as `LICENSE-RN-GESTURE-HANDLER`. Every file that ports or
adapts its code gets one row, with what it left out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter).
Pinned commit: `8771eb9e6f8c5c2f39cdf76b17ed11b4a3b1b1c7`. When it moves, diff each row's file between the pinned
commit and the new one and port the fixes.

| Path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `packages/react-native-gesture-handler/src/components/ReanimatedSwipeable/ReanimatedSwipeable.tsx` (`handleRelease`, `updateAnimatedEvent`, `DRAG_TOSS`) | `8771eb9` | `crates/widgets/src/swipe.rs` (`SwipeGeometry::settle`, `SwipeGeometry::offset`) | port (TypeScript → Rust) | friction and overshoot friction (fixed at their default 1), the will-open/open/close callbacks, two-finger tracking, `dragOffsetFromLeftEdge`/`RightEdge` (GPUI's touch slop starts the drag), the Reanimated shared values and the imperative methods (`openLeft`, `close`, `reset`). Changed: `rowState` is `Swipe::{Closed, Open(side)}`; the release decides a full swipe first (Flutter's `Dismissible` row in the Flutter ledger) |
