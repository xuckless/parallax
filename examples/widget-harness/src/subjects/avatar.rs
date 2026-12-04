//! The generic avatar on the harness.

use std::sync::Arc;

use parallax::gpui::{ImageSource, RenderImage};
use parallax::widgets::containers::avatar::{self as a, AvatarMetrics, AvatarModel, AvatarTuning, ElasticAvatar};
use parallax::widgets::containers::kit::elastic_font;
use parallax::gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, ParentElement as _, Pixels, Point, Styled as _, Window, div, px};
use parallax::widgets::ActiveTheme as _;
use parallax::widgets::containers::kit::{Act, ContainerState, Motion as _, Part, Ptr, Rule};

use super::container::{self, Spec, path};
use crate::subject::{DynSubject, PartsHook, Path};

const NAME: &str = "Ada Lovelace";

pub struct Avatar;

pub fn new(_window: &mut Window, cx: &mut App) -> Box<dyn DynSubject> {
    container::boxed::<Avatar>(cx)
}

/// A portrait stand-in: a diagonal two-colour ramp, so a clip to the circle shows.
fn portrait() -> ImageSource {
    let img = image::RgbaImage::from_fn(80, 80, |x, y| {
        let t = (x + y) as f32 / 158.;
        image::Rgba([(40. + 180. * t) as u8, (90. + 60. * (1. - t)) as u8, (200. - 150. * t) as u8, 255])
    });
    let frame = image::Frame::new(img);
    ImageSource::Render(Arc::new(RenderImage::new(vec![frame])))
}

impl Spec for Avatar {
    type M = AvatarModel;
    const NAME: &'static str = "Avatar";
    const SIZE: (f32, f32) = (40., 40.);
    const SCRIPTS: &'static [(&'static str, &'static str)] = &[("picture-in", "Picture in"), ("picture-out", "Picture out")];
    const GRAPHED: (&'static str, &'static str) = ("disc", "initials");
    fn model(_cx: &App) -> AvatarModel {
        AvatarModel::new(0.)
    }
    fn element(state: &Entity<ContainerState<AvatarModel>>, hook: PartsHook, _cx: &mut App) -> AnyElement {
        ElasticAvatar::new(state, NAME).src(portrait()).on_parts(hook).into_any_element()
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
