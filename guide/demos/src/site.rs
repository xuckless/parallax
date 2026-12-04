//! The homepage's islands (docs/site.md): demos the site shows that no guide page has. `hello` runs the homepage's
//! "Write it once" sample (crate::hello).

use parallax::prelude::*;

use crate::host::Demo;

/// Site demo id → demo. Add a row per homepage island (its height is set in site/web/index.html).
pub const SITE_DEMOS: &[(&str, Demo)] = &[
    ("hello", crate::hello::island),
    ("settings_card", settings_card),
    ("home_glass", home_glass),
    ("home_motion", home_motion),
    ("home_widgets", home_widgets),
];

/// "Every platform": one small settings card the platform cards re-skin (a switch, a slider, a segmented control
/// and a button), the same widgets in every look.
fn settings_card(window: &mut Window, cx: &mut App) -> AnyElement {
    use parallax::widgets::*;
    let theme = cx.theme();
    let (card, border, muted) = (
        theme.colors.surface,
        theme.colors.border,
        theme.colors.muted_foreground,
    );
    let radius = theme.radius.lg;
    div()
        .w(px(340.))
        .p_4()
        .flex()
        .flex_col()
        .gap_4()
        .bg(card)
        .border_1()
        .border_color(border)
        .rounded(radius)
        .child(
            div()
                .text_lg()
                .font_weight(parallax::gpui::FontWeight::SEMIBOLD)
                .child("Display"),
        )
        .child(crate::demo_switch(window, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().text_color(muted).child("Brightness"))
                .child(crate::demo_slider(window, cx)),
        )
        .child(crate::demo_segmented(window, cx))
        .child(
            div().flex().justify_end().child(
                Button::new("apply")
                    .variant(ButtonVariant::Primary)
                    .child("Apply"),
            ),
        )
        .into_any_element()
}

/// The glass pane's colours behind it: the guide's glass demo's (guide/glass.md), bright so the glass shows.
const STRIPES: [u32; 4] = [0xef4444, 0x22c55e, 0x3366cc, 0xeab308];
/// One stripe's width.
const STRIPE_WIDTH: f32 = 90.;
/// Copies of the stripes in the band: it slides by one copy and loops without a seam, so this many cover a 1600 px
/// wide island at any moment.
const STRIPE_COPIES: usize = 8;

/// Where the glass pane is: resting at `at` (from the stage's top left), or following the pointer that grabbed it
/// `grab` away from `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pane {
    Resting {
        at: parallax::gpui::Point<Pixels>,
    },
    Dragging {
        at: parallax::gpui::Point<Pixels>,
        grab: parallax::gpui::Point<Pixels>,
    },
}

/// What the pointer does to the pane, in window coordinates.
#[derive(Clone, Copy)]
enum PaneEvent {
    Press(parallax::gpui::Point<Pixels>),
    Move(parallax::gpui::Point<Pixels>),
    Release,
}

impl Pane {
    fn at(self) -> parallax::gpui::Point<Pixels> {
        match self {
            Pane::Resting { at } | Pane::Dragging { at, .. } => at,
        }
    }

    /// The one transition table: `state × event → next`. A move or release while resting, or a second press while
    /// dragging, changes nothing.
    fn next(self, event: PaneEvent) -> Self {
        match (self, event) {
            (Pane::Resting { at }, PaneEvent::Press(pointer)) => Pane::Dragging {
                at,
                grab: pointer - at,
            },
            (Pane::Dragging { grab, .. }, PaneEvent::Move(pointer)) => Pane::Dragging {
                at: pointer - grab,
                grab,
            },
            (Pane::Dragging { at, .. }, PaneEvent::Release) => Pane::Resting { at },
            (Pane::Resting { .. }, PaneEvent::Move(_) | PaneEvent::Release)
            | (Pane::Dragging { .. }, PaneEvent::Press(_)) => self,
        }
    }
}

/// "What's in the box", Glass: a glass pane dragged (mouse or touch, which GPUI turns into mouse events) over stripes
/// sliding behind it. The stripes animate every frame while the island shows.
fn home_glass(window: &mut Window, cx: &mut App) -> AnyElement {
    use parallax::gpui::{Animation, AnimationExt as _, BackdropMaterial, MouseButton, point};
    use std::time::Duration;
    let pane = window.use_keyed_state("home-glass-pane", cx, |_, _| Pane::Resting {
        at: point(px(150.), px(110.)),
    });
    let at = pane.read(cx).at();
    let send = move |event: PaneEvent, cx: &mut App| {
        pane.update(cx, |pane, cx| {
            *pane = pane.next(event);
            cx.notify();
        })
    };
    let (press, moved, released, released_out) = (send.clone(), send.clone(), send.clone(), send);
    let band = div()
        .absolute()
        .top_0()
        .bottom_0()
        .flex()
        .children(
            STRIPES
                .iter()
                .cycle()
                .take(STRIPES.len() * STRIPE_COPIES)
                .map(|color| div().w(px(STRIPE_WIDTH)).h_full().bg(rgb(*color))),
        )
        .with_animation(
            "home-glass-band",
            Animation::new(Duration::from_secs(6)).repeat(),
            |band, delta| band.left(px(-STRIPE_WIDTH * STRIPES.len() as f32 * delta)),
        );
    let radius = cx.theme().radius.lg;
    div()
        .id("home-glass")
        .relative()
        .size_full()
        .overflow_hidden()
        .rounded(radius)
        .child(band)
        .child(
            div()
                .absolute()
                .left(at.x)
                .top(at.y)
                .w(px(240.))
                .h(px(150.))
                .rounded(px(24.))
                .backdrop(BackdropMaterial::glass())
                .flex()
                .items_center()
                .justify_center()
                .text_color(parallax::gpui::white())
                .child("Drag me")
                .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                    press(PaneEvent::Press(event.position), cx)
                }),
        )
        .on_mouse_move(move |event, _, cx| moved(PaneEvent::Move(event.position), cx))
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            released(PaneEvent::Release, cx)
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            released_out(PaneEvent::Release, cx)
        })
        .into_any_element()
}

/// "What's in the box", Motion: flick the carousel; open the bottom sheet and fling it between its detents or closed.
/// Up to its small detent the sheet leaves the carousel usable (no scrim).
fn home_motion(window: &mut Window, cx: &mut App) -> AnyElement {
    use parallax::widgets::{Detent, Dialog, Modals, Placement};
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .child(crate::gallery::carousel(window, cx))
        .child(
            Button::new("home-motion-sheet")
                .variant(ButtonVariant::Primary)
                .child("Open the sheet")
                .on_click(|_, window, cx| {
                    let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
                        dialog
                            .sheet(Placement::Bottom)
                            .detents([Detent::Fraction(0.35), Detent::LARGE])
                            .largest_undimmed_detent(0)
                            .grabber(true)
                            .title("Fling me")
                            .child("Drag the sheet up or down and let go: it springs to a detent, or closes.")
                    });
                    if let Err(error) = opened {
                        log::error!("home motion: cannot open the sheet: {error}");
                    }
                }),
        )
        .into_any_element()
}

/// "What's in the box", Widgets: the time dial beside a button group and a floating toolbar (the gallery's).
fn home_widgets(window: &mut Window, cx: &mut App) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_8()
        .child(crate::gallery::time_dial(window, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_8()
                .child(crate::gallery::button_group(window, cx))
                .child(crate::gallery::floating_toolbar(window, cx)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Pane, PaneEvent};
    use parallax::gpui::{point, px};

    /// The glass pane's lifecycle: one row per (state, event) → next, the rejected events included.
    #[test]
    fn pane_transitions() {
        let at = point(px(100.), px(50.));
        let grab = point(px(10.), px(5.));
        let resting = Pane::Resting { at };
        let dragging = Pane::Dragging { at, grab };
        let rows = [
            (
                "press grabs",
                resting,
                PaneEvent::Press(at + grab),
                dragging,
            ),
            (
                "move without a grab is ignored",
                resting,
                PaneEvent::Move(point(px(0.), px(0.))),
                resting,
            ),
            (
                "release without a grab is ignored",
                resting,
                PaneEvent::Release,
                resting,
            ),
            (
                "move drags, keeping the grab",
                dragging,
                PaneEvent::Move(point(px(210.), px(105.))),
                Pane::Dragging {
                    at: point(px(200.), px(100.)),
                    grab,
                },
            ),
            (
                "second press is ignored",
                dragging,
                PaneEvent::Press(point(px(0.), px(0.))),
                dragging,
            ),
            (
                "release rests where it is",
                dragging,
                PaneEvent::Release,
                resting,
            ),
        ];
        for (name, state, event, next) in rows {
            assert_eq!(state.next(event), next, "{name}");
        }
    }
}
