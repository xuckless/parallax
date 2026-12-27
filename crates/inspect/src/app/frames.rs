//! The frames each window drew, from GPUI's profiler, and when a window stands still.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use gpui::profiler::{FrameEvent, FrameTiming, FrameTimingCollector, set_trace_enabled};
use gpui::{App, AsyncApp, WindowId};
use parallax_widgets::dev::FrameBar;
use web_time::Instant;

use crate::protocol::{FrameTimes, Shown};

/// How many frames are kept, all windows together: ten seconds at 60 Hz.
const KEPT: usize = 600;
// Ported from longbridge/nsh crates/nsh-testing/src/agent.rs (`QUIET`, `SETTLE`, `POLL`) @ 138a434c (v0.10.0). Copyright
// 2026 Longbridge. Apache-2.0, see third_party/nsh/LICENSE-APACHE.
/// How long a window draws nothing before it counts as still.
const QUIET: Duration = Duration::from_millis(100);
/// How long an act waits for that at most: a window with a running spinner never is.
pub(super) const SETTLE: Duration = Duration::from_secs(2);
/// How often it is looked at.
pub(super) const POLL: Duration = Duration::from_millis(20);

/// A drawn frame, and how many refreshes it missed once it was handed to the display.
struct Frame {
    timing: FrameTiming,
    missed: Option<u64>,
}

/// The last frames.
pub(super) struct Frames {
    collector: FrameTimingCollector,
    kept: VecDeque<Frame>,
}

impl Frames {
    /// Turns GPUI's frame recording on, for the whole process.
    pub(super) fn record() -> Self {
        set_trace_enabled(true);
        Self {
            collector: FrameTimingCollector::new(),
            kept: VecDeque::new(),
        }
    }

    /// Takes what GPUI recorded since the last call.
    fn collect(&mut self) {
        for event in self.collector.collect_unseen() {
            match event {
                FrameEvent::Draw(timing) => {
                    if self.kept.len() == KEPT {
                        self.kept.pop_front();
                    }
                    self.kept.push_back(Frame {
                        timing,
                        missed: None,
                    });
                }
                FrameEvent::Present(present) => {
                    let drawn = (self.kept.iter_mut().rev())
                        .find(|frame| frame.timing.window_id == present.window_id);
                    if let Some(frame) = drawn {
                        frame.missed = frame.timing.missed_refreshes(present.present_start);
                    }
                }
            }
        }
    }

    fn of(&self, window: WindowId) -> impl DoubleEndedIterator<Item = &Frame> {
        self.kept
            .iter()
            .filter(move |frame| frame.timing.window_id == window)
    }

    /// The numbers of `window`'s frames.
    pub(super) fn times(&mut self, window: WindowId) -> FrameTimes {
        self.collect();
        let ms = |time: Duration| time.as_secs_f32() * 1000.;
        let recent_ms: Vec<f32> = self
            .of(window)
            .map(|frame| ms(frame.timing.draw_duration()))
            .collect();
        let mut sorted = recent_ms.clone();
        sorted.sort_by(f32::total_cmp);
        let at = |share: f32| {
            let last = sorted.len().saturating_sub(1);
            let index = (last as f32 * share).ceil() as usize;
            sorted.get(index).copied().unwrap_or_default()
        };
        FrameTimes {
            frames: recent_ms.len(),
            refresh_ms: self
                .of(window)
                .next_back()
                .and_then(|frame| frame.timing.refresh_interval)
                .map(ms),
            draw_p50_ms: at(0.5),
            draw_p95_ms: at(0.95),
            draw_max_ms: at(1.),
            dropped: self
                .of(window)
                .filter_map(|frame| frame.missed)
                .reduce(|a, b| a + b),
            recent_ms,
        }
    }
}

/// The last frames, where the dev overlay finds them.
pub(super) struct Recorded(pub(super) Rc<RefCell<Frames>>);

impl gpui::Global for Recorded {}

/// `window`'s last `count` frames and its display's refresh time, for the dev overlay (`dev::Reads`).
pub(super) fn bars(window: WindowId, count: usize, cx: &App) -> (Vec<FrameBar>, Option<Duration>) {
    let Some(Recorded(frames)) = cx.try_global::<Recorded>() else {
        return (Vec::new(), None);
    };
    let mut frames = frames.borrow_mut();
    frames.collect();
    let last = frames.of(window).next_back();
    let budget = last.and_then(|frame| frame.timing.refresh_interval);
    let mut bars: Vec<FrameBar> = frames
        .of(window)
        .rev()
        .take(count)
        .map(|frame| FrameBar {
            took: frame.timing.draw_duration(),
            missed: frame.missed.unwrap_or_default(),
        })
        .collect();
    bars.reverse();
    (bars, budget)
}

/// How long [`next_frame`] waits: a hidden window draws none.
const NEXT_FRAME: Duration = Duration::from_secs(1);

/// Waits for a frame begun after `start` in any window.
pub(super) async fn next_frame(start: Instant, frames: &RefCell<Frames>, cx: &AsyncApp) -> Shown {
    let clock = cx.background_executor().clone();
    loop {
        let drawn = {
            let mut frames = frames.borrow_mut();
            frames.collect();
            frames
                .kept
                .iter()
                .find(|frame| frame.timing.draw_start >= start)
                .map(|frame| frame.timing.draw_end)
        };
        if let Some(end) = drawn {
            return Shown {
                after_ms: Some(end.saturating_duration_since(start).as_secs_f32() * 1000.),
            };
        }
        if clock.now().saturating_duration_since(start) >= NEXT_FRAME {
            return Shown { after_ms: None };
        }
        clock.timer(POLL).await;
    }
}

/// Waits until `window` has drawn nothing for [`QUIET`], `limit` at most; whether it did.
pub(super) async fn still(
    window: WindowId,
    limit: Duration,
    frames: &RefCell<Frames>,
    cx: &AsyncApp,
) -> bool {
    let clock = cx.background_executor().clone();
    let start = clock.now();
    loop {
        clock.timer(POLL).await;
        let now = clock.now();
        let drawn = {
            let mut frames = frames.borrow_mut();
            frames.collect();
            frames
                .of(window)
                .next_back()
                .map(|frame| frame.timing.draw_end)
        };
        let since = drawn.map_or(start, |drawn| drawn.max(start));
        if now.saturating_duration_since(since) >= QUIET {
            return true;
        }
        if now.saturating_duration_since(start) >= limit {
            return false;
        }
    }
}
