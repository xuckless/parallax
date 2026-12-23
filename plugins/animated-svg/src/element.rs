//! The element: lays a drawing out like an image, and keeps it moving.

use std::{collections::HashMap, sync::Arc, time::Duration};

use kurbo::{Affine, Point, Rect};
use parallax::gpui::{
    App, Bounds, Div, ElementId, IntoElement, Pixels, RenderOnce, Role, SharedString, Stateful,
    StyleRefinement, Window, canvas, div, prelude::*, px,
};
use web_time::Instant;

use crate::{
    drawing::{AnimationKey, Drawing, Playback, contain},
    paint,
};

/// Where a drawing goes in its element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// As large as fits with its shape kept, in the middle: SVG's own default.
    Contain,
    /// One user unit is `scale` pixels, and the drawing's (0, 0) is `origin` pixels from the element's corner.
    Exact { origin: (f32, f32), scale: f32 },
}

/// Which moment of a drawing shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clock {
    /// It plays from when it is first shown.
    Running,
    At(Duration),
}

/// Shows a [`Drawing`], playing its animations. As large as its view box in pixels unless it is styled.
///
/// Its animations belong to `id`: show another drawing under the same id (the next pose of a character) and the parts
/// they share go on moving where they are, while new ones start.
pub fn animated_svg(id: impl Into<ElementId>, drawing: Arc<Drawing>) -> AnimatedSvg {
    let id = id.into();
    let size = drawing.view_box().size();
    AnimatedSvg {
        base: div()
            .id(id.clone())
            .w(px(size.width as f32))
            .h(px(size.height as f32)),
        id,
        drawing,
        fit: Fit::Contain,
        clock: Clock::Running,
        label: None,
    }
}

/// See [`animated_svg`].
#[derive(IntoElement)]
pub struct AnimatedSvg {
    base: Stateful<Div>,
    id: ElementId,
    drawing: Arc<Drawing>,
    fit: Fit,
    clock: Clock,
    label: Option<SharedString>,
}

impl AnimatedSvg {
    /// Where the drawing goes in the element; [`Fit::Contain`] unless set.
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    /// Holds it as it is `time` after its start: a still picture, or a drawing the app drives (by a scroll, a slider).
    pub fn at(mut self, time: Duration) -> Self {
        self.clock = Clock::At(time);
        self
    }

    /// What a screen reader says it shows. Without one it is decoration, and not read.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl Styled for AnimatedSvg {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

/// When each animation of the drawing being shown began.
struct Timeline {
    drawing: Arc<Drawing>,
    /// In the order of the drawing's animations.
    starts: Arc<[Instant]>,
}

impl Timeline {
    fn new(drawing: Arc<Drawing>, now: Instant) -> Self {
        Self {
            starts: vec![now; drawing.animations.len()].into(),
            drawing,
        }
    }

    /// Goes on with another drawing: animations both have keep their start.
    fn follow(&mut self, drawing: &Arc<Drawing>, now: Instant) {
        if Arc::ptr_eq(&self.drawing, drawing) {
            return;
        }
        let before: HashMap<&AnimationKey, Instant> = self
            .drawing
            .animations
            .iter()
            .zip(self.starts.iter().copied())
            .collect();
        let starts = drawing
            .animations
            .iter()
            .map(|key| before.get(key).copied().unwrap_or(now))
            .collect();
        self.starts = starts;
        self.drawing = drawing.clone();
    }

    /// Whether something still moves at `now`.
    fn plays(&self, now: Instant) -> bool {
        match self.drawing.playback() {
            Playback::Still => false,
            Playback::Endless => true,
            Playback::Ends(after) => self
                .starts
                .iter()
                .any(|start| now.saturating_duration_since(*start) <= after),
        }
    }
}

fn place(fit: Fit, drawing: &Drawing, bounds: Bounds<Pixels>) -> Affine {
    let corner = Point::new(bounds.origin.x.into(), bounds.origin.y.into());
    let size = (f64::from(bounds.size.width), f64::from(bounds.size.height));
    match fit {
        Fit::Contain => contain(drawing.view_box(), Rect::from_origin_size(corner, size)),
        Fit::Exact { origin, scale } => {
            let origin = (f64::from(origin.0), f64::from(origin.1));
            Affine::translate(corner.to_vec2())
                * Affine::translate(origin)
                * Affine::scale(scale.into())
        }
    }
}

impl RenderOnce for AnimatedSvg {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            base,
            id,
            drawing,
            fit,
            clock,
            label,
        } = self;
        let now = cx.background_executor().now();
        let timeline = window.use_keyed_state(id, cx, |_, _| Timeline::new(drawing.clone(), now));
        let (starts, plays) = timeline.update(cx, |timeline, _| {
            timeline.follow(&drawing, now);
            (timeline.starts.clone(), timeline.plays(now))
        });
        let plays = plays && clock == Clock::Running;
        if plays && drawing.playback() != Playback::Endless {
            // One that ends draws its view with it, so that the last frame is the last one.
            window.request_animation_frame();
        }
        let endless = plays && drawing.playback() == Playback::Endless;
        let paint =
            move |bounds: Bounds<Pixels>, now: Instant, window: &mut Window, cx: &mut App| {
                let seconds = |animation: usize| match clock {
                    Clock::At(time) => time.as_secs_f64(),
                    Clock::Running => starts.get(animation).map_or(0., |start| {
                        now.saturating_duration_since(*start).as_secs_f64()
                    }),
                };
                let place = place(fit, &drawing, bounds);
                paint::part(&drawing.root, place, None, &seconds, window, cx);
            };
        let picture = canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| match endless {
                // GPUI paints it again before each present, without drawing the view.
                true => window
                    .paint_animation(move |now, window, cx| paint(bounds, now, window, cx), cx),
                false => paint(bounds, now, window, cx),
            },
        );
        base.child(picture.size_full())
            .when_some(label, |this, label| {
                this.role(Role::Image).aria_label(label)
            })
    }
}
