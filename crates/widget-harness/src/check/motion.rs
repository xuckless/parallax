//! How a widget moves: every script of its harness subject read from the model's own parts, every real input read from
//! what the frames drew, both at 240 steps a second on the virtual clock, and the rules over their curves.

use std::rc::Rc;

use image::RgbaImage;
use parallax::gpui::MaterialTier;
use parallax::widgets::slider::elastic::Part;

use super::plates::{Ask, Move, Plate, Trait};
use super::record::{Drawn, Frame, Kind, Rect};
use super::rules::{Finding, find};
use super::stage::{Lab, Look, Stage};
use crate::subject::{Act, Model};
use crate::timeline;

/// Samples a second; every fourth is a display's frame.
const RATE: f64 = 240.;
/// Pictures are taken at a display's frames.
pub const FPS: f64 = 60.;
/// How long a motion may run on after its last input.
const TAIL: f64 = 1.;

/// x, y, width, height, radius (logical px) and opacity.
pub type Values = [f32; 6];
pub const CHANNELS: [&str; 6] = ["x", "y", "width", "height", "radius", "opacity"];
const OPACITY: usize = 5;

/// One thing followed through a motion.
#[derive(Clone, Debug)]
pub struct Track {
    pub name: String,
    kind: Option<Kind>,
    /// Glass may bounce.
    glass: bool,
    /// Only an edge: a focus ring, which may come at once.
    outline: bool,
    /// One of several parts of a name (days, rows), or a name that moves to another of them (`day-selected`): the
    /// name is not the thing, so its curve says nothing.
    alike: bool,
    colour: [f32; 3],
    /// Its value at each sample; None while it is not there.
    pub values: Vec<Option<Values>>,
}

/// One motion, sampled.
pub struct Run {
    pub name: String,
    pub tracks: Vec<Track>,
    /// When each input came, seconds.
    pub inputs: Vec<f64>,
    /// A pointer holds something: it moves as the hand does.
    held: bool,
    pub end: f64,
    pub pictures: Vec<Rc<RgbaImage>>,
    /// The lowest material tier any of its pictures was drawn at.
    pub tier: MaterialTier,
    /// The subject's own alignment rules, broken: (rule, text, times seen).
    pub geometry: Vec<(&'static str, String, usize)>,
}

fn at(sample: usize) -> f64 {
    sample as f64 / RATE
}

/// Every motion of `plate`: its subject's scripts, then its real inputs.
/// Each goes to `each` as it is made, so the pictures of one at a time are held.
pub fn runs(
    lab: &Lab,
    plate: &Plate,
    look: Look,
    mut each: impl FnMut(Run) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    if let Some(mut stage) = alone(lab, plate, look)? {
        let scripts = stage.subject.as_ref().map_or(&[][..], |s| s.scripts());
        for (name, _) in scripts {
            if let Some(run) = scripted(&mut stage, name, true)? {
                each(run)?;
            }
        }
    }
    for motion in plate.moves {
        let mut stage = lab.open(plate, Ask::default(), look)?;
        each(driven(&mut stage, plate.room, motion, true)?)?;
    }
    Ok(())
}

/// Adds a picture; one like the last is the last again.
fn keep(pictures: &mut Vec<Rc<RgbaImage>>, picture: RgbaImage) {
    let same = pictures.last().filter(|last| ***last == picture).cloned();
    pictures.push(same.unwrap_or_else(|| Rc::new(picture)));
}

/// Scripts in which a pointer drags: what follows it jumps as it does.
const HELD: [&str; 12] = [
    "drag", "fling", "flick", "band", "scroll", "swipe", "pull", "collapse", "expand", "sweep",
    "track", "resize",
];

/// Whether a pointer drags in script `name`: many inputs close together are a hand moving, whatever it is called.
fn held(name: &str, path: &[(f64, Act)]) -> bool {
    let close = path.windows(2).filter(|w| w[1].0 - w[0].0 < 0.03).count();
    close > 3 || HELD.iter().any(|h| name.contains(h))
}

/// The harness subject of `plate` in a window of its own.
fn alone(lab: &Lab, plate: &Plate, look: Look) -> anyhow::Result<Option<Stage>> {
    let Some(new) = plate.scripts else {
        return Ok(None);
    };
    let alone = Plate {
        make: super::plates::Make::Subject(new),
        width: None,
        room: (plate.room.0.max(560.), plate.room.1.max(460.)),
        states: &[],
        ..*plate
    };
    lab.open(&alone, Ask::default(), look).map(Some)
}

/// Every script against the geometry table alone, no pictures: for the sizes the motions are not recorded at.
pub fn aligned(lab: &Lab, plate: &Plate, look: Look) -> anyhow::Result<Vec<Finding>> {
    let mut out = Vec::new();
    let Some(mut stage) = alone(lab, plate, look)? else {
        return Ok(out);
    };
    let scripts = stage.subject.as_ref().map_or(&[][..], |s| s.scripts());
    for (name, _) in scripts {
        if let Some(replay) = replay(&mut stage, name)? {
            out.extend(broken(&replay.geometry, name, look));
        }
    }
    Ok(out)
}

/// The subject's own rules that a script broke.
pub fn broken(geometry: &[(&'static str, String, usize)], state: &str, look: Look) -> Vec<Finding> {
    let finding = |(rule, text, times): &(&'static str, String, usize)| Finding {
        rule: find(rule),
        state: state.to_string(),
        look: look.name(),
        what: format!("{text} ({times} samples)"),
        got: *times as f32,
        limit: 0.,
    };
    geometry.iter().map(finding).collect()
}

/// A script played on the model alone.
struct Replay {
    rec: timeline::Recording,
    held: bool,
    models: Vec<Model>,
    rows: Vec<Vec<Part>>,
    /// The subject's own alignment rules, broken: (rule, text, times seen).
    geometry: Vec<(&'static str, String, usize)>,
}

fn replay(stage: &mut Stage, name: &str) -> anyhow::Result<Option<Replay>> {
    let Some(subject) = stage.subject.clone() else {
        return Ok(None);
    };
    let live = stage.read(|_, cx| subject.live(cx))?;
    let Some((start, path)) = subject.script(name, &live) else {
        return Ok(None);
    };
    if path.is_empty() {
        return Ok(None);
    }
    // Many inputs close together are a hand moving, whatever the script is called.
    let held = held(name, &path);
    let mut rec = timeline::scripted(name, start, path);
    rec.cache();
    let origin = stage.origin();
    let scale = stage.look.scale;
    let models: Vec<Model> = rec.cached.iter().map(|(_, m, _)| m.clone()).collect();
    let (rows, geometry) = stage.read(|window, cx| {
        // As set: a feel tuned away from its derived value is the tuner's choice, as in the harness.
        let (set, _) = subject.rules(cx);
        let mut geometry: Vec<(&'static str, String, usize)> = Vec::new();
        let mut note = |rule, text: String| {
            // The numbers differ from sample to sample; the sentence is the fault.
            let key = |t: &str| -> String { t.chars().filter(|c| c.is_alphabetic()).collect() };
            match geometry
                .iter_mut()
                .find(|(r, t, _)| *r == rule && key(t) == key(&text))
            {
                Some((_, _, n)) => *n += 1,
                None => geometry.push((rule, text, 1)),
            }
        };
        let rows: Vec<Vec<Part>> = models
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let parts = subject.parts(m, origin, window, cx);
                if i % 4 == 0 {
                    for text in timeline::derived(&set, &parts, m, scale) {
                        note("geometry.table", text);
                    }
                    for text in timeline::check(&parts) {
                        note("geometry.names", text);
                    }
                    for text in subject.checks(&parts) {
                        note("geometry.checks", text);
                    }
                }
                parts
            })
            .collect();
        (rows, geometry)
    })?;
    Ok(Some(Replay {
        rec,
        held,
        models,
        rows,
        geometry,
    }))
}

fn scripted(stage: &mut Stage, name: &str, filmed: bool) -> anyhow::Result<Option<Run>> {
    let Some(Replay {
        rec,
        held,
        models,
        rows,
        geometry,
    }) = replay(stage, name)?
    else {
        return Ok(None);
    };
    let (t0, scale) = (rec.t0(), stage.look.scale);
    let mut tracks: Vec<Track> = Vec::new();
    let n = rows.len();
    for (i, parts) in rows.iter().enumerate() {
        for (nth, part) in parts.iter().enumerate() {
            // The second part of a name is that name's second thing.
            let same = parts[..nth].iter().filter(|p| p.name == part.name).count();
            let name = match same {
                0 => part.name.to_string(),
                _ => format!("{} {}", part.name, same + 1),
            };
            let b = part.bounds;
            let track = match tracks.iter_mut().position(|t| t.name == name) {
                Some(at) => &mut tracks[at],
                None => {
                    tracks.push(Track {
                        name,
                        kind: None,
                        glass: false,
                        outline: part.name.contains("ring"),
                        alike: part.name.ends_with("-selected"),
                        colour: [0.; 3],
                        values: vec![None; n],
                    });
                    let last = tracks.len() - 1;
                    &mut tracks[last]
                }
            };
            track.values[i] = (part.opacity > 0.004).then(|| {
                [
                    b.origin.x / scale,
                    b.origin.y / scale,
                    b.size.width / scale,
                    b.size.height / scale,
                    0.,
                    part.opacity,
                ]
            });
        }
    }
    let firsts: Vec<String> = (tracks.iter())
        .filter_map(|t| t.name.strip_suffix(" 2").map(String::from))
        .collect();
    for track in &mut tracks {
        let of_many = |f: &String| {
            track
                .name
                .strip_prefix(f.as_str())
                .is_some_and(|r| r.is_empty() || r.starts_with(' '))
        };
        track.alike |= firsts.iter().any(of_many);
    }
    let mut pictures = Vec::new();
    let mut tier = MaterialTier::Full;
    for m in models.iter().step_by(4).filter(|_| filmed) {
        stage.show(m)?;
        let (picture, drawn) = stage.picture()?;
        tier = lower(tier, drawn);
        keep(&mut pictures, picture);
    }
    Ok(Some(Run {
        name: name.to_string(),
        tracks,
        inputs: rec.inputs.iter().map(|i| i.t - t0).collect(),
        held,
        end: rec.end - t0,
        pictures,
        tier,
        geometry,
    }))
}

pub fn lower(a: MaterialTier, b: MaterialTier) -> MaterialTier {
    if (b as u8) < a as u8 { b } else { a }
}

fn driven(stage: &mut Stage, room: (f32, f32), motion: &Move, filmed: bool) -> anyhow::Result<Run> {
    stage.settle(0.5);
    let last = motion.steps.last().map_or(0., |s| s.0);
    let end = last + TAIL;
    let n = (end * RATE) as usize;
    let mut follow = Follow::default();
    let mut next = 0;
    let mut shown = 0;
    let mut pictures = Vec::new();
    let mut tier = MaterialTier::Full;
    for i in 0..n {
        while next < motion.steps.len() && motion.steps[next].0 <= at(i) + 1e-9 {
            stage.act(motion.steps[next].1);
            next += 1;
        }
        // The input and the frame it asked for are drawn at this sample's own time.
        stage.step(0.);
        follow.add(&stage.frame(), room, stage.look.scale, i);
        if filmed && i % 4 == 0 {
            let last = pictures
                .last()
                .filter(|_| stage.presented() == shown)
                .cloned();
            if let Some(last) = last {
                pictures.push(last);
            } else {
                shown = stage.presented();
                let (picture, drawn) = stage.picture()?;
                tier = lower(tier, drawn);
                keep(&mut pictures, picture);
            }
        }
        stage.step(1. / RATE);
    }
    let mut tracks = follow.tracks;
    for track in &mut tracks {
        track.values.resize(n, None);
        // Glass shows as much as it does to the page, against the most it ever does.
        if track.glass {
            let most = (track.values.iter().flatten()).fold(0f32, |a, v| a.max(v[OPACITY]));
            for v in track.values.iter_mut().flatten() {
                v[OPACITY] = if most > 0. { v[OPACITY] / most } else { 1. };
            }
        }
    }
    Ok(Run {
        name: format!("{} (input)", motion.name),
        tracks,
        inputs: motion.steps.iter().map(|s| s.0).collect(),
        held: false,
        end,
        pictures,
        tier,
        geometry: Vec::new(),
    })
}

/// Tells which thing of a frame is which of the last one.
#[derive(Default)]
struct Follow {
    tracks: Vec<Track>,
}

/// Logical px (over the four edges) a thing may move in 1/240 s and still be itself.
const SAME: f32 = 160.;

impl Follow {
    fn add(&mut self, frame: &Frame, room: (f32, f32), scale: f32, sample: usize) {
        let page = (room.0 * scale, room.1 * scale);
        let things: Vec<&Drawn> = frame
            .items
            .iter()
            .filter(|i| matches!(i.kind, Kind::Quad | Kind::Glass | Kind::Path))
            // Half a pixel at the window's edge is not in sight yet, and may still take its size.
            .filter(|i| {
                i.seen()
                    .is_some_and(|r| r.w.min(r.h) >= (i.rect.w.min(i.rect.h)).min(2. * scale))
            })
            .filter(|i| i.rect.w < page.0 * 0.98 || i.rect.h < page.1 * 0.98)
            .collect();
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for (t, track) in self.tracks.iter().enumerate() {
            let Some(Some(last)) = track.values.last() else {
                continue;
            };
            if track.values.len() != sample {
                continue;
            }
            for (i, thing) in things.iter().enumerate() {
                if track.kind != Some(thing.kind) {
                    continue;
                }
                let r = Rect {
                    x: last[0] * scale,
                    y: last[1] * scale,
                    w: last[2] * scale,
                    h: last[3] * scale,
                };
                let hue = colour(thing);
                let shade: f32 = (0..3).map(|c| (hue[c] - track.colour[c]).abs()).sum();
                // One that keeps its size and colour is itself wherever it went: that is a jump, not two pops.
                let twin = shade < 0.02
                    && (r.w - thing.rect.w).abs() < scale
                    && (r.h - thing.rect.h).abs() < scale;
                let far = r.away(&thing.rect) / scale;
                pairs.push((
                    if twin { far.min(SAME * 0.9) } else { far } + shade * 40.,
                    t,
                    i,
                ));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut had, mut taken) = (vec![false; self.tracks.len()], vec![false; things.len()]);
        for (cost, t, i) in pairs {
            if had[t] || taken[i] || cost > SAME {
                continue;
            }
            (had[t], taken[i]) = (true, true);
            self.tracks[t].values.push(Some(values(things[i], scale)));
            self.tracks[t].colour = colour(things[i]);
        }
        for (track, had) in self.tracks.iter_mut().zip(had) {
            if !had {
                track.values.push(None);
            }
        }
        for (i, thing) in things.iter().enumerate().filter(|(i, _)| !taken[*i]) {
            let _ = i;
            let mut values_so_far = vec![None; sample];
            values_so_far.push(Some(values(thing, scale)));
            self.tracks.push(Track {
                name: format!(
                    "{} {:.0}x{:.0}",
                    format!("{:?}", thing.kind).to_lowercase(),
                    thing.rect.w / scale,
                    thing.rect.h / scale
                ),
                kind: Some(thing.kind),
                glass: thing.kind == Kind::Glass,
                outline: thing.kind == Kind::Quad && thing.fill.is_none_or(|f| f.a < 0.01),
                alike: false,
                colour: colour(thing),
                values: values_so_far,
            });
        }
    }
}

fn colour(d: &Drawn) -> [f32; 3] {
    let c = match (d.fill, d.border) {
        (Some(f), _) if f.a > 0.01 => Some(f),
        (_, border) => border,
    };
    c.map_or([0.5; 3], |c| [c.r, c.g, c.b])
}

fn values(d: &Drawn, scale: f32) -> Values {
    [
        d.rect.x / scale,
        d.rect.y / scale,
        d.rect.w / scale,
        d.rect.h / scale,
        d.radii[0].min(d.rect.w.min(d.rect.h) / 2.) / scale,
        match d.kind {
            Kind::Glass => d.alpha() * d.strength,
            _ => d.alpha(),
        },
    ]
}

/// A stretch of samples in which a track is there without a break.
fn spans(track: &Track) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut from = None;
    for (i, v) in track.values.iter().chain([&None]).enumerate() {
        match (v.is_some(), from) {
            (true, None) => from = Some(i),
            (false, Some(start)) => {
                out.push(start..i);
                from = None;
            }
            _ => {}
        }
    }
    out
}

/// The widest caret, px.
const CARET: f32 = 2.5;

/// How much of a channel counts as a change: px, or opacity.
fn grain(channel: usize) -> f32 {
    if channel == OPACITY { 0.03 } else { 0.6 }
}

/// The last sample in `span` at which anything about the track still changed.
fn still_from(track: &Track, span: std::ops::Range<usize>) -> usize {
    let Some(Some(end)) = track.values.get(span.end.saturating_sub(1)) else {
        return span.start;
    };
    span.clone()
        .rev()
        .find(|i| {
            track.values[*i].is_some_and(|v| (0..6).any(|c| (v[c] - end[c]).abs() > grain(c)))
        })
        .map_or(span.start, |i| i + 1)
}

/// The largest thing that is a sign's shape (a button, a thumb), and the largest sign, logical px.
const SHAPE: f32 = 64.;
const SIGN: f32 = 40.;

/// How far what has a centre leaves it on the way, device px: a shape that grows or shrinks round its own middle, and a
/// sign that begins and ends on the middle of the shape round it. Across and down each by itself. An icon is all the
/// paths in its shape; a line drawn along itself has no middle until it is there.
pub fn drifts(run: &Run, plate: &Plate, look: Look) -> Vec<Finding> {
    let limit = find("motion.centre").limit;
    if run.held || plate.is(Trait::Loops) {
        return Vec::new();
    }
    type Span = std::ops::Range<usize>;
    let near = |a: f32, b: f32| (a - b).abs() * look.scale <= limit + 0.01;
    let centre = |v: &Values, a: usize| v[a] + v[a + 2] / 2.;
    let marks = run.inputs.iter().map(|t| (t * RATE).round() as usize);
    let marks: Vec<usize> = marks.collect();
    let ends = |span: &Span| {
        let mut cuts = vec![span.start, span.end];
        cuts.extend(marks.iter().filter(|m| span.contains(m)));
        cuts.sort_unstable();
        cuts.windows(2).map(|w| w[0]..w[1]).collect::<Vec<_>>()
    };
    let mut worst: Vec<(f32, String)> = Vec::new();
    // The furthest `off` of a span, logical px.
    let mut note = |span: &Span, off: &dyn Fn(usize) -> Option<f32>, who: String| {
        let far = (span.clone()).filter_map(|i| Some((off(i)? * look.scale, i)));
        if let Some((got, i)) = far.max_by(|a, b| a.0.total_cmp(&b.0))
            && got > limit + 0.01
        {
            worst.push((got, format!("{who}, at {:.3} s", at(i))));
        }
    };
    let tracks = || run.tracks.iter().filter(|t| !t.alike && !t.outline);
    for track in tracks() {
        for span in spans(track).iter().flat_map(ends).filter(|s| s.len() > 3) {
            let v = |i: usize| track.values[i].unwrap_or_default();
            let (from, to) = (v(span.start), v(span.end - 1));
            for (a, axis) in ["across", "down"].into_iter().enumerate() {
                let grows = span.clone().any(|i| !near(v(i)[a + 2], to[a + 2]));
                // One edge holds: it grows from there, not from its middle.
                let stays = |e: usize| span.clone().all(|i| near(edge(&v(i), e), edge(&to, e)));
                let hangs = (stays(a) || stays(a + 2))
                    && (span.clone()).any(|i| (v(i)[a + 2] - to[a + 2]).abs() * look.scale > 2.);
                let path = track.kind == Some(Kind::Path);
                if grows && !hangs && !path && near(centre(&from, a), centre(&to, a)) {
                    let off = |i: usize| Some((centre(&v(i), a) - centre(&to, a)).abs());
                    note(
                        &span,
                        &off,
                        format!("{} leaves its middle {axis}", track.name),
                    );
                }
                // The sign on it.
                if path || to[2].max(to[3]) > SHAPE || from[2].max(from[3]) > SHAPE {
                    continue;
                }
                let on = |t: &&Track| {
                    let there = |i: usize, o: &Values| {
                        t.values.get(i).copied().flatten().is_none_or(|v| {
                            (0..2).all(|b| {
                                o[b] <= v[b] + 0.1 && o[b] + o[b + 2] >= v[b] + v[b + 2] - 0.1
                            }) && v[2] * v[3] * 1.1 < o[2] * o[3]
                        })
                    };
                    let seen = |i: usize| t.values.get(i).copied().flatten().is_some();
                    (seen(span.start) || seen(span.end - 1))
                        && there(span.start, &from)
                        && there(span.end - 1, &to)
                };
                let signs: Vec<&Track> = tracks()
                    .filter(|t| !std::ptr::eq(*t, track))
                    .filter(on)
                    .collect();
                let (icon, shapes): (Vec<&Track>, Vec<&Track>) =
                    signs.into_iter().partition(|t| t.kind == Some(Kind::Path));
                let signs = shapes.into_iter().map(|t| vec![t]);
                for sign in signs.chain([icon]).filter(|sign| !sign.is_empty()) {
                    // Its near and far edge along this axis.
                    let extent = |i: usize| {
                        (sign.iter())
                            .filter_map(|t| t.values.get(i).copied().flatten())
                            .filter(|v| v[OPACITY] > 0.1)
                            .map(|v| (v[a], v[a] + v[a + 2]))
                            .reduce(|x, y| (x.0.min(y.0), x.1.max(y.1)))
                    };
                    let off = |i: usize| {
                        let (near, far) = extent(i)?;
                        Some(((near + far) / 2. - centre(&v(i), a)).abs())
                    };
                    let small = |i: usize| extent(i).is_some_and(|(a, b)| b - a <= SIGN);
                    let sits = |i: usize| small(i) && off(i).is_some_and(|off| near(off, 0.));
                    if sits(span.start) && sits(span.end - 1) {
                        let who = format!(
                            "{} is off the middle of {} {axis}",
                            sign[0].name, track.name
                        );
                        note(&span, &off, who);
                    }
                }
            }
        }
    }
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    let finding = |(got, what)| Finding {
        rule: find("motion.centre"),
        state: run.name.clone(),
        look: look.name(),
        what,
        got,
        limit,
    };
    worst.into_iter().take(4).map(finding).collect()
}

/// [`drifts`] of every motion at `look`, without pictures: for the scales the motions are not recorded at.
pub fn centred(lab: &Lab, plate: &Plate, look: Look) -> anyhow::Result<Vec<Finding>> {
    let mut out = Vec::new();
    if let Some(mut stage) = alone(lab, plate, look)? {
        let scripts = stage.subject.as_ref().map_or(&[][..], |s| s.scripts());
        for (name, _) in scripts {
            if let Some(run) = scripted(&mut stage, name, false)? {
                out.extend(drifts(&run, plate, look));
            }
        }
    }
    for motion in plate.moves {
        let mut stage = lab.open(plate, Ask::default(), look)?;
        let run = driven(&mut stage, plate.room, motion, false)?;
        out.extend(drifts(&run, plate, look));
    }
    Ok(out)
}

pub fn judge(run: &Run, plate: &Plate, look: Look) -> Vec<Finding> {
    let mut out = drifts(run, plate, look);
    let mut say = |rule: &str, got: f32, limit: f32, what: String| {
        // What lies on a panel moves with it: the panel, which comes first, tells for all.
        let when = |t: &str| t.rsplit(" at ").next().map(String::from);
        let told = |o: &Finding| {
            o.rule.name == rule && (o.got - got).abs() <= got * 0.02 && when(&o.what) == when(&what)
        };
        if rule.starts_with("motion") && out.iter().any(told) {
            return;
        }
        out.push(Finding {
            rule: find(rule),
            state: run.name.clone(),
            look: look.name(),
            what,
            got,
            limit,
        });
    };
    let loops = plate.is(Trait::Loops);
    let n = run.tracks.iter().map(|t| t.values.len()).max().unwrap_or(0);
    let marks: Vec<usize> = run
        .inputs
        .iter()
        .map(|t| (t * RATE).round() as usize)
        .collect();
    // Input → the stretch until the next one.
    let segments: Vec<(usize, std::ops::Range<usize>)> = marks
        .iter()
        .enumerate()
        .map(|(i, m)| (i, *m..marks.get(i + 1).copied().unwrap_or(n).min(n)))
        .collect();
    let mut settles = vec![0usize; segments.len()];
    // A wait before a hint is not part of its motion.
    let mut starts: Vec<usize> = segments.iter().map(|(_, s)| s.end).collect();
    let size = |t: &&Track| {
        t.values
            .iter()
            .flatten()
            .map(|v| v[2] * v[3])
            .fold(0., f32::max)
    };
    let mut tracks: Vec<&Track> = run.tracks.iter().filter(|t| !t.alike).collect();
    tracks.sort_by(|a, b| size(b).total_cmp(&size(a)));
    for track in tracks {
        for span in spans(track) {
            if !run.held && !loops {
                // The worst channel tells: a thing that jumps does so in more than one.
                let worst = (0..6)
                    .filter_map(|c| jump(track, &span, c))
                    .max_by(|a, b| (a.1 / a.2).total_cmp(&(b.1 / b.2)));
                if let Some((c, step, limit, when)) = worst {
                    let unit = if c == OPACITY { "" } else { " px" };
                    let what = format!(
                        "{}: {} moves {step:.2}{unit} at once at {:.3} s",
                        track.name,
                        CHANNELS[c],
                        at(when)
                    );
                    say("motion.jump", step, limit, what);
                }
            }
            // Coming and going.
            let (first, last) = (track.values[span.start], track.values[span.end - 1]);
            let big = |v: Values| v[2].max(v[3]) > 10. && v[2].min(v[3]) > CARET;
            // Growing out of (almost) nothing is not popping in.
            let largest = span
                .clone()
                .filter_map(|i| track.values[i])
                .fold(0f32, |a, v| a.max(v[2] * v[3]));
            let limit = find("motion.pops").limit;
            for (edge, v, word) in [(span.start, first, "appears"), (span.end, last, "goes")] {
                let Some(v) = v.filter(|v| big(*v) && v[2] * v[3] >= largest * 0.1) else {
                    continue;
                };
                let inside = edge > 1 && edge < n && !loops && !run.held && !track.outline;
                // What slides in from beside its place came from under an edge.
                // Where it goes in between counts too: one that came and went ends where it began.
                let slides = track.values[span.clone()].iter().flatten().any(|r| {
                    // One that grows moves its corner too: that is not sliding.
                    (0..2).any(|c| {
                        (r[c] - v[c]).abs() > r[c + 2] * 0.5 && (r[c + 2] - v[c + 2]).abs() < 3.
                    })
                });
                if inside
                    && !slides
                    && v[OPACITY] > limit
                    && !replaced(run, track, edge)
                    && !uncovered(run, track, edge)
                {
                    let what = format!(
                        "{} {word} at {:.2} opacity at {:.3} s",
                        track.name,
                        v[OPACITY],
                        at(edge)
                    );
                    say("motion.pops", v[OPACITY], limit, what);
                }
            }
        }
        for (nth, segment) in &segments {
            for whole in spans(track) {
                let span = whole.start.max(segment.start)..whole.end.min(segment.end);
                if span.len() < 3 {
                    continue;
                }
                // A thing that goes ends its motion when it is gone.
                let gone = span.end < segment.end;
                let done = if gone {
                    span.end
                } else {
                    still_from(track, span.clone())
                };
                let came = span.start > segment.start;
                // A caret blinks for as long as the field has the focus.
                let caret = track.values[span.start].is_some_and(|v| v[2] <= CARET);
                if (done > span.start || came) && !caret {
                    settles[*nth] = settles[*nth].max(done.max(span.start));
                    let first = track.values[span.start];
                    let moved = span
                        .clone()
                        .find(|i| came || changed(track.values[*i], first));
                    starts[*nth] = starts[*nth].min(moved.unwrap_or(span.start));
                }
                if run.held
                    || loops
                    || gone
                    || done + 8 >= span.end
                    || track.kind == Some(Kind::Path)
                {
                    continue;
                }
                // Each edge by itself: a pill that stretches to its next place moves one edge after the other, and
                // neither turns back.
                let mut past = (0f32, 0f32, "");
                let mut back = (0f32, "");
                for (e, name) in EDGES.iter().enumerate() {
                    let v = |i: usize| track.values[i].map_or(0., |v| edge(&v, e));
                    let (from, to) = (v(span.start), v(span.end - 1));
                    // Out and back again (a press) has no end to go past.
                    if (to - from).abs() < 1. {
                        continue;
                    }
                    let way = (to - from).signum();
                    let over = span.clone().map(|i| (v(i) - to) * way).fold(0., f32::max);
                    // Glass may bounce, by an eighth of its way.
                    let limit = find("motion.overshoot").limit;
                    let allowed = if track.glass {
                        limit.max((to - from).abs() * 0.125)
                    } else {
                        limit
                    };
                    if over > allowed && over > past.0 {
                        past = (over, allowed, name);
                    }
                    let wrong = span.clone().map(|i| (from - v(i)) * way).fold(0., f32::max);
                    if wrong > back.0 {
                        back = (wrong, name);
                    }
                }
                if past.0 > 0. {
                    let what = format!(
                        "{}: its {} edge goes {:.1} px past its end",
                        track.name, past.2, past.0
                    );
                    say("motion.overshoot", past.0, past.1, what);
                } else if *nth == 0 && back.0 > find("motion.turns").limit {
                    // The first input starts from rest; a later one may turn a motion round.
                    let what = format!(
                        "{}: its {} edge first goes {:.1} px the wrong way",
                        track.name, back.1, back.0
                    );
                    say("motion.turns", back.0, find("motion.turns").limit, what);
                }
            }
        }
        // The speed on each side of an input that finds something moving.
        for (_, segment) in segments.iter().skip(1) {
            if run.held || loops {
                continue;
            }
            let lost = |e: usize, count: usize| {
                let speed = |i, side| speed(track, i, e, side, count);
                let (before, after) = (speed(segment.start, -1)?, speed(segment.start, 1)?);
                let top = (0..n)
                    .step_by(4)
                    .filter_map(|i| speed(i, 1))
                    .fold(0f32, |a, s| a.max(s.abs()));
                let share = (after - before).abs() / top.max(1.);
                // Whole pixels make a slow thing's speed a guess.
                (before.abs() > 100. && (after - before).abs() > 150.)
                    .then_some((share, before, after, e))
            };
            // Nine samples blur a 120 ms spring that turns, five make a slow one's whole pixels a guess: a speed is
            // lost when both say so. A spring that keeps it reads up to 0.27, a tween begun again 0.9 and more.
            let lost = (0..4).filter_map(|e| {
                let (long, short) = (lost(e, 9)?, lost(e, 5)?);
                Some(if long.0 < short.0 { long } else { short })
            });
            if let Some((share, before, after, e)) = lost.max_by(|a, b| a.0.total_cmp(&b.0)) {
                let limit = find("motion.speed").limit;
                if share > limit {
                    let what = format!(
                        "{}: its {} edge goes from {before:.0} to {after:.0} px/s at the turn at {:.2} s",
                        track.name,
                        EDGES[e],
                        at(segment.start)
                    );
                    say("motion.speed", share, limit, what);
                }
            }
        }
    }
    let seconds: Vec<f64> = settles
        .iter()
        .zip(&starts)
        .map(|(end, start)| at(end.saturating_sub(*start)))
        .collect();
    if !loops && !run.held {
        for ((nth, segment), s) in segments.iter().zip(&seconds) {
            let limit = find("motion.settles").limit;
            // An input that the next one cuts short has no end of its own.
            if *s as f32 > limit && settles[*nth] + 4 < segment.end {
                say(
                    "motion.settles",
                    *s as f32,
                    limit,
                    format!("input {} takes {s:.2} s", nth + 1),
                );
            }
        }
    }
    // What opens on the first input and closes on the second.
    let open = run.name.starts_with("open") && seconds.len() == 2;
    // The panel itself where one comes and goes; else (it grows in place) all that moved.
    let both = match open {
        true => passage(run, marks[0], marks[1]).or(Some((seconds[0], seconds[1]))),
        false => None,
    };
    if let Some((came, went)) = both.filter(|(came, went)| *came > 0.03 && *went > 0.) {
        let share = (went / came) as f32;
        let what = format!("in {:.0} ms, out {:.0} ms", came * 1000., went * 1000.);
        // Two samples are no difference.
        let slack = (2. / RATE / came) as f32;
        if share > find("motion.exit").limit + slack {
            say("motion.exit", share, find("motion.exit").limit, what);
        } else if share < find("motion.exit.short").limit {
            say(
                "motion.exit.short",
                share,
                find("motion.exit.short").limit,
                what,
            );
        }
        if let Some(only_fades) = fades(run, marks[0]) {
            say("motion.morph", 0., find("motion.morph").limit, only_fades);
        }
    }
    out
}

/// How long the largest thing that comes at `open` and goes at `close` moves each time, seconds. A wait (a tooltip's
/// grace) is no motion; one that only vanishes took no time, which `motion.pops` tells.
fn passage(run: &Run, open: usize, close: usize) -> Option<(f64, f64)> {
    let fine = |a: &Values, b: &Values| {
        (0..6).any(|c| (a[c] - b[c]).abs() > if c == OPACITY { 0.004 } else { 0.3 })
    };
    let area = |v: &Values| v[2] * v[3];
    let (track, span) = (run.tracks.iter().filter(|t| !t.alike && !t.outline))
        .flat_map(|t| spans(t).into_iter().map(move |s| (t, s)))
        .filter(|(t, s)| {
            s.start > open && s.start < close && s.end > close && s.end < t.values.len()
        })
        .max_by(|a, b| {
            let of = |(t, _): &(&Track, _)| t.values[close].as_ref().map_or(0., area);
            of(a).total_cmp(&of(b))
        })?;
    let full = track.values[close]?;
    let differs = |i: &usize| track.values[*i].is_some_and(|v| fine(&v, &full));
    let there = (span.start..close)
        .rev()
        .find(differs)
        .map_or(span.start, |i| i + 1);
    let leaves = (close..span.end).find(differs).unwrap_or(span.end);
    Some((at(there - span.start), at(span.end - leaves)))
}

const EDGES: [&str; 4] = ["left", "top", "right", "bottom"];

fn edge(v: &Values, e: usize) -> f32 {
    match e {
        0 | 1 => v[e],
        _ => v[e - 2] + v[e],
    }
}

fn changed(a: Option<Values>, b: Option<Values>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (0..6).any(|c| (a[c] - b[c]).abs() > grain(c)),
        _ => a.is_some() != b.is_some(),
    }
}

/// The largest step of channel `c` that is one step however finely it is sampled: (channel, step, limit, sample). A
/// smooth curve's largest step shrinks to about a quarter when it is sampled four times finer.
fn jump(
    track: &Track,
    span: &std::ops::Range<usize>,
    c: usize,
) -> Option<(usize, f32, f32, usize)> {
    // A path is drawn on by growing: its box jumps with every bend.
    if c != OPACITY && track.kind == Some(Kind::Path) {
        return None;
    }
    let limit = if c == OPACITY {
        0.12
    } else {
        find("motion.jump").limit
    };
    let v = |i: usize| track.values[i].map_or(0., |v| v[c]);
    let coarse = (span.start..span.end.saturating_sub(4))
        .map(|i| (v(i + 4) - v(i)).abs())
        .fold(0., f32::max);
    let (step, when) = (span.start..span.end.saturating_sub(1))
        .map(|i| ((v(i + 1) - v(i)).abs(), i + 1))
        .fold((0f32, 0), |a, b| if b.0 > a.0 { b } else { a });
    (coarse > limit && step > coarse * 0.6).then_some((c, step, limit, when))
}

/// How fast edge `e` goes at sample `m`, px/s, by a parabola through `count` samples before (-1) or after (1) it: a
/// spring changes its speed fast, and whole pixels make any two samples a guess.
fn speed(track: &Track, m: usize, e: usize, side: isize, count: usize) -> Option<f32> {
    let (mut sy, mut sty, mut stty) = (0f64, 0f64, 0f64);
    let (mut s1, mut s2, mut s3, mut s4) = (0f64, 0f64, 0f64, 0f64);
    // A jump has no speed: it is a fault of its own.
    let (mut last, mut low, mut high, mut step) = (None, f32::MAX, f32::MIN, 0f32);
    for k in 0..count {
        let v = track
            .values
            .get(m.checked_add_signed(side * k as isize)?)
            .copied()
            .flatten()?;
        let here = edge(&v, e);
        (low, high) = (low.min(here), high.max(here));
        step = step.max(last.map_or(0., |l: f32| (l - here).abs()));
        last = Some(here);
        let (t, y) = ((side * k as isize) as f64, here as f64);
        (sy, sty, stty) = (sy + y, sty + t * y, stty + t * t * y);
        (s1, s2, s3, s4) = (s1 + t, s2 + t * t, s3 + t.powi(3), s4 + t.powi(4));
    }
    if step > 3. && step > (high - low) * 0.6 {
        return None;
    }
    // The middle row of the normal equations' solution: the slope at t = 0.
    let n = count as f64;
    let det = |m: [f64; 9]| {
        m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
            + m[2] * (m[3] * m[7] - m[4] * m[6])
    };
    let whole = det([n, s1, s2, s1, s2, s3, s2, s3, s4]);
    let slope = det([n, sy, s2, s1, sty, s3, s2, stty, s4]) / whole;
    Some((slope * RATE) as f32)
}

/// Whether `track` comes to sight or goes because a panel around it opens or closes: it is uncovered, not popped in.
fn uncovered(run: &Run, track: &Track, sample: usize) -> bool {
    let area = |v: &Values| v[2] * v[3];
    let here = sample.min(track.values.len() - 1);
    let Some(mine) = track.values[here].or_else(|| track.values[here.saturating_sub(1)]) else {
        return false;
    };
    let holds = |panel: &Values| {
        area(panel) > area(&mine) * 1.5
            && (0..2).all(|e| edge(panel, e) <= edge(&mine, e) + 1.)
            && (2..4).all(|e| edge(panel, e) >= edge(&mine, e) - 1.)
    };
    run.tracks.iter().any(|panel| {
        let at = |i: usize| panel.values.get(i).copied().flatten();
        let (before, after) = (at(here.saturating_sub(24)), at(here + 4));
        // Around the moment the panel comes, goes or is on its way.
        let moves = changed(before, after) || (before.is_none() && at(here).is_some());
        let around = panel.values.iter().flatten().any(holds);
        !std::ptr::eq(panel, track) && moves && around
    })
}

/// Whether another thing takes `track`'s place at `edge`: the same surface drawn another way, not a pop.
fn replaced(run: &Run, track: &Track, sample: usize) -> bool {
    let value = |t: &Track, i: usize| t.values.get(i).copied().flatten();
    let mine = value(track, sample).or_else(|| value(track, sample.wrapping_sub(1)));
    let Some(mine) = mine else { return false };
    run.tracks.iter().any(|other| {
        !std::ptr::eq(other, track)
            && [sample.wrapping_sub(1), sample].iter().any(|i| {
                value(other, *i).is_some_and(|o| {
                    // The same but for one side: a bar whose end jumped, told as a jump.
                    let same = (0..4)
                        .filter(|e| (edge(&o, *e) - edge(&mine, *e)).abs() < 3.)
                        .count();
                    let twin = other.kind == track.kind && other.colour == track.colour;
                    same == 4 || (same == 3 && twin && track.kind.is_some())
                })
            })
    })
}

/// The largest thing that comes after `mark`, when it has its full size and place from the start.
fn fades(run: &Run, mark: usize) -> Option<String> {
    let (track, span) = (run.tracks.iter())
        .filter_map(|t| {
            let span = spans(t)
                .into_iter()
                .find(|s| s.start >= mark && s.start > 1)?;
            Some((t, span))
        })
        .max_by(|a, b| {
            let area = |(t, s): &(&Track, std::ops::Range<usize>)| {
                t.values[s.end - 1].map_or(0., |v| v[2] * v[3])
            };
            area(a).total_cmp(&area(b))
        })?;
    let (first, full) = (
        track.values[span.start]?,
        track.values[(span.start + 120).min(span.end - 1)]?,
    );
    let still = (0..4).all(|c| (first[c] - full[c]).abs() < 1.);
    (still && full[2] * full[3] > 900.).then(|| {
        format!(
            "{} only fades in: nothing ties it to what opened it",
            track.name
        )
    })
}

/// With reduced motion, what an input changes is there two frames later; and nothing is drawn once all is still.
pub fn quiet(lab: &Lab, plate: &Plate, look: Look) -> anyhow::Result<Vec<Finding>> {
    let mut out = Vec::new();
    let mut say = |rule: &str, state: &str, got: f32, what: String| {
        out.push(Finding {
            rule: find(rule),
            state: state.into(),
            look: look.name(),
            what,
            got,
            limit: find(rule).limit,
        });
    };
    let calm = Look {
        reduce: true,
        ..look
    };
    if !plate.is(Trait::Loops) {
        for motion in plate.moves {
            let stage = lab.open(plate, Ask::default(), calm)?;
            stage.settle(0.5);
            for (_, step) in motion.steps {
                let before = stage.frame();
                stage.act(*step);
                if let Some((got, what)) = lands(before, &watch(&stage, 1.2), look.scale) {
                    say("motion.reduced", motion.name, got, what);
                }
            }
        }
        // A subject's inputs, on a clock that runs: a script shown moment by moment never lands by itself.
        if let Some(stage) = alone(lab, plate, calm)? {
            let scripts = stage.subject.as_ref().map_or(&[][..], |s| s.scripts());
            for (name, _) in scripts {
                let Some(subject) = stage.subject.clone() else {
                    continue;
                };
                let live = stage.read(|_, cx| subject.live(cx))?;
                let Some((start, path)) = subject.script(name, &live) else {
                    continue;
                };
                if held(name, &path) {
                    continue;
                }
                stage.run_from(start);
                stage.step(1. / FPS);
                for (_, input) in path {
                    let before = stage.frame();
                    stage.input(input);
                    if let Some((got, what)) = lands(before, &watch(&stage, 1.2), look.scale) {
                        say("motion.reduced", name, got, what);
                    }
                }
            }
        }
        let stage = lab.open(plate, Ask::default(), look)?;
        stage.settle(4.);
        let before = stage.presented();
        for _ in 0..FPS as usize {
            stage.step(1. / FPS);
        }
        let frames = (stage.presented() - before) as f32;
        if frames > find("motion.idle").limit {
            say(
                "motion.idle",
                "rest",
                frames,
                format!("{frames:.0} frames in a second at rest"),
            );
        }
    }
    Ok(out)
}

/// The frames of the next `seconds`.
fn watch(stage: &Stage, seconds: f64) -> Vec<Frame> {
    (0..(seconds * FPS) as usize)
        .map(|_| {
            stage.step(1. / FPS);
            stage.frame()
        })
        .collect()
}

/// How far what an input moved was from its end two frames after it began to move. A wait before that is no motion, and
/// what never comes to rest (a spinner) has no end.
fn lands(before: Frame, after: &[Frame], scale: f32) -> Option<(f32, String)> {
    let frames: Vec<&Frame> = std::iter::once(&before).chain(after).collect();
    let moves: Vec<bool> = (frames.windows(2))
        .map(|w| differs(w[0], w[1], scale, 0.1).is_some())
        .collect();
    let first = moves.iter().position(|m| *m)? + 1;
    let rest =
        (first..moves.len().saturating_sub(3)).find(|i| !moves[*i..i + 3].contains(&true))?;
    if rest <= first + 1 {
        return None;
    }
    let (got, what) = differs(
        frames[first + 1],
        frames[rest],
        scale,
        find("motion.reduced").limit,
    )?;
    let ms = (rest - first) as f64 / FPS * 1000.;
    Some((got, format!("{what}, and lands {ms:.0} ms after it began")))
}

/// The largest difference between two frames' shapes, if it is more than `least`: what is in one and not in the other
/// counts with its size.
fn differs(a: &Frame, b: &Frame, scale: f32, least: f32) -> Option<(f32, String)> {
    let one = |a, b, word| one_way(a, b, scale, least, word);
    (one(a, b, "comes").into_iter().chain(one(b, a, "goes"))).max_by(|x, y| x.0.total_cmp(&y.0))
}

fn one_way(a: &Frame, b: &Frame, scale: f32, least: f32, word: &str) -> Option<(f32, String)> {
    let shapes = |f: &Frame| -> Vec<Drawn> {
        (f.items.iter())
            .filter(|i| {
                matches!(i.kind, Kind::Quad | Kind::Glass | Kind::Path)
                    && i.seen().is_some()
                    // A caret blinks.
                    && i.rect.w > CARET * scale
            })
            .cloned()
            .collect()
    };
    let (a, b) = (shapes(a), shapes(b));
    let mut worst: Option<(f32, String)> = None;
    for late in &b {
        let nearest = (a.iter())
            .filter(|e| e.kind == late.kind)
            .map(|e| {
                let moved = e.rect.away(&late.rect) / scale;
                let most = e.strength.max(late.strength).max(0.001);
                let grown = (e.strength - late.strength).abs() / most;
                let faded = (e.alpha() - late.alpha()).abs().max(grown) * 20.;
                (moved.max(faded), moved, faded / 20.)
            })
            .min_by(|x, y| x.0.total_cmp(&y.0));
        let size = late.rect.w.min(late.rect.h) / scale;
        let (got, what) = match nearest {
            Some((got, moved, faded)) => (
                got,
                format!(
                    "{:.0}x{:.0} is still {moved:.1} px and {faded:.2} opacity from its end",
                    late.rect.w / scale,
                    late.rect.h / scale
                ),
            ),
            None => (size, format!("something {word} later")),
        };
        if got > least && worst.as_ref().is_none_or(|w| got > w.0) {
            worst = Some((got, what));
        }
    }
    worst
}
