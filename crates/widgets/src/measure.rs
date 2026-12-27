//! Bounds measured in one frame for the next frame's layout (a toast stack's offsets, a popup's size cap, a sheet's
//! detents, a menu's anchor): the one way widgets record them, so each asks for exactly the frames it needs.

use gpui::{App, Bounds, IntoElement, Pixels, Styled, Window, canvas};

/// A canvas over its (relative) parent that hands the parent's bounds to `record` before paint. `record` keeps what
/// the next frame lays out with and says whether that changed. A change asks for that frame, since nothing else may
/// draw one (no motion runs under reduced motion: a toast sat a toast-height off its place); no change asks for
/// nothing, so a settled window stays idle.
pub(crate) fn measure(
    record: impl Fn(Bounds<Pixels>, &mut Window, &mut App) -> bool + 'static,
) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            if record(bounds, window, cx) {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
    .top_0()
    .left_0()
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, ParentElement as _, Render, TestAppContext, div, px};

    use super::*;

    /// A box `width` wide whose bounds are measured into `seen`.
    struct Host {
        width: f32,
        seen: Rc<Cell<Bounds<Pixels>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let seen = self.seen.clone();
            div()
                .relative()
                .w(px(self.width))
                .h(px(20.))
                .child(measure(move |bounds, _, _| seen.replace(bounds) != bounds))
        }
    }

    /// New bounds ask for exactly the one frame that lays out with them; unchanged bounds ask for none. Rows: (name,
    /// the width this frame, frames asked after it).
    #[gpui::test]
    fn new_bounds_ask_for_one_frame(cx: &mut TestAppContext) {
        let seen = Rc::new(Cell::new(Bounds::default()));
        let (host, ref mut cx) = cx.add_window_view({
            let seen = seen.clone();
            move |_, _| Host { width: 100., seen }
        });
        let rows = [
            ("first measure", 100., 1),
            ("unchanged", 100., 0),
            ("wider", 140., 1),
            ("unchanged again", 140., 0),
        ];
        for (name, width, asked) in rows {
            host.update(cx, |host, cx| {
                host.width = width;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
            assert_eq!(frames, asked, "{name}");
        }
    }
}
