//! The speed screen (`--speed <rows>`, docs/speed.md): one long virtual list in place of the tabs, which scrolls itself
//! and prints its numbers as `speed: <event> key=value …` log lines for scripts/speed-numbers.py. A normal run builds
//! none of it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{
    App, AppContext as _, Context, Entity, InputEvent as _, IntoElement, ParentElement as _,
    Render, ScrollDelta, ScrollEvent, ScrollHandle, Styled as _, TouchPhase, Window, canvas, div,
    point, px,
};
use parallax::widgets::{ActiveTheme as _, ListRow, RowIndex, VirtualList, VirtualListState};
use web_time::{Instant, SystemTime};

/// After the first frame, before the app says it is at rest.
const REST: Duration = Duration::from_secs(3);
/// After each of the rest and settled lines, so the script reads memory while nothing scrolls.
const SAMPLE: Duration = Duration::from_secs(3);
/// How long the list scrolls.
const SCROLL: Duration = Duration::from_secs(10);
/// Logical px per second, the demo's `--autoscroll` pace (examples/demo).
const PACE: f32 = 2400.;

/// The list and when its last paint ended.
pub struct Speed {
    list: Entity<VirtualListState>,
    scroll: ScrollHandle,
    painted: Rc<Cell<Instant>>,
}

impl Speed {
    /// The view, its run already started: first frame, rest, scroll, settled.
    pub fn new(rows: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scroll = ScrollHandle::new();
        let painted = Rc::new(Cell::new(Instant::now()));
        let run = Run {
            started: Instant::now(),
            last: Instant::now(),
            intervals: Vec::new(),
            work: Vec::new(),
            painted: painted.clone(),
            scroll: scroll.clone(),
        };
        // A frame's callbacks run before it is presented: the second one runs after the first frame is out.
        window.on_next_frame(move |window, _| {
            window.on_next_frame(move |window, cx| {
                let unix_ms = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .map_or(0, |since| since.as_millis());
                log::info!("speed: first_frame unix_ms={unix_ms}");
                window
                    .spawn(cx, async move |cx| {
                        cx.background_executor().timer(REST).await;
                        log::info!("speed: rest rows={rows}");
                        cx.background_executor().timer(SAMPLE).await;
                        cx.update(|window, cx| {
                            let now = Instant::now();
                            Run {
                                started: now,
                                last: now,
                                ..run
                            }
                            .step(window, cx)
                        })
                    })
                    .detach();
            });
        });
        Self {
            list: cx.new(|cx| VirtualListState::new([rows], cx)),
            scroll,
            painted,
        }
    }
}

impl Render for Speed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let painted = self.painted.clone();
        div()
            .size_full()
            .bg(colors.background)
            .text_color(colors.foreground)
            .child(
                VirtualList::new("speed", &self.list)
                    .accessibility_label("Speed")
                    .track_scroll(&self.scroll)
                    .size_full()
                    .row(|ix: RowIndex, _, _| {
                        ListRow::new(("speed", ix.row))
                            .title(format!("Row {}", ix.row + 1))
                            .subtitle("A second line of text")
                    }),
            )
            // Painted last: the end of the app's own work on this frame.
            .child(
                canvas(|_, _, _| {}, move |_, _, _, _| painted.set(Instant::now()))
                    .absolute()
                    .size_0(),
            )
    }
}

/// The scroll: one synthetic wheel event per frame, as the demo's `Autoscroll` does.
struct Run {
    started: Instant,
    last: Instant,
    /// Each frame's interval since the one before, in ms.
    intervals: Vec<f32>,
    /// Each frame's own work, from its step to its paint's end (without the renderer's present), in ms.
    work: Vec<f32>,
    painted: Rc<Cell<Instant>>,
    scroll: ScrollHandle,
}

impl Run {
    fn step(mut self, window: &mut Window, cx: &mut App) {
        let now = Instant::now();
        let dt = now - self.last;
        // The first step has no frame before it.
        if dt > Duration::ZERO {
            self.intervals.push(dt.as_secs_f32() * 1000.);
            if self.painted.get() > self.last {
                self.work
                    .push((self.painted.get() - self.last).as_secs_f32() * 1000.);
            }
        }
        self.last = now;
        let done = now - self.started >= SCROLL;
        let size = window.viewport_size();
        let event = ScrollEvent {
            position: point(size.width * 0.5, size.height * 0.5),
            // A long stall scrolls no further than a 20 frames/s step would.
            delta: ScrollDelta::Pixels(point(px(0.), px(-PACE * dt.as_secs_f32().min(0.05)))),
            touch_phase: if done {
                TouchPhase::Ended
            } else {
                TouchPhase::Moved
            },
            ..Default::default()
        };
        window.dispatch_event(event.to_platform_input(), cx);
        if !done {
            window.on_next_frame(move |window, cx| self.step(window, cx));
            return;
        }
        self.intervals.sort_by(f32::total_cmp);
        self.work.sort_by(f32::total_cmp);
        let at = |ms: &[f32], quantile: f32| {
            ms.get((ms.len().saturating_sub(1) as f32 * quantile) as usize)
                .copied()
                .unwrap_or(0.)
        };
        log::info!(
            "speed: scrolled frames={} frame_p50_ms={:.2} frame_p95_ms={:.2} frame_p99_ms={:.2} work_p50_ms={:.2} \
             work_p95_ms={:.2} px={:.0}",
            self.intervals.len(),
            at(&self.intervals, 0.5),
            at(&self.intervals, 0.95),
            at(&self.intervals, 0.99),
            at(&self.work, 0.5),
            at(&self.work, 0.95),
            -f32::from(self.scroll.offset().y),
        );
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(SAMPLE).await;
                log::info!("speed: settled");
            })
            .detach();
    }
}
