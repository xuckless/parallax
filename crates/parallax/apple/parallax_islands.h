// The C functions ParallaxIsland.swift reaches the app's islands through (crates/parallax/src/island/apple.rs). Main
// thread only. Host apps use the Swift views, never this.

#pragma once

#include <stdint.h>

/// In points, in the window's coordinates, top left first.
typedef struct {
  double x, y, width, height;
} ParallaxIslandRect;

/// What `ParallaxIslandHear` tells. Closed, so that Swift sees an enum and its switch must name every case.
typedef enum __attribute__((enum_extensibility(closed))) : int32_t {
  /// It has no window: the poster shows.
  ParallaxIslandToldWaiting = 0,
  /// `controller` is its window's view controller, to add to the host's.
  ParallaxIslandToldPlace = 1,
  /// Its first frame is on screen.
  ParallaxIslandToldLive = 2,
  /// `json` is why.
  ParallaxIslandToldFailed = 3,
  /// The island's message: `name` and `json`.
  ParallaxIslandToldMessage = 4,
} ParallaxIslandTold;

/// Copy the strings and retain the controller, and act on a later turn of the main queue: some of these come from
/// inside Parallax's own update.
typedef void (*ParallaxIslandHear)(void *context, int32_t told, void *controller, const char *name, const char *json);

typedef struct {
  /// Returns the island, 0 when the app has none of that name. `context` lives until `close`.
  int32_t (*open)(const char *name, const char *args, void *context, ParallaxIslandHear hear);
  /// Where the host's view is, and the part of the window that can be seen there.
  void (*moved)(int32_t island, ParallaxIslandRect bounds, ParallaxIslandRect seen);
  void (*send)(int32_t island, const char *name, const char *json);
  void (*close)(int32_t island);
} ParallaxIslandCalls;

/// Defined by the app crate's `parallax::islands!`.
const ParallaxIslandCalls *parallax_islands(void);
