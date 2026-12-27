// Ported from flutter/flutter packages/flutter/lib/src/scheduler/ticker.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Only `Ticker`'s clock: a started ticker takes the time stamp of its first frame as its start, and reports each
// frame's time since then (`_tick`: `_startTime ??= timeStamp; onTick(timeStamp - _startTime)`). Dropped: frame
// scheduling (GPUI's `Window::request_animation_frame`, see element.rs), `TickerFuture`, muting, `absorbTicker`,
// `TickerProvider`, `timeDilation` (a debug global in Flutter; here it is the app's animation clock, clock.rs, and tests
// drive GPUI's fake clock with `advance_clock`, which is the injectable time source).

use std::time::Duration;

use web_time::Instant;

/// A running animation's clock: the time since its first frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ticker {
    /// Started; the next frame becomes time zero.
    Started,
    /// Ticking since the first frame's time stamp.
    Ticking {
        /// The first frame's time stamp.
        start: Instant,
    },
}

impl Ticker {
    /// The time from the first frame to `now`, taking `now` as the first frame if none came yet.
    pub fn elapsed(&mut self, now: Instant) -> Duration {
        match *self {
            Ticker::Started => {
                *self = Ticker::Ticking { start: now };
                Duration::ZERO
            }
            Ticker::Ticking { start } => now.saturating_duration_since(start),
        }
    }
}
