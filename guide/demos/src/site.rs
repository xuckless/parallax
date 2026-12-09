//! The homepage's islands (docs/site.md): demos the site shows that no guide page has. `site_once` runs the homepage's
//! "Write it once" sample (crate::once); `hello` runs the first homepage's sample (crate::hello).

use parallax::prelude::*;

use crate::host::Demo;

/// Site demo id → demo. Add a row per homepage island (its height is set in site/web/index.html).
pub const SITE_DEMOS: &[(&str, Demo)] = &[
    ("hello", crate::hello::island),
    ("settings_card", settings_card),
    ("home_glass", home_glass),
    ("home_motion", home_motion),
    ("home_widgets", home_widgets),
    ("generic_slider", generic_slider),
    ("generic_glass", generic_glass),
    ("site_once", crate::once::island),
    ("site_switch", crate::showcase::site_switch),
    ("site_segmented", crate::showcase::site_segmented),
    ("site_carousel", crate::showcase::site_carousel),
    ("site_notify", crate::showcase::site_notify),
    ("site_publish", crate::showcase::site_publish),
    ("site_widgets", crate::showcase::site_widgets),
    ("site_glass", crate::showcase::site_glass),
];

/// The generic slider (the elastic one), twice, labelled: drag, fling, pull past an end.
fn generic_slider(window: &mut Window, cx: &mut App) -> AnyElement {
    use parallax::widgets::{ElasticSlider, ElasticSliderState};
    let volume = window.use_keyed_state("generic-volume", cx, |_, cx| {
        ElasticSliderState::new(40., cx)
    });
    let brightness = window.use_keyed_state("generic-brightness", cx, |_, cx| {
        ElasticSliderState::new(72., cx)
    });
    let w = crate::showcase::column(window);
    div()
        .size_full()
        .flex()
        .flex_col()
        .justify_center()
        .items_center()
        .gap_8()
        .child(ElasticSlider::new(&volume).label("Volume").width(w))
        .child(ElasticSlider::new(&brightness).label("Brightness").width(w))
        .into_any_element()
}

const ESSAY: &str = "Glass bends light because light slows down inside it. The amount of slowing is the refractive index: about 1.5 for window glass, which means light crosses it at two thirds of its speed in air. A ray that meets the surface head on carries straight through. A ray that meets it at an angle turns towards the perpendicular going in and away from it coming out. A lens is a surface whose angle changes steadily from the middle to the rim, so rays further from the centre turn more, and they all lean towards one point. Hold the lens closer to the page than that point and the page looks larger. Hold it further away and the page flips upside down. Blue light slows a little more than red, so each colour bends by a slightly different amount, and a bright edge seen through the rim of a lens splits into a faint fringe. ";

/// The owner's glass, web-sized (the widget harness's Glass page, examples/widget-harness/src/glass_page.rs, has the
/// derivations): a magnifying lens over a typeset page and a clean, bezel-free pane. Both drag.
fn generic_glass(window: &mut Window, cx: &mut App) -> AnyElement {
    use parallax::gpui::{BackdropMaterial, MouseButton, hsla, point};
    const W: f32 = 760.;
    const H: f32 = 440.;
    // The owner's pane() defaults; the lens and the clean pane set what they change.
    let pane = || {
        let mut m = BackdropMaterial::glass();
        (
            m.bezel,
            m.curve,
            m.depth,
            m.soft,
            m.ior,
            m.dispersion,
            m.gap,
        ) = (20., 1.06, 14., 0., 1.5, 0.015, 0.);
        (
            m.frost,
            m.milk,
            m.stain,
            m.saturation,
            m.luminosity,
            m.grain,
        ) = (0., 0., 0., 1., 0., 0.);
        (m.edge, m.shine, m.opacity, m.shadow) = (0., 1., 1., 0.22);
        m.tint = hsla(0., 0., 1., 1.);
        m
    };
    let r = (W * 0.12).clamp(62., 132.);
    let mut lens = pane();
    (
        lens.depth,
        lens.shadow,
        lens.curve,
        lens.dispersion,
        lens.bezel,
        lens.gap,
    ) = (6., 0.3, 2., 0.003, r, 2. * r);
    let mut clean = pane();
    (
        clean.bezel,
        clean.depth,
        clean.frost,
        clean.milk,
        clean.saturation,
    ) = (0., 10., 14., 0.2, 1.35);
    (clean.shine, clean.shadow, clean.dispersion) = (0.8, 0.18, 0.);
    let (cw_, ch_) = (
        680. / (std::f32::consts::GOLDEN_RATIO * std::f32::consts::GOLDEN_RATIO),
        92.,
    );
    let lens_at = window.use_keyed_state("generic-glass-lens", cx, |_, _| Pane::Resting {
        at: point(px(W * 0.55 - r), px(H * 0.52 - r)),
    });
    let clean_at = window.use_keyed_state("generic-glass-clean", cx, |_, _| Pane::Resting {
        at: point(px(40.), px(H - ch_ - 28.)),
    });
    let ink = rgb(0x1b1a17);
    let m = 20f32.max(W * 0.045);
    let big = (W * 0.062).clamp(26., 64.).round();
    let top = m + big * 1.5;
    let cols = 4;
    let gut = 22.;
    let cw = (W - m * 2. - gut * (cols as f32 - 1.)) / cols as f32;
    let column = |c: usize| {
        let x = m + c as f32 * (cw + gut);
        let photo = c == cols - 1;
        let y = if photo {
            top + cw * 1.1 + 25.
        } else {
            top + 13.
        };
        let mut col = div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(cw))
            .h(px((H - m - y).max(0.)))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_size(px(9.))
            .line_height(px(12.5))
            .text_color(ink);
        for _ in 0..6 {
            col = col.child(div().child(ESSAY));
        }
        let plate = photo.then(|| {
            div()
                .absolute()
                .left(px(x))
                .top(px(top + 12.))
                .w(px(cw))
                .h(px(cw * 1.1))
                .bg(rgb(0xb9b2a4))
        });
        [Some(col), plate]
    };
    let ruler = parallax::gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (mut i, mut x) = (0, m);
            while x <= W - m {
                let len = if i % 10 == 0 {
                    18.
                } else if i % 5 == 0 {
                    12.
                } else {
                    7.
                };
                window.paint_quad(parallax::gpui::fill(
                    parallax::gpui::Bounds::new(
                        bounds.origin + point(px(x), px(top - 14.)),
                        parallax::gpui::size(px(1.), px(len)),
                    ),
                    ink,
                ));
                i += 1;
                x += 8.;
            }
        },
    )
    .absolute()
    .size_full();
    let drag = |state: Entity<Pane>,
                id: &'static str,
                w: f32,
                h: f32,
                radius: f32,
                material: BackdropMaterial| {
        let at = state.read(cx).at();
        div()
            .id(id)
            .absolute()
            .left(at.x)
            .top(at.y)
            .w(px(w))
            .h(px(h))
            .rounded(px(radius))
            .backdrop(material)
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                state.update(cx, |pane, cx| {
                    *pane = pane.next(PaneEvent::Press(event.position));
                    cx.notify();
                })
            })
    };
    let all = [lens_at.clone(), clean_at.clone()];
    let (moved, released) = (all.clone(), all);
    div()
        .id("generic-glass")
        .relative()
        .w(px(W))
        .h(px(H))
        .overflow_hidden()
        .rounded(cx.theme().radius.lg)
        .bg(rgb(0xece6d8))
        .child(
            div()
                .absolute()
                .left(px(m))
                .top(px(m - big * 0.2))
                .text_size(px(big))
                .line_height(px(big * 1.2))
                .font_weight(parallax::gpui::FontWeight::SEMIBOLD)
                .text_color(ink)
                .child("On looking closely"),
        )
        .child(ruler)
        .children((0..cols).flat_map(column).flatten())
        .child(drag(
            clean_at,
            "generic-glass-clean",
            cw_,
            ch_,
            ch_ / 2.,
            clean,
        ))
        .child(drag(lens_at, "generic-glass-lens", 2. * r, 2. * r, r, lens))
        .on_mouse_move(move |event, _, cx| {
            for pane in &moved {
                pane.update(cx, |pane, cx| {
                    *pane = pane.next(PaneEvent::Move(event.position));
                    cx.notify();
                })
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            for pane in &released {
                pane.update(cx, |pane, cx| {
                    *pane = pane.next(PaneEvent::Release);
                    cx.notify();
                })
            }
        })
        .into_any_element()
}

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
