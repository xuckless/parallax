//! `--icon-morphs`: the icons on their way from one to another, from the renderer an app uses: a sheet of pairs at five
//! moments, a film, or what a frame costs. For a person's eye; it judges nothing.

use std::io::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use parallax::gpui::{
    AnyElement, App, Global, IntoElement, SharedString, Window, div, prelude::*, px,
};
use parallax::icons::{IconMorph, IconSet, icon};
use parallax::motion::Spring;
use parallax::widgets::ActiveTheme as _;

use super::clip::ffmpeg;
use super::motion::FPS;
use super::plates::{self, Ask, Make, Plate};
use super::stage::{Lab, Look, ORIGIN};

/// The pairs people use most, and some that must fall back.
#[rustfmt::skip]
const PAIRS: &[(&str, &str)] = &[
    ("menu", "x"), ("plus", "minus"), ("play", "pause"), ("search", "x"), ("bell", "bell-off"), ("eye", "eye-off"),
    ("sun", "moon"), ("lock", "lock-open"), ("copy", "check"), ("download", "check"),
    ("volume", "volume-1"), ("volume-1", "volume-2"), ("volume-2", "volume-x"), ("mic", "mic-off"),
    ("arrow-right", "arrow-down"), ("arrow-left", "arrow-right"), ("chevron-right", "chevron-down"),
    ("chevron-down", "chevron-up"), ("house", "settings"), ("bookmark", "bookmark-check"),
    ("star", "heart"), ("user", "users"), ("plus", "x"), ("arrow-right", "check"), ("menu", "arrow-left"),
    ("check", "x"), ("circle", "square"), ("wifi", "wifi-off"), ("send", "check"), ("maximize", "minimize"),
    ("heart", "heart-off"), ("pencil", "check"), ("folder", "folder-open"), ("list", "layout-grid"),
    ("upload", "download"), ("circle-check", "circle-x"), ("link", "unlink"), ("thumbs-up", "thumbs-down"),
    ("sun", "cloud"), ("video", "video-off"), ("camera", "camera-off"), ("calendar", "calendar-check"),
    ("zoom-in", "zoom-out"), ("log-in", "log-out"), ("bot", "user"), ("map-pin", "house"),
    ("ellipsis", "ellipsis-vertical"), ("toggle-left", "toggle-right"), ("smile", "frown"), ("flame", "droplet"),
    ("house", "logo"), ("logo", "check"), ("trash-2", "x"), ("shopping-cart", "check"), ("loader", "check"),
    ("clock", "check"), ("copy", "copy-check"), ("message-square", "message-square-plus"), ("star", "star-off"),
    ("battery-low", "battery-full"),
];

/// A drawing of our own: a bird of two strokes and a dot.
const LOGO: [&str; 3] = [
    "M3 13C7 5 13 5 21 4C19 13 15 20 8 20C5 20 3 17 3 13Z",
    "M8 20C9 15 12 11 16 9",
    "M7 11L7.01 11",
];

fn install(lab: &Lab) {
    lab.update(|cx| {
        let mut theme = cx.theme().clone();
        if let Ok(set) = IconSet::default().with("logo", &LOGO) {
            theme.parts.icons.set = set;
        }
        theme.set(cx);
    });
}

/// What a plate reads besides its theme.
#[derive(Clone, Default)]
struct Scene {
    page: usize,
    /// Seconds into its part of the film.
    now: f64,
    kind: Kind,
}
impl Global for Scene {}

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    Sheet,
    Large,
    Grid,
    Slow,
}

pub fn run(to: &str, dark: bool) -> anyhow::Result<()> {
    match Path::new(to).extension().and_then(|e| e.to_str()) {
        Some("png") => sheet(Path::new(to), dark),
        Some("mp4") => film(Path::new(to)),
        _ => cost(),
    }
}

const COLUMNS: usize = 2;
const ROWS: usize = 5;
const TIMES: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];

fn sheet(to: &Path, dark: bool) -> anyhow::Result<()> {
    let lab = Lab::new()?;
    let plate = Plate {
        make: Make::Build(plate),
        room: (1240., 580.),
        ..plates::BASE
    };
    for page in 0..PAIRS.len().div_ceil(COLUMNS * ROWS) {
        lab.set(Scene {
            page,
            ..Scene::default()
        });
        let look = Look {
            dark,
            scale: 1.,
            ..Look::LIGHT
        };
        let mut stage = lab.open(&plate, Ask::default(), look)?;
        install(&lab);
        stage.step(0.);
        stage
            .picture()?
            .0
            .save(to.with_extension(format!("{page}.png")))?;
    }
    Ok(())
}

fn plate(_: Ask, window: &mut Window, cx: &mut App) -> AnyElement {
    let scene = cx.global::<Scene>().clone();
    let page = div().absolute().left(px(-ORIGIN)).top(px(-ORIGIN));
    let page = page
        .w(window.viewport_size().width)
        .h(window.viewport_size().height);
    match scene.kind {
        Kind::Sheet => page.child(pairs(scene.page, cx)),
        Kind::Large => page.child(large(scene.now, cx)),
        Kind::Grid => page.child(grid(scene.now, cx)),
        Kind::Slow => page.child(slow(scene.now, cx)),
    }
    .into_any_element()
}

fn pairs(page: usize, cx: &App) -> AnyElement {
    let muted = cx.theme().colors.muted_foreground;
    let mut all = div().flex().flex_wrap().size_full();
    for (a, b) in PAIRS
        .iter()
        .skip(page * COLUMNS * ROWS)
        .take(COLUMNS * ROWS)
    {
        let row = |size: f32| {
            let cell = |t: f32| parallax::icons::Icon::morph(a, b, t).size(px(size));
            div().flex().gap(px(size / 6.)).children(TIMES.map(cell))
        };
        all = all.child(
            div()
                .w(px(620.))
                .h(px(116.))
                .pl(px(8.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(muted)
                        .child(format!("{a} / {b}")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(row(84.))
                        .child(row(20.)),
                ),
        );
    }
    all.into_any_element()
}

/// The large icon's way, one drawing after another.
#[rustfmt::skip]
const WAY: &[&str] = &[
    "menu", "x", "search", "circle", "circle-check", "circle-x", "house", "settings", "sun", "moon", "cloud",
    "cloud-download", "star", "heart",
];
/// How long the large icon rests on each, its way there included.
const EACH: f64 = 0.62;

fn large(now: f64, cx: &App) -> AnyElement {
    let name = WAY[((now / EACH) as usize).min(WAY.len() - 1)];
    centred(cx, name)
        .child(icon(name).size(px(256.)).morphs("large"))
        .into_any_element()
}

fn centred(cx: &App, words: &'static str) -> parallax::gpui::Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(72.))
        .child(
            div()
                .absolute()
                .bottom(px(36.))
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .text_size(px(15.))
                .text_color(cx.theme().colors.muted_foreground)
                .child(SharedString::new_static(words)),
        )
}

fn grid(now: f64, _: &App) -> AnyElement {
    let cells = PAIRS.iter().take(50).enumerate().map(|(ix, (a, b))| {
        // A wave from the corner; each turns every 1.5 s.
        let (column, row) = (ix % 10, ix / 10);
        let late = (column + row) as f64 * 0.07;
        let on = ((now - 0.4 - late) / 1.5).floor().rem_euclid(2.) == 0. && now > 0.4 + late;
        div()
            .size(px(76.))
            .flex()
            .items_center()
            .justify_center()
            .child(
                icon(if on { *b } else { *a })
                    .size(px(36.))
                    .morphs(("cell", ix)),
            )
    });
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(div().w(px(760.)).flex().flex_wrap().children(cells))
        .into_any_element()
}

/// Pairs at quarter speed, three at a time.
#[rustfmt::skip]
const SLOW: &[[(&str, &str); 3]] = &[
    [("bell", "bell-off"), ("play", "pause"), ("eye", "eye-off")],
    [("arrow-left", "arrow-right"), ("lock", "lock-open"), ("bot", "user")],
    [("house", "logo"), ("copy", "check"), ("sun", "moon")],
];
/// How long three are shown: over, and back.
const SHOWN: f64 = 3.;

fn slow(now: f64, cx: &App) -> AnyElement {
    let ix = ((now / SHOWN) as usize).min(SLOW.len() - 1);
    let within = now - ix as f64 * SHOWN;
    let on = (0.2..1.6).contains(&within);
    let four = Spring {
        overshoot_clamping: true,
        ..Spring::with_duration(Duration::from_millis(800), 1.)
    };
    let icons = SLOW[ix].iter().enumerate().map(|(at, (a, b))| {
        icon(if on { *b } else { *a })
            .size(px(192.))
            .morphs(("slow", ix * 3 + at))
            .transition(four)
    });
    centred(cx, "Quarter speed")
        .children(icons)
        .into_any_element()
}

/// The parts of the film: what is shown, dark or not, and for how long.
const FILM: [(Kind, bool, f64); 4] = [
    (Kind::Large, false, EACH * WAY.len() as f64),
    (Kind::Grid, true, 3.7),
    (Kind::Grid, false, 3.6),
    (Kind::Slow, true, SHOWN * SLOW.len() as f64),
];

fn film(to: &Path) -> anyhow::Result<()> {
    let lab = Lab::new()?;
    let plate = Plate {
        make: Make::Build(plate),
        room: (960., 540.),
        ..plates::BASE
    };
    let mut child = ffmpeg(1920, 1080, to)?;
    for (kind, dark, seconds) in FILM {
        lab.set(Scene {
            kind,
            ..Scene::default()
        });
        let mut stage = lab.open(
            &plate,
            Ask::default(),
            Look {
                dark,
                ..Look::LIGHT
            },
        )?;
        install(&lab);
        for frame in 0..(seconds * FPS).round() as usize {
            stage.read(|window, cx| {
                cx.global_mut::<Scene>().now = frame as f64 / FPS;
                window.refresh();
            })?;
            stage.step(1. / FPS);
            let (picture, _) = stage.picture()?;
            let input = child.stdin.as_mut();
            input
                .ok_or_else(|| anyhow::anyhow!("ffmpeg takes no input"))?
                .write_all(picture.as_raw())?;
        }
    }
    drop(child.stdin.take());
    anyhow::ensure!(child.wait()?.success(), "ffmpeg failed");
    Ok(())
}

/// Prints what a match and a frame cost, and how an icon behaves that is turned back, at rest and under reduced motion.
fn cost() -> anyhow::Result<()> {
    let set = IconSet::default().with("logo", &LOGO)?;
    let mut matches: Vec<(Duration, String)> = Vec::new();
    for (a, b) in PAIRS {
        if let (Some(one), Some(other)) = (set.get(a), set.get(b)) {
            let start = Instant::now();
            let morph = IconMorph::between(one, other);
            matches.push((
                start.elapsed(),
                format!("{a}/{b}{}", if morph.fades() { " fades" } else { "" }),
            ));
        }
    }
    matches.sort();
    let sum: Duration = matches.iter().map(|m| m.0).sum();
    println!(
        "a match: mean {:?}, most {:?}",
        sum / matches.len() as u32,
        matches.last()
    );
    for (_, name) in matches.iter().filter(|m| m.1.ends_with("fades")) {
        println!("{name}");
    }
    let lab = Lab::new()?;
    let plate = Plate {
        make: Make::Build(glide),
        room: (240., 240.),
        ..plates::BASE
    };
    for reduce in [false, true] {
        lab.set(Asked { name: "menu" });
        let stage = lab.open(
            &plate,
            Ask::default(),
            Look {
                reduce,
                ..Look::LIGHT
            },
        )?;
        let ask = |name: &'static str| {
            stage.read(|window, cx| {
                cx.set_global(Asked { name });
                window.refresh();
            })
        };
        let frames = |most: usize| (0..most).take_while(|_| stage.step(1. / FPS)).count();
        println!("reduced {reduce}: frames wanted at rest {}", frames(60));
        ask("x")?;
        println!("  to x: {} frames", frames(240));
        ask("menu")?;
        let there = frames(6);
        ask("x")?;
        println!("  turned back after {there}: {} frames", frames(240));
        ask("menu")?;
        let there = frames(6);
        ask("bell")?;
        println!(
            "  sent to a third after {there}: {} frames, then at rest {}",
            frames(240),
            frames(60)
        );
    }
    // Painting alone: many icons, each at another place every time so none comes from the kept paths, against as many on
    // their way.
    for (name, kind) in [
        ("icons, built again", 0),
        ("morphs", 1),
        ("fades", 2),
        ("icons, kept", 3),
    ] {
        lab.set(Many { kind, shift: 0. });
        let plate = Plate {
            make: Make::Build(many),
            room: (1000., 1000.),
            ..plates::BASE
        };
        let stage = lab.open(&plate, Ask::default(), Look::LIGHT)?;
        let mut best = Duration::MAX;
        for turn in 0..40 {
            let took = stage.read(|window, cx| {
                cx.global_mut::<Many>().shift = turn as f32;
                window.refresh();
                let start = Instant::now();
                window.draw(cx).clear(cx);
                start.elapsed()
            })?;
            best = best.min(took);
        }
        println!("{name}: {:?} an icon", best / (MANY as u32));
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Asked {
    name: &'static str,
}
impl Global for Asked {}

fn glide(_: Ask, _: &mut Window, cx: &mut App) -> AnyElement {
    icon(cx.global::<Asked>().name)
        .morphs("glide")
        .into_any_element()
}

const MANY: usize = 1000;

struct Many {
    kind: usize,
    shift: f32,
}
impl Global for Many {}

fn many(_: Ask, _: &mut Window, cx: &mut App) -> AnyElement {
    let Many { kind, shift } = *cx.global::<Many>();
    let icons = (0..MANY).map(|ix| {
        let (a, b) = PAIRS[ix % 50];
        let t = 0.3 + shift * 0.01;
        div()
            .absolute()
            .left(px(
                (ix % 40) as f32 * 20. + if kind == 3 { 0. } else { shift }
            ))
            .top(px((ix / 40) as f32 * 20.))
            .child(match kind {
                0 => icon(if ix % 2 == 0 { a } else { b })
                    .size(px(20.))
                    .into_any_element(),
                1 => parallax::icons::Icon::morph(a, b, t)
                    .size(px(20.))
                    .into_any_element(),
                2 => parallax::icons::Icon::morph("trash-2", "x", t)
                    .size(px(20.))
                    .into_any_element(),
                _ => icon(if ix % 2 == 0 { a } else { b })
                    .size(px(20.))
                    .into_any_element(),
            })
    });
    div().size_full().children(icons).into_any_element()
}
