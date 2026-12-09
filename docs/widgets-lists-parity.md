# Lists: parity

Features of [`List`, `VirtualList` and swipe actions](widgets-lists.md) against gpui-kit, Flutter, React Aria and
React Native. The last column says whether Parallax has it; a deferred row says why.

| Feature | gpui-kit | Flutter | React Aria / RN | Parallax |
|---|---|---|---|---|
| Row slots, selected, disabled | `ListItem` | `ListTile`, `CupertinoListTile` | `GridListItem` | present |
| Grouped and inset-grouped sections, footers | — | `CupertinoListSection` | RN `SectionList` | present |
| Virtualization | `VirtualList` | `ListView.builder` | `FlatList` | present (GPUI `list`) |
| Sticky section headers | — | `SliverPersistentHeader` | `stickySectionHeadersEnabled` | present (virtual list); headers swap, no push-up |
| Single / multiple selection, listbox keys | `List` delegate | — | `useGridList`, selection | present, with type to find and Shift range selection (`useTypeSelect`, selection manager) |
| Swipe actions, full swipe, destructive | — | `Dismissible` | RNGH `Swipeable` | present |
| Swipe actions by keyboard / screen reader | — | `CustomSemanticsAction` | `accessibilityActions` | present: context menu and custom actions (patch 0120) |
| Reorder by drag | — | `ReorderableListView` | `react-native-draggable-flatlist` | present: grip (mouse, finger), edge auto-scroll, Alt+arrows, Move up/down actions; no long-press-anywhere drag (it would fight the context menu) |
| Swipe by trackpad / mouse drag | — | (desktop) | — | deferred: a mouse drag would fight text selection; the context menu covers it |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.7.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
