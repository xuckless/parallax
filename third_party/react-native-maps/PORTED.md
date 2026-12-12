# Code ported from react-native-maps

[react-native-maps](https://github.com/react-native-maps/react-native-maps) is MIT (`LICENSE` here). Pinned commit:
`39c6fd177d6c91ea087fcf083fd484f2499b6ea8` (`master`, 2026-09-27). Every file that ports it gets one row with what it left
out (AGENTS.md porting rules 3, 4, 10 and 11).

| react-native-maps path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `ios/AirMaps/AIRMapManager.m` (the tap recognizers), `AIRMap.mm` (`setMapPadding` → `layoutMargins`) | `39c6fd1` | `plugins/inlay-map/apple/MapView.swift` (`init`, `tapped`, `setInsets`) | port (Objective-C → Swift) | long press, drag and double tap events, taps on lines and areas, callouts |
