// The C functions ParallaxNativeIsland.swift reaches the app's islands through
// (crates/parallax/src/native_island/apple.rs). Main thread only. Host apps use the Swift views, never this.

#pragma once

#include <stdint.h>

/// In points, in the window's coordinates, top left first.
typedef struct {
  double x, y, width, height;
} ParallaxNativeIslandRect;

/// What `ParallaxNativeIslandHear` tells. Closed, so that Swift sees an enum and its switch must name every case.
typedef enum __attribute__((enum_extensibility(closed))) : int32_t {
  /// It has no window: the placeholder shows.
  ParallaxNativeIslandToldWaiting = 0,
  /// `controller` is its window's view controller, to add to the host's.
  ParallaxNativeIslandToldPlace = 1,
  /// Its first frame is on screen.
  ParallaxNativeIslandToldLive = 2,
  /// `json` is why.
  ParallaxNativeIslandToldFailed = 3,
  /// The island's message: `name` and `json`.
  ParallaxNativeIslandToldMessage = 4,
} ParallaxNativeIslandTold;

/// Copy the strings and retain the controller, and act on a later turn of the main queue: some of these come from
/// inside Parallax's own update.
typedef void (*ParallaxNativeIslandHear)(void *context, int32_t told, void *controller, const char *name, const char *json);

typedef struct {
  /// Returns the island, 0 when the app has none of that name. `context` lives until `close`.
  int32_t (*open)(const char *name, const char *args, void *context, ParallaxNativeIslandHear hear);
  /// Where the host's view is, and the part of the window that can be seen there.
  void (*moved)(int32_t island, ParallaxNativeIslandRect bounds, ParallaxNativeIslandRect seen);
  void (*send)(int32_t island, const char *name, const char *json);
  void (*close)(int32_t island);
} ParallaxNativeIslandCalls;

/// Defined by the app crate's `parallax::native_islands!`.
const ParallaxNativeIslandCalls *parallax_native_islands(void);
