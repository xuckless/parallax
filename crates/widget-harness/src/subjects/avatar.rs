//! The generic avatar on the harness.

use std::sync::Arc;

use parallax::gpui::{ImageSource, RenderImage};
use parallax::widgets::containers::avatar::{self as a, AvatarMetrics, AvatarModel, AvatarTuning, ElasticAvatar};
use parallax::widgets::containers::kit::elastic_font;
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule};

use parallax::widgets::containers::kit::Row;
use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

const NAME: &str = "Ada Lovelace";

pub struct Avatar;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Avatar>(cx)
}

/// A portrait stand-in drawn from flat shapes (no gradient, Avoid #19): a head and shoulders on a solid field, so the
/// clip to the circle shows at the corners.
fn portrait() -> ImageSource {
    let img = image::RgbaImage::from_fn(80, 80, |x, y| {
        let (x, y) = (x as f32 - 40., y as f32);
        let head = x * x + (y - 30.) * (y - 30.) <= 14. * 14.;
        let shoulders = (x / 34.).powi(2) + ((y - 84.) / 28.).powi(2) <= 1.;
        let c = if head || shoulders { [232, 232, 240] } else { [90, 130, 200] };
        image::Rgba([c[0], c[1], c[2], 255])
    });
    let frame = image::Frame::new(img);
    ImageSource::Render(Arc::new(RenderImage::new(vec![frame])))
}

impl Spec for Avatar {
    type M = AvatarModel;
    const NAME: &'static str = "Avatar";
    const SIZE: (f32, f32) = (40., 40.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("picture-in", "Picture in"), ("picture-out", "Picture out")];
        const ROWS: &'static [Row<AvatarModel>] = &[
        ("fade k", |m| m.tuning.fade.0, |m, v| m.tuning.fade.0 = v, 20.),
        ("fade c", |m| m.tuning.fade.1, |m, v| m.tuning.fade.1 = v, 1.),
    ];
    fn copy_tuning(from: &AvatarModel, to: &mut AvatarModel) {
        to.tuning = from.tuning;
    }
    const GRAPHED: (&'static str, &'static str) = ("disc", "initials");
    fn model(_cx: &App) -> AvatarModel {
        AvatarModel::new(0.)
    }
    fn element(state: &Entity<ContainerState<AvatarModel>>, hook: PartsHook, tuned: &AvatarModel, _cx: &mut App) -> AnyElement {
        ElasticAvatar::new(state, NAME).src(portrait()).tuning(tuned.tuning).on_parts(hook).into_any_element()
    }
    fn parts(_m: &AvatarModel, origin: Point<Pixels>, window: &Window, cx: &App) -> Vec<Part> {
        let m = cx.theme().parts.containers.avatar.metrics;
        let font = elastic_font(window, cx);
        let w = super::text_width(window, &font, &parallax::widgets::avatar::initials(NAME), m.font);
        a::avatar_parts((f32::from(origin.x), f32::from(origin.y)), window.scale_factor(), &m, w)
    }
    fn rules(cx: &App) -> (Vec<Rule>, Vec<Rule>) {
        let m = cx.theme().parts.containers.avatar.metrics;
        let d = AvatarMetrics::derive(m.base);
        (a::geometry(&m, &AvatarTuning::derive(&m)), a::geometry(&d, &AvatarTuning::derive(&d)))
    }
    fn script(name: &str, live: &AvatarModel) -> (AvatarModel, Path<Act<bool>>) {
        let mut start = AvatarModel::new(0.);
        start.tuning = live.tuning;
        let into = name == "picture-in";
        if !into {
            start.picture = true;
            start.shown.x = 1.;
        }
        (start, vec![(0.1, Act::Own(into))])
    }
}
