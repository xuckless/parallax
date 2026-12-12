//! The 1,000-row page: a virtual list whose rows each hold a switch inlay (its state kept per row) and a frame
//! read-out, to judge rule 1 to 4 of docs/inlay.md: only the rows on screen cost anything, scrolling stays smooth.

use std::collections::VecDeque;
use std::ops::Range;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window, div, px,
    uniform_list,
};
use parallax::widgets::ActiveTheme as _;
use parallax_inlay::{Inlay, InlayGroup};
use parallax_inlay_controls as c;
use web_time::Instant;

use crate::Demo;

const ROWS: usize = 1_000;
/// The read-out looks at this much of the past.
const WINDOW: Duration = Duration::from_secs(1);

/// One state per row, and the times of the frames drawn in the last second with how long each took to arrive.
pub struct State {
    on: Vec<bool>,
    frames: VecDeque<(Instant, Duration)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            // Every third row starts on, so a pooled view must be told its row's value each time.
            on: (0..ROWS).map(|row| row % 3 == 0).collect(),
            frames: VecDeque::new(),
        }
    }
}

impl State {
    /// Notes a frame; returns (frames per second, the longest gap between frames in the window), in milliseconds.
    fn frame(&mut self, now: Instant) -> (usize, f32) {
        let gap = self
            .frames
            .back()
            .map_or(Duration::ZERO, |(last, _)| now - *last);
        self.frames.push_back((now, gap));
        while self
            .frames
            .front()
            .is_some_and(|(at, _)| now - *at > WINDOW)
        {
            self.frames.pop_front();
        }
        let worst = self
            .frames
            .iter()
            .map(|(_, gap)| *gap)
            .max()
            .unwrap_or_default();
        (self.frames.len(), worst.as_secs_f32() * 1000.)
    }
}

pub fn draw(demo: &mut Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    // Frames keep coming while the page shows, so the read-out is a rate and not a count of renders.
    window.request_animation_frame();
    let (fps, worst) = demo.rows.frame(Instant::now());
    let border = cx.theme().colors.border;
    // Striped, so a switch that shows anything but its own row round its edges is easy to see.
    let stripes = [cx.theme().colors.background, cx.theme().colors.muted];
    let rows = uniform_list(
        "rows",
        ROWS,
        cx.processor(move |demo: &mut Demo, range: Range<usize>, _, cx| {
            let me = cx.entity();
            range
                .map(|row| {
                    let me = me.clone();
                    div()
                        .h(px(56.))
                        .px(px(16.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .bg(stripes[row % 2])
                        .border_b_1()
                        .border_color(border)
                        .child(format!("Row {}", row + 1))
                        .child(
                            Inlay::new(("row", row), c::Switch::new(demo.rows.on[row]))
                                .background(stripes[row % 2])
                                .on_event(move |event, _, cx| {
                                    me.update(cx, |demo, cx| {
                                        match event {
                                            c::SwitchEvent::Changed(on) => demo.rows.on[row] = *on,
                                        }
                                        cx.notify();
                                    });
                                }),
                        )
                })
                .collect()
        }),
    )
    .size_full();
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(div().px(px(16.)).py(px(4.)).text_sm().child(format!(
            "{fps} frames/s, worst gap {worst:.1} ms in the last second"
        )))
        // The rows' switches move as one OS container.
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(InlayGroup::new("switches", rows)),
        )
        .into_any_element()
}
