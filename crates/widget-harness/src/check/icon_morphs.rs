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
    ("battery-low", "battery-full"), ("loader-circle", "check"), ("figma-badge", "figma-shield"),
    ("figma-shield", "illustrator-camera"), ("inkscape-leaf", "figma-badge"), ("two-weights", "clock"),
    ("illustrator-camera", "check"), ("lines-64", "x"), ("bare", "figma-shield"), ("house", "inkscape-leaf"),
];

/// Drawings beside themselves crossed out, on a page of their own.
#[rustfmt::skip]
const CROSSED: &[(&str, &str)] = &[
    ("bell", "bell-off"), ("eye", "eye-off"), ("mic", "mic-off"), ("video", "video-off"), ("heart", "heart-off"),
    ("wifi", "wifi-off"), ("camera", "camera-off"), ("star", "star-off"), ("phone", "phone-off"), ("volume", "volume-off"),
    ("cloud", "cloud-off"), ("map-pin", "map-pin-off"), ("bookmark", "bookmark-off"), ("pin", "pin-off"),
    ("lightbulb", "lightbulb-off"), ("image", "image-off"), ("link", "link-off"), ("circle", "circle-off"),
    ("message-square", "message-square-off"), ("calendar", "calendar-off"),
];

/// Pairs with both filled, or one that has no filled form.
#[rustfmt::skip]
const FILLED: &[(&str, &str)] = &[
    ("heart", "star"), ("house", "bell"), ("mail", "search"), ("star", "bookmark"), ("user", "heart"), ("bell", "mail"),
    ("house", "user"), ("bookmark", "heart"), ("play", "bell"), ("message-square", "bell"), ("house", "heart"),
    ("users", "user"), ("settings", "house"), ("mic", "bell"), ("shopping-cart", "heart"), ("folder", "star"),
    ("circle-plus", "square-plus"), ("bell", "bell-off"), ("compass", "house"), ("calendar", "clock"),
];

/// A drawing of our own: a bird of two strokes and a dot.
const LOGO: [&str; 3] = [
    "M3 13C7 5 13 5 21 4C19 13 15 20 8 20C5 20 3 17 3 13Z",
    "M8 20C9 15 12 11 16 9",
    "M7 11L7.01 11",
];

/// Drawings as the tools export them.
#[rustfmt::skip]
const EXPORTED: [(&str, &str); 7] = [
    // Figma: a frame that clips nothing, an even-odd hole.
    ("figma-badge", r##"<svg width="48" height="48" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg"><g clip-path="url(#clip0_1_2)"><path fill-rule="evenodd" clip-rule="evenodd" d="M24 4a20 20 0 1 0 0 40a20 20 0 1 0 0-40ZM21 14h6v7h7v6h-7v7h-6v-7h-7v-6h7z" fill="#111827"/></g><defs><clipPath id="clip0_1_2"><rect width="48" height="48" fill="white"/></clipPath></defs></svg>"##),
    ("figma-shield", r##"<svg width="48" height="48" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" d="M24 4L42 10V23C42 34 34 41 24 44C14 41 6 34 6 23V10ZM13.9 24.1L21 31.2L34.6 17.6L31.8 14.8L21 25.6L16.7 21.3Z" fill="black"/></svg>"##),
    // Illustrator: classes, a wide view box, a stroke beside a fill.
    ("illustrator-camera", r##"<?xml version="1.0" encoding="UTF-8"?><svg id="Layer_1" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 384"><defs><style>.cls-1{fill:none;stroke:#231f20;stroke-linejoin:round;stroke-width:32px;}.cls-2{fill:#231f20;}</style></defs><rect class="cls-1" x="24" y="72" width="464" height="288" rx="48"/><polyline class="cls-1" points="152 72 184 24 328 24 360 72"/><circle class="cls-2" cx="256" cy="216" r="72"/></svg>"##),
    // Inkscape: style attributes, a moved and turned layer.
    ("inkscape-leaf", r##"<svg width="100mm" height="100mm" viewBox="0 0 100 100" version="1.1" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" xmlns="http://www.w3.org/2000/svg"><sodipodi:namedview id="base"/><g id="layer1" transform="translate(50,50) rotate(45)"><g transform="scale(2)"><path style="fill:#000000;fill-opacity:1;stroke:none" d="M0-22C14-10 14 8 0 18C-14 8-14-10 0-22Z"/><path style="fill:none;stroke:#000000;stroke-width:3.5;stroke-linecap:round;stroke-opacity:1" d="M0 12V24"/></g></g></svg>"##),
    // currentColor, <use>, lines of two widths.
    ("two-weights", r##"<svg viewBox="0 0 32 32" fill="none" stroke="currentColor" stroke-linecap="round"><circle cx="16" cy="16" r="13" stroke-width="3"/><path id="hand" d="M16 16V8" stroke-width="2"/><use href="#hand" transform="rotate(120 16 16)"/></svg>"##),
    // Lines all alike on another view box: they take the theme's stroke.
    ("lines-64", r##"<svg viewBox="0 0 64 64" fill="none" stroke="#000" stroke-width="3"><path d="M10 34L26 50L54 14"/></svg>"##),
    // A path and nothing said of paint: lines, as before.
    ("bare", r##"<svg viewBox="0 0 24 24"><path d="M4 12a8 8 0 1 0 8-8"/></svg>"##),
];

/// A file that names no paint and means SVG's black fill, as sets of filled icons ship them.
const UNPAINTED: &str =
    r##"<svg viewBox="0 0 24 24"><path d="M12 2L22 11H19V21H14V15H10V21H5V11H2Z"/></svg>"##;

/// Files an icon cannot hold: their errors are printed.
#[rustfmt::skip]
const REFUSED: [&str; 9] = [
    r##"<svg viewBox="0 0 24 24"><path fill="#f00" d="M0 0h9v9z"/><path fill="blue" d="M9 9h9v9z"/></svg>"##,
    r##"<svg viewBox="0 0 24 24"><defs><linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><path fill="url(#g)" d="M0 0h9v9z"/></svg>"##,
    r##"<svg viewBox="0 0 24 24"><text x="2" y="9" fill="#000">Hi</text></svg>"##,
    r##"<svg viewBox="0 0 24 24"><image href="a.png" width="9" height="9"/></svg>"##,
    r##"<svg viewBox="0 0 24 24"><g opacity=".5"><path fill="#000" d="M0 0h9v9z"/><path fill="#000" d="M9 9h9v9z"/></g></svg>"##,
    r##"<svg viewBox="0 0 24 24"><path fill="none" stroke="#000" stroke-dasharray="2 2" d="M0 0h9"/></svg>"##,
    r##"<svg viewBox="0 0 24 24"><path fill="none" stroke="#000" transform="scale(1 3)" d="M0 0h9"/></svg>"##,
    r##"<svg viewBox="0 0 24 24"><defs><clipPath id="c"><circle cx="9" cy="9" r="4"/></clipPath></defs><path clip-path="url(#c)" fill="#000" d="M0 0h20v20z"/></svg>"##,
    r##"<svg viewBox="0 0 24 24"><path fill="#000" d="M0 0h9v9z"/>"##,
];

fn set() -> Result<IconSet, parallax::icons::Error> {
    let set = IconSet::default().with("logo", &LOGO)?;
    let set = set.with_filled_svg("unpainted", UNPAINTED)?;
    let set = set.with_svg("unpainted-lines", UNPAINTED)?;
    let mut drawings = EXPORTED.iter();
    drawings.try_fold(set, |set, (name, svg)| set.with_svg(*name, svg))
}

fn install(lab: &Lab) -> anyhow::Result<()> {
    let set = set()?;
    lab.update(|cx| {
        let mut theme = cx.theme().clone();
        theme.parts.icons.set = set;
        theme.set(cx);
    });
    Ok(())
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

type Pairs = &'static [(&'static str, &'static str)];

/// The pages of pairs: the file's name, the pairs, how far they are filled. One more shows the exported drawings.
fn sheets() -> Vec<(String, Pairs, f32)> {
    let pages = |name: &'static str, pairs: Pairs, chosen: f32| {
        let pages = pairs.chunks(COLUMNS * ROWS).enumerate();
        pages.map(move |(page, pairs)| (format!("{name}{page}"), pairs, chosen))
    };
    let (all, crossed) = (pages("", PAIRS, 0.), pages("crossed.", CROSSED, 0.));
    all.chain(crossed)
        .chain(pages("filled.", FILLED, 1.))
        .collect()
}

fn sheet(to: &Path, dark: bool) -> anyhow::Result<()> {
    let lab = Lab::new()?;
    let plate = Plate {
        make: Make::Build(plate),
        room: (1400., 640.),
        ..plates::BASE
    };
    let sheets = sheets();
    for page in 0..=sheets.len() {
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
        install(&lab)?;
        stage.step(0.);
        stage
            .picture()?
            .0
            .save(to.with_extension(match sheets.get(page) {
                Some((name, ..)) => format!("{name}.png"),
                None => "own.png".into(),
            }))?;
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
        Kind::Sheet => page.child(match sheets().get(scene.page) {
            Some((_, list, chosen)) => pairs(list, *chosen, cx),
            None => own(),
        }),
        Kind::Large => page.child(large(scene.now, cx)),
        Kind::Grid => page.child(grid(scene.now, cx)),
        Kind::Slow => page.child(slow(scene.now, cx)),
    }
    .into_any_element()
}

/// Every exported drawing at the sizes icons have, and large.
fn own() -> AnyElement {
    let row = |size: f32| {
        let names = EXPORTED.map(|(name, _)| name).into_iter();
        let names = names.chain(["unpainted", "unpainted-lines"]);
        let icons = names.map(|name| icon(name).size(px(size)));
        div().flex().items_center().gap(px(24.)).children(icons)
    };
    let rows = [16., 20., 24., 48., 128.].map(row);
    let filling = TIMES.map(|amount| icon("heart").size(px(96.)).chosen(amount, 1.5));
    div()
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(20.))
        .children(rows)
        .child(div().flex().gap(px(16.)).children(filling))
        .into_any_element()
}

/// Two columns of pairs, on the way from one to the other.
fn pairs(pairs: Pairs, chosen: f32, cx: &App) -> AnyElement {
    let muted = cx.theme().colors.muted_foreground;
    let mut all = div().flex().flex_wrap().size_full();
    for (a, b) in pairs {
        let row = |size: f32| {
            let cell = |t: f32| {
                parallax::icons::Icon::morph(a, b, t)
                    .size(px(size))
                    .chosen(chosen, 1.5)
            };
            div().flex().gap(px(size / 6.)).children(TIMES.map(cell))
        };
        all = all.child(
            div()
                .w(px(700.))
                .h(px(128.))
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
                        .child(row(96.))
                        .child(row(24.)),
                ),
        );
    }
    all.into_any_element()
}

/// The large icon's way, one drawing after another.
#[rustfmt::skip]
const WAY: &[&str] = &[
    "menu", "x", "search", "circle", "circle-check", "circle-x", "house", "settings", "sun", "moon", "cloud",
    "cloud-download", "loader-circle", "check", "star", "heart", "figma-badge", "figma-shield", "inkscape-leaf",
];
/// How long the large icon rests on each, its way there included.
const EACH: f64 = 0.55;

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
    [("figma-badge", "figma-shield"), ("loader-circle", "check"), ("sun", "moon")],
];
/// How long three are shown: over, and back.
const SHOWN: f64 = 3.;

fn slow(now: f64, cx: &App) -> AnyElement {
    let ix = ((now / SHOWN) as usize).min(SLOW.len() - 1);
    let within = now - ix as f64 * SHOWN;
    let on = (0.2..1.6).contains(&within);
    let four = Spring {
        overshoot_clamping: true,
        ..Spring::with_duration(Duration::from_millis(600), 1.)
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
        install(&lab)?;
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
    let set = set()?;
    for svg in REFUSED {
        let error = IconSet::default().with_svg("refused", svg).err();
        println!(
            "{}",
            error.map_or("READ!".into(), |error| error.to_string())
        );
    }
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
    let morphs: Vec<IconMorph> = PAIRS
        .iter()
        .filter_map(|(a, b)| Some(IconMorph::between(set.get(a)?, set.get(b)?)))
        .collect();
    let start = Instant::now();
    let curves: usize = (0..100)
        .flat_map(|t| morphs.iter().map(move |m| m.at(t as f32 / 100.).len()))
        .sum();
    println!(
        "a frame's paths: {:?} ({curves} in all)",
        start.elapsed() / (100 * morphs.len()) as u32
    );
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
                cx.global_mut::<Many>().shift = 1. + turn as f32;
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
