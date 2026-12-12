# Code ported from apple_maps_flutter

[apple_maps_flutter](https://github.com/LuisThein/apple_maps_flutter) is BSD-2-Clause (`LICENSE` here). Pinned commit:
`2848c569b9b45ecb1268b845a188deebee7f79ae` (`master`, 2025-01-23). Every file that ports it gets one row with what it left
out (AGENTS.md porting rules 3, 4, 10 and 11).

| apple_maps_flutter path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `ios/Classes/MapView/MapViewExtension.swift` (`getCameraAltitude`) | `2848c56` | `plugins/inlay-map/apple/MapView.swift` (`distance`) | port | its own Mercator maths (→ `MKMetersPerMapPointAtLatitude`), the static zoom, pitch and heading it keeps for every map, zoom limits, bounds. Changed: zoom 20 spans one map point per point, as web maps count (theirs counts from 21) |
