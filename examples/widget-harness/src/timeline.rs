//! Recorded motion: the inputs a widget got, replayed through its pure model at any time, and the alignment report
//! over every quarter frame.

use std::rc::Rc;

use parallax::widgets::slider::elastic::{
    ElasticModel, GEOMETRY, Input, Part, Timed, applies, measure, tolerance,
};

/// One recorded interaction: the model when recording began, every input after it, and the frames painted.
#[derive(Clone, Debug)]
pub struct Recording {
    pub name: String,
    pub start: ElasticModel,
    pub inputs: Vec<Timed>,
    /// Paint times, seconds on the slider's clock.
    pub frames: Vec<f64>,
    pub end: f64,
    /// The model at every quarter frame, with the next input after it ([`Recording::cache`]): seeking reads the
    /// nearest one and steps at most a quarter frame, so playback costs the same at frame 10 or 10,000.
    pub cached: Vec<(f64, ElasticModel, usize)>,
}

impl Recording {
    /// The display frame period: the median gap between painted frames (1/60 s with too few).
    pub fn period(&self) -> f64 {
        let mut gaps: Vec<f64> = self
            .frames
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|g| *g > 0.0005)
            .collect();
        if gaps.len() < 3 {
            return 1. / 60.;
        }
        gaps.sort_by(f64::total_cmp);
        gaps[gaps.len() / 2]
    }

    pub fn t0(&self) -> f64 {
        self.start.time
    }

    /// Frame number (fractional) of time `t`.
    pub fn frame_of(&self, t: f64) -> f64 {
        (t - self.t0()) / self.period()
    }

    pub fn time_of(&self, frame: f64) -> f64 {
        self.t0() + frame * self.period()
    }

    pub fn frame_count(&self) -> f64 {
        self.frame_of(self.end).ceil()
    }

    /// Simulates once and keeps the model at every quarter frame.
    pub fn cache(&mut self) {
        let times = self.quarter_times();
        let mut model = self.start.clone();
        let mut next = 0;
        self.cached = times
            .iter()
            .map(|&t| {
                while next < self.inputs.len() && self.inputs[next].t <= t {
                    model.apply(self.inputs[next]);
                    next += 1;
                }
                model.advance_to(t);
                (t, model.clone(), next)
            })
            .collect();
    }

    /// The model at `t`: from the cached quarter frame at or before it, stepped the rest of the way.
    pub fn model_at(&self, t: f64) -> ElasticModel {
        let at = self.cached.partition_point(|(ct, ..)| *ct <= t);
        let (mut model, mut next) = match at.checked_sub(1).and_then(|i| self.cached.get(i)) {
            Some((_, model, next)) => (model.clone(), *next),
            None => (self.start.clone(), 0),
        };
        while next < self.inputs.len() && self.inputs[next].t <= t {
            model.apply(self.inputs[next]);
            next += 1;
        }
        model.advance_to(t);
        model
    }

    /// Every model at `times`.
    pub fn models_at(&self, times: &[f64]) -> Vec<ElasticModel> {
        times.iter().map(|&t| self.model_at(t)).collect()
    }

    /// Quarter-frame sample times over the whole recording.
    pub fn quarter_times(&self) -> Vec<f64> {
        let quarters = (self.frame_count() * 4.) as usize;
        (0..=quarters)
            .map(|q| self.time_of(q as f64 / 4.))
            .collect()
    }
}

/// A scripted pointer path: (seconds from start, input). Ends are rubber-banded past by `over` px.
pub fn script(name: &str, width: f32) -> Vec<(f64, Input)> {
    let w = width;
    // Moves at 120 Hz between waypoints (seconds, px), linear.
    let path = |points: &[(f64, f32)]| -> Vec<(f64, Input)> {
        let mut out = vec![(points[0].0, Input::Press(points[0].1))];
        for pair in points.windows(2) {
            let ((t0, x0), (t1, x1)) = (pair[0], pair[1]);
            let steps = ((t1 - t0) * 120.).round().max(1.) as usize;
            for i in 1..=steps {
                let k = i as f64 / steps as f64;
                out.push((t0 + (t1 - t0) * k, Input::Move(x0 + (x1 - x0) * k as f32)));
            }
        }
        out
    };
    // Script name → pointer path and when it lets go. Add a row for another motion.
    let (mut inputs, release) = match name {
        "drag" => (
            path(&[(0.1, w * 0.4), (0.9, w * 0.7), (1.2, w * 0.7)]),
            1.25,
        ),
        "fling" => (
            path(&[(0.1, w * 0.2), (0.2, w * 0.22), (0.3, w * 0.9)]),
            0.3,
        ),
        "band" => (
            path(&[(0.1, w * 0.8), (0.5, w + 90.), (0.7, w + 90.)]),
            0.75,
        ),
        "band-left" => (path(&[(0.1, w * 0.2), (0.5, -90.), (0.7, -90.)]), 0.75),
        _ => (Vec::new(), 0.),
    };
    inputs.push((release, Input::Release));
    inputs
}

/// The scripted motions the report runs. Add a name to `script` and here.
pub const SCRIPTS: [&str; 4] = ["drag", "fling", "band", "band-left"];

/// A recording of `name` from a model at rest, at 60 Hz frames, settled for 1.2 s after release.
pub fn scripted(name: &str, start: &ElasticModel) -> Recording {
    let t0 = start.time;
    let inputs: Vec<Timed> = script(name, start.width)
        .into_iter()
        .map(|(t, input)| Timed { t: t0 + t, input })
        .collect();
    let end = inputs.last().map_or(t0, |i| i.t) + 1.2;
    let frames = (0..=((end - t0) * 60.) as usize)
        .map(|f| t0 + f as f64 / 60.)
        .collect();
    Recording {
        name: name.into(),
        start: start.clone(),
        inputs,
        frames,
        end,
        cached: Vec::new(),
    }
}

/// One alignment problem at one time.
#[derive(Clone, Debug)]
pub struct Issue {
    pub t: f64,
    pub frame: f64,
    pub text: String,
}

fn centre(b: &parallax::gpui::Bounds<f32>) -> (f32, f32) {
    (
        b.origin.x + b.size.width / 2.,
        b.origin.y + b.size.height / 2.,
    )
}

/// The slider's alignment rules on one set of drawn parts (device px). Returns what breaks them.
/// Every measured row of the slider's geometry table that holds now but does not measure its derived value.
pub fn derived(parts: &[Part], model: &ElasticModel, scale: f32) -> Vec<String> {
    GEOMETRY
        .iter()
        .filter(|rule| applies(rule, model))
        .filter_map(|rule| {
            let got = measure(rule, parts, scale)?;
            ((got - rule.value).abs() > tolerance(rule)).then(|| {
                format!(
                    "{}: {} = {got:.2}, derived {:.2} ({})",
                    rule.part, rule.name, rule.value, rule.formula
                )
            })
        })
        .collect()
}

pub fn check(parts: &[Part]) -> Vec<String> {
    let mut out = Vec::new();
    let find = |name: &str| parts.iter().find(|p| p.name == name && p.opacity > 0.);
    const EPS: f32 = 1e-3;
    for part in parts.iter().filter(|p| p.opacity > 0.) {
        let b = &part.bounds;
        let edges = [
            b.origin.x,
            b.origin.y,
            b.origin.x + b.size.width,
            b.origin.y + b.size.height,
        ];
        if let Some(e) = edges.iter().find(|e| (*e - e.round()).abs() > EPS) {
            out.push(format!("{} off the pixel grid: edge at {e:.3}", part.name));
        }
    }
    // (part, part it shares a horizontal centre line with). Add a row for a new part on the track.
    let same_y = [
        ("fill", "rail"),
        ("thumb", "rail"),
        ("bubble-text", "bubble"),
        ("value", "label"),
    ];
    for (a, b) in same_y {
        if let (Some(pa), Some(pb)) = (find(a), find(b)) {
            let d = centre(&pa.bounds).1 - centre(&pb.bounds).1;
            if d.abs() > EPS {
                out.push(format!("{a} off-centre against {b} by {d:+.2} px (y)"));
            }
        }
    }
    if let (Some(thumb), Some(rail), Some(fill)) = (find("thumb"), find("rail"), find("fill")) {
        let (t, r, f) = (&thumb.bounds, &rail.bounds, &fill.bounds);
        let fill_end = f.origin.x + f.size.width;
        let d = centre(t).0 - fill_end;
        if d.abs() > EPS {
            out.push(format!("thumb off the fill's end by {d:+.2} px (x)"));
        }
        // Gaps (owner, 2026-12-04: "no gaps between the left side and the knob"): the fill starts at the track's
        // edge and reaches under the knob, and the track reaches the knob's outer edges.
        let start_gap = f.origin.x - r.origin.x;
        if start_gap > EPS {
            out.push(format!(
                "gap between track edge and fill start: {start_gap:.2} px"
            ));
        }
        let knob_gap = t.origin.x - fill_end;
        if knob_gap > EPS {
            out.push(format!("gap between fill end and knob: {knob_gap:.2} px"));
        }
        let left_gap = r.origin.x - t.origin.x;
        if left_gap > EPS {
            out.push(format!(
                "thumb past the track's left edge by {left_gap:.2} px"
            ));
        }
        let right_gap = (t.origin.x + t.size.width) - (r.origin.x + r.size.width);
        if right_gap > EPS {
            out.push(format!(
                "thumb past the track's right edge by {right_gap:.2} px"
            ));
        }
    }
    if let (Some(text), Some(bubble)) = (find("bubble-text"), find("bubble")) {
        let d = centre(&text.bounds).0 - centre(&bubble.bounds).0;
        if d.abs() > 0.5 {
            out.push(format!("bubble text off-centre by {d:+.2} px (x)"));
        }
    }
    out
}

/// The report over a whole recording: every quarter frame where a rule breaks.
pub fn report(
    rec: &Recording,
    scale: f32,
    parts_of: &dyn Fn(&ElasticModel) -> Vec<Part>,
) -> Rc<Report> {
    let issues = rec
        .cached
        .iter()
        .flat_map(|(t, model, _)| {
            let t = *t;
            let parts = parts_of(model);
            let mut found = check(&parts);
            found.extend(derived(&parts, model, scale));
            found.into_iter().map(move |text| Issue {
                t,
                frame: rec.frame_of(t),
                text,
            })
        })
        .collect();
    Rc::new(Report {
        name: rec.name.clone(),
        samples: rec.cached.len(),
        issues,
    })
}

#[derive(Debug, Default)]
pub struct Report {
    pub name: String,
    pub samples: usize,
    pub issues: Vec<Issue>,
}

impl Report {
    pub fn summary(&self) -> String {
        if self.issues.is_empty() {
            format!(
                "{}: EMPTY, 0 issues over {} quarter frames",
                self.name, self.samples
            )
        } else {
            format!(
                "{}: {} issues over {} quarter frames",
                self.name,
                self.issues.len(),
                self.samples
            )
        }
    }
}
