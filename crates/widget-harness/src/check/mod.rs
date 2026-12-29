//! `widget-harness --check <widget>` (docs/widget-harness.md): opens a widget alone, offscreen, in every state, theme,
//! scale and size, moves it on a virtual clock, judges what was drawn by the table in `rules.rs`, and writes the sheets
//! an agent reads, `report.json` and the owner's page. Exits 0 when nothing fails, 1 when something does, 2 when it
//! could not run.

mod clip;
pub mod glass;
mod icon_morphs;
mod motion;
mod pixels;
pub mod plates;
mod record;
mod report;
mod rules;
mod sheet;
mod stage;

use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use parallax::gpui::MaterialTier;
use parallax::widgets::{ActiveTheme as _, ControlSize};

use plates::{PLATES, Plate, State};
use record::{Kind, Rect};
use report::{Report, Shot};
use rules::{Finding, RULES, Severity, Still};
use stage::{Lab, Look, Paper, Person, Stage};

/// The command line, for `--help`: what is asked for and with what.
const USAGE: &str = "\
widget-harness --list                         every widget and form
widget-harness --rules                        every rule and its limit
widget-harness --check <widget>[/<form>]      check it: sheets, report.json, review.html
    --out <dir>                               where to (default target/check/<widget>)
    --against <dir>                           an earlier check of it, for the before-and-after page
    --stills                                  no motions: faster
widget-harness --all --out <dir>              check every widget, one process at a time
    --against <dir>                           an earlier --all
widget-harness --plate <widget>/<form> --out <file.png>    one picture
    --state <state>  --dark  --finger  --scale <n>  --time <seconds after the state's last input>
    --reduced        --paper white|black|text
    --text-size <n>  --rtl  --contrast  --opaque  --window <w>x<h>    what a person's settings do
widget-harness --clip <out.mp4> --photos <light.png> <dark.png>    the glass widgets at work, as a film
    --time <seconds>                          one picture of it instead
widget-harness --icon-morphs <out.png|out.mp4|cost>   icons on their way to others: sheets (--dark), a film, what they cost";

struct Args(Vec<String>);

impl Args {
    fn has(&self, name: &str) -> bool {
        self.0.iter().any(|a| a == name)
    }
    fn get(&self, name: &str) -> Option<&str> {
        let at = self.0.iter().position(|a| a == name)?;
        self.0
            .get(at + 1)
            .map(String::as_str)
            .filter(|v| !v.starts_with("--"))
    }
}

/// The variables a program finds a display by.
const DISPLAYS: [&str; 2] = ["WAYLAND_DISPLAY", "DISPLAY"];

/// Whether the command line asks for the check, not the harness window.
pub fn asked() -> bool {
    const OURS: [&str; 8] = [
        "--list",
        "--rules",
        "--all",
        "--check",
        "--plate",
        "--clip",
        "--icon-morphs",
        "--help",
    ];
    std::env::args().any(|a| OURS.contains(&a.as_str()))
}

/// The check's commands; None when the arguments ask for the harness window.
pub fn command() -> Option<i32> {
    let args = Args(std::env::args().skip(1).collect());
    if !asked() {
        return None;
    }
    // A check never touches a display: it starts itself again without one, so nothing in it, nor a program it runs,
    // can find the owner's screen.
    if DISPLAYS.iter().any(|name| std::env::var_os(name).is_some()) {
        let error = match std::env::current_exe() {
            Ok(exe) => {
                let mut again = std::process::Command::new(exe);
                again.args(&args.0);
                for name in DISPLAYS {
                    again.env_remove(name);
                }
                again.exec()
            }
            Err(error) => error,
        };
        eprintln!("check: cannot start without a display: {error}");
        return Some(2);
    }
    let done = if args.has("--list") {
        for plate in PLATES {
            let states: Vec<&str> = plate.states.iter().map(|s| s.name).collect();
            println!("{:<32} {}", plate.id, states.join(" "));
        }
        Ok(0)
    } else if args.has("--rules") {
        for r in RULES {
            println!(
                "{:<20} {:<5} {:>6} {:<18} {}",
                r.name,
                word(r.severity),
                r.limit,
                r.unit,
                r.why
            );
        }
        Ok(0)
    } else if args.has("--all") {
        all(&args)
    } else if let Some(name) = args.get("--check") {
        check(name, &args)
    } else if let Some(name) = args.get("--plate") {
        one(name, &args)
    } else if let Some(to) = args.get("--clip") {
        clip(to, &args)
    } else if let Some(to) = args.get("--icon-morphs") {
        icon_morphs::run(to, args.has("--dark")).map(|()| 0)
    } else {
        println!("{USAGE}");
        return Some(if args.has("--help") { 0 } else { 2 });
    };
    Some(done.unwrap_or_else(|error| {
        eprintln!("check: {error:#}");
        2
    }))
}

fn word(s: Severity) -> &'static str {
    match s {
        Severity::Fail => "FAIL",
        Severity::Warn => "WARN",
        Severity::Note => "note",
    }
}

fn plates_of(name: &str) -> anyhow::Result<Vec<&'static Plate>> {
    let found: Vec<_> = PLATES
        .iter()
        .filter(|p| p.id == name || p.widget() == name)
        .collect();
    anyhow::ensure!(
        !found.is_empty(),
        "no widget called {name}; --list names them"
    );
    Ok(found)
}

/// Takes one still: opens the plate, does the state's inputs and lets it settle.
fn still<'a>(lab: &Lab, plate: &'a Plate, state: &State, look: Look) -> anyhow::Result<Still<'a>> {
    let mut stage = lab.open(plate, state.ask, look)?;
    for step in state.steps {
        stage.act(*step);
        stage.step(0.);
    }
    stage.settle(1.);
    read(&mut stage, plate, state.name)
}

fn read<'a>(stage: &mut Stage, plate: &'a Plate, state: &'static str) -> anyhow::Result<Still<'a>> {
    let (image, tier) = stage.picture()?;
    let controls = stage.read(|_, cx| {
        let size = &cx.theme().size;
        [ControlSize::Small, ControlSize::Medium, ControlSize::Large]
            .map(|s| f32::from(size.control(s).height))
            .to_vec()
    })?;
    let ring = stage.read(|_, cx| cx.theme().parts.ring.visible)?;
    let mut parts = Vec::new();
    if matches!(plate.make, plates::Make::Subject(_)) {
        parts = stage.parts();
    }
    Ok(Still {
        plate,
        state,
        look: stage.look,
        body: stage.body(),
        frame: stage.frame(),
        parts,
        image,
        tier,
        controls,
        ring,
        reached: stage.reached.get(),
    })
}

const SCALES: [f32; 4] = [1., 1.25, 1.5, 2.];

/// Every look a still is measured in: each state under a mouse in both themes at every scale, the first at a finger's
/// size too.
fn looks(first: bool) -> Vec<Look> {
    let mut out = Vec::new();
    for touch in [false, true] {
        for dark in [false, true] {
            for scale in SCALES {
                if !touch || first {
                    out.push(Look {
                        dark,
                        touch,
                        scale,
                        ..Look::LIGHT
                    });
                }
            }
        }
    }
    out
}

/// What the still shows, its shadow included, with as much of its box round it as tells its margins.
fn shown(s: &Still) -> Rect {
    let all = Rect {
        x: 0.,
        y: 0.,
        w: s.image.width() as f32,
        h: s.image.height() as f32,
    };
    let ink = pixels::ink(&s.image, all, pixels::page(&s.image), 2.).unwrap_or(s.body);
    let near = ink.grow(24. * s.look.scale);
    ink.join(&s.body.cut(&near).unwrap_or(ink)).grow(10.)
}

fn check_plate(
    lab: &Lab,
    plate: &'static Plate,
    stills_only: bool,
    dir: &Path,
    report: &mut Report,
) -> anyhow::Result<()> {
    let pen = sheet::Pen::new()?;
    let name = plate.form();
    let mut findings: Vec<Finding> = Vec::new();
    let (mut cells, mut zooms) = (Vec::new(), Vec::new());
    let mut rests: Vec<Still> = Vec::new();
    for state in plate.states {
        for look in looks(state.name == "rest") {
            let s = still(lab, plate, state, look)?;
            findings.extend(rules::judge(&s));
            let same = |r: &&Still| r.look == look;
            if let Some(rest) = rests.iter().find(same) {
                findings.extend(rules::sizes(rest, &s));
                match state.name {
                    "focus" => findings.extend(rules::focus(rest, &s)),
                    "arrow" => findings.extend(rules::arrow(rest, &s)),
                    _ => {}
                }
            }
            report
                .shots
                .push(Shot::of(plate.id, state.name, &look.name(), s.tier));
            let label = format!("{} {}", state.name, look.name());
            if look.scale == 2. {
                let image = sheet::crop(&s.image, shown(&s));
                image.save(dir.join(format!(
                    "{name}-{}-{}{}.png",
                    state.name,
                    if look.dark { "dark" } else { "light" },
                    if look.touch { "-finger" } else { "" }
                )))?;
                // An open one is what matters most.
                match state.name {
                    "open" => cells.insert(usize::from(look.dark), sheet::Cell { label, image }),
                    _ => cells.push(sheet::Cell { label, image }),
                }
            }
            if ["rest", "focus", "open"].contains(&state.name)
                && look.scale != 1.25
                && !look.touch
                && !look.dark
            {
                let cuts = zoomed(&s);
                let flat = cuts.iter().filter(|c| c.label.ends_with("COLOUR"));
                (report.notes).extend(
                    flat.map(|c| format!("{}: zoom of {}: it shows nothing", plate.id, c.label)),
                );
                zooms.extend(cuts);
            }
            if state.name == "rest" {
                rests.push(s);
            }
        }
        // Letters are read at four times the size, where their boxes are true to a quarter px.
        for touch in [false, true] {
            if state.name == "rest" {
                let at = |scale| Look {
                    scale,
                    touch,
                    ..Look::LIGHT
                };
                findings.extend(rules::centring(&still(lab, plate, state, at(4.))?));
                // A phone's scale.
                findings.extend(rules::signs(&still(lab, plate, state, at(3.))?));
            }
        }
        if let Some(finding) = glass_shows(lab, plate, state)? {
            findings.push(finding);
        }
    }
    findings.extend(glass::judge(lab, plate, Look::LIGHT)?);
    // Glass shows what it does over something to see.
    if glass::KINDS.iter().any(|(id, ..)| *id == plate.id) {
        let look = Look {
            scale: 2.,
            paper: Paper::Text,
            ..Look::LIGHT
        };
        let s = still(lab, plate, &plate.states[0], look)?;
        let image = sheet::crop(&s.image, s.body.grow(60.));

        image.save(dir.join(format!("{name}-over-text.png")))?;
        cells.push(sheet::Cell {
            label: "over text".into(),
            image,
        });
    }
    let title = |what: &str| format!("{} {what}", plate.id);
    for (i, page) in sheet::sheets(&pen, &title("stills, scale 2"), &cells)
        .iter()
        .enumerate()
    {
        page.save(dir.join(format!("{name}-still{}.png", nth(i))))?;
    }
    for (i, page) in sheet::sheets(
        &pen,
        &title("at 8 times; the last of each four with its contrast at 8 times"),
        &zooms,
    )
    .iter()
    .enumerate()
    {
        page.save(dir.join(format!("{name}-zoom{}.png", nth(i))))?;
    }
    if !stills_only {
        let mut i = 0;
        motion::runs(lab, plate, Look::LIGHT, |run| {
            findings.extend(motion::broken(&run.geometry, &run.name, Look::LIGHT));
            for mut finding in motion::judge(&run, plate, Look::LIGHT) {
                // A script may hold a show of its own (a pulse after "done"): only what a hand does must be short.
                let show = finding.rule.name == "motion.settles" && !run.name.ends_with("(input)");
                // A press may answer at once, though it is nicer when it does not.
                let answer = finding.rule.name == "motion.pops" && run.name == "press (input)";
                if show || answer {
                    finding.rule.severity = Severity::Warn;
                }
                findings.push(finding);
            }
            let file = format!(
                "{name}-motion{}-{}",
                nth(i),
                run.name.replace([' ', '(', ')'], "")
            );
            sheet::filmstrip(&pen, &title(&run.name), &run)
                .save(dir.join(format!("{file}.png")))?;
            if let Err(error) = sheet::video(&run, &dir.join(format!("{file}.webm"))) {
                report.notes.push(format!("{file}: no video: {error}"));
            }
            report
                .shots
                .push(Shot::of(plate.id, &run.name, &Look::LIGHT.name(), run.tier));
            report.motions += 1;
            i += 1;
            Ok(())
        })?;
        findings.extend(motion::quiet(lab, plate, Look::LIGHT)?);
        // The numbers of a part come from the theme's sizes: a finger's are another set.
        let finger = Look {
            touch: true,
            ..Look::LIGHT
        };
        findings.extend(motion::aligned(lab, plate, finger)?);
        for scale in [1., 1.5] {
            findings.extend(motion::centred(
                lab,
                plate,
                Look {
                    scale,
                    ..Look::LIGHT
                },
            )?);
        }
    }
    for mut finding in findings {
        if let Some((_, _, why)) = plate.excused.iter().find(|(rule, words, _)| {
            finding.rule.name.starts_with(rule) && finding.what.contains(words)
        }) {
            finding.rule.severity = Severity::Note;
            finding.what = format!("{} (excused: {why})", finding.what);
        }
        report.add(plate.id, finding);
    }
    Ok(())
}

fn nth(i: usize) -> String {
    if i == 0 {
        String::new()
    } else {
        format!("-{}", i + 1)
    }
}

/// Four cuts of a still at 8 times: a corner of its surface, an edge, its words, and the edge with its contrast raised.
fn zoomed(s: &Still) -> Vec<sheet::Cell> {
    let body = rules::subject_of(s);
    let inside = |i: &&record::Drawn| i.kind == Kind::Ink && body.holds(&i.rect, 1.);
    let ink = (s.drawn().find(inside)).or_else(|| s.drawn().find(|i| i.kind == Kind::Ink));
    let words = ink.map_or(body, |i| i.rect);
    let ((cx, cy), (right, bottom)) = (body.centre(), (body.right(), body.bottom()));
    // A panel at the window's edge has corners and sides that cannot be seen: the first that shows something is cut.
    let corners = [
        (body.x - 12., body.y - 12.),
        (right - 20., body.y - 12.),
        (right - 20., bottom - 20.),
        (body.x - 12., bottom - 20.),
    ];
    let edges = [
        (cx - 16., bottom - 10.),
        (right - 10., cy - 16.),
        (cx - 16., body.y - 22.),
        (body.x - 22., cy - 16.),
    ];
    let word = [(words.x - 4., words.centre().1 - 16.)];
    let cuts: [(&str, &[(f32, f32)], bool); 4] = [
        ("corner", &corners, false),
        ("edge", &edges, false),
        ("words", &word, false),
        ("edge x8", &edges, true),
    ];
    let cut = |(name, places, boost): (&str, &[(f32, f32)], bool)| {
        let label = format!("{} {name} @{}", s.state, s.look.scale);
        let shows = |image: &image::RgbaImage| image.pixels().any(|p| p != image.get_pixel(0, 0));
        let mut images = places
            .iter()
            .map(|(x, y)| sheet::zoom(&s.image, *x, *y, boost));
        match images.find(shows) {
            Some(image) => sheet::Cell { label, image },
            // One flat colour shows nothing: it is said, not shown as if it were evidence.
            None => sheet::Cell {
                label: format!("{label}: ONE FLAT COLOUR"),
                image: sheet::nothing(),
            },
        }
    };
    cuts.map(cut).into()
}

/// Proves from the picture that glass is glass: over white and over black its middle must differ. Its solid fallback
/// would look the same on both.
fn glass_shows(lab: &Lab, plate: &Plate, state: &State) -> anyhow::Result<Option<Finding>> {
    let on = |paper| {
        still(
            lab,
            plate,
            state,
            Look {
                paper,
                ..Look::LIGHT
            },
        )
    };
    let white = on(Paper::White)?;
    let Some(pane) = white
        .drawn()
        .filter(|i| i.kind == Kind::Glass)
        .max_by(|a, b| (a.rect.w * a.rect.h).total_cmp(&(b.rect.w * b.rect.h)))
    else {
        return Ok(None);
    };
    let black = on(Paper::Black)?;
    let r = pane.rect;
    let mut got = 0f32;
    // Somewhere in it nothing is written.
    for (x, y) in [(0.5, 0.06), (0.06, 0.5), (0.94, 0.5), (0.5, 0.94)] {
        let (x, y) = ((r.x + r.w * x) as i32, (r.y + r.h * y) as i32);
        if let (Some(a), Some(b)) = (
            pixels::at(&white.image, x, y),
            pixels::at(&black.image, x, y),
        ) {
            got = got.max(pixels::levels(a, b));
        }
    }
    let rule = rules::find("draw.glass");
    Ok((got < rule.limit).then(|| Finding {
        rule,
        state: state.name.into(),
        look: Look::LIGHT.name(),
        what: format!("its glass looks the same on white and on black ({got:.0} levels apart)"),
        got,
        limit: rule.limit,
    }))
}

fn check(name: &str, args: &Args) -> anyhow::Result<i32> {
    let began = Instant::now();
    let plates = plates_of(name)?;
    let dir = args
        .get("--out")
        .map_or_else(|| PathBuf::from("target/check").join(name), PathBuf::from);
    std::fs::create_dir_all(&dir)?;
    let lab = Lab::new()?;
    let mut report = Report::new(name);
    for plate in plates {
        check_plate(&lab, plate, args.has("--stills"), &dir, &mut report)?;
    }
    report.finish(&lab, began);
    report.save(&dir)?;
    report::page(&dir, &report, args.get("--against").map(Path::new))?;
    report.print(&dir);
    Ok(i32::from(report.failures() > 0))
}

/// One child process a widget, one after the other: a widget that crashes or hangs loses only itself, and its memory
/// goes back.
fn all(args: &Args) -> anyhow::Result<i32> {
    let out = PathBuf::from(args.get("--out").unwrap_or("target/check"));
    std::fs::create_dir_all(&out)?;
    let mut names: Vec<&str> = PLATES.iter().map(Plate::widget).collect();
    names.dedup();
    let mut rows = Vec::new();
    for name in names {
        let dir = out.join(name);
        let mut run = std::process::Command::new(std::env::current_exe()?);
        run.args(["--check", name, "--out"]).arg(&dir);
        if args.has("--stills") {
            run.arg("--stills");
        }
        if let Some(before) = args.get("--against") {
            run.arg("--against").arg(Path::new(before).join(name));
        }
        // A report of an earlier run must not pass for this one's.
        let _ = std::fs::remove_file(dir.join("report.json"));
        let mut child = run.spawn()?;
        let began = Instant::now();
        let code = loop {
            if let Some(status) = child.try_wait()? {
                break status.code();
            }
            if began.elapsed().as_secs() > 600 {
                child.kill()?;
                child.wait()?;
                break None;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        rows.push(report::Row {
            name: name.into(),
            code,
        });
    }
    report::index(&out, &rows)
}

/// One picture of one state at one time.
fn clip(to: &str, args: &Args) -> anyhow::Result<i32> {
    let photos = args.0.iter().position(|a| a == "--photos");
    let Some([light, dark]) = photos.and_then(|at| args.0.get(at + 1..at + 3)) else {
        anyhow::bail!("--clip needs --photos <light.png> <dark.png>");
    };
    let still = args.get("--time").map(str::parse).transpose()?;
    clip::film([Path::new(light), Path::new(dark)], Path::new(to), still)?;
    Ok(0)
}

fn one(id: &str, args: &Args) -> anyhow::Result<i32> {
    let plate = plates_of(id)?[0];
    let state = args.get("--state").unwrap_or("rest");
    let state = plate
        .states
        .iter()
        .find(|s| s.name == state)
        .ok_or_else(|| anyhow::anyhow!("{} has no state {state}; --list names them", plate.id))?;
    let look = Look {
        dark: args.has("--dark"),
        touch: args.has("--finger"),
        scale: args.get("--scale").map_or(Ok(2.), str::parse)?,
        reduce: args.has("--reduced"),
        paper: match args.get("--paper") {
            None => Paper::Plain,
            Some("white") => Paper::White,
            Some("black") => Paper::Black,
            Some("text") => Paper::Text,
            Some(other) => anyhow::bail!("no paper called {other}"),
        },
        person: Person {
            text: args.get("--text-size").map_or(Ok(1.), str::parse)?,
            rtl: args.has("--rtl"),
            contrast: args.has("--contrast"),
            opaque: args.has("--opaque"),
            room: match args.get("--window").map(|size| size.split_once('x')) {
                None => None,
                Some(Some((w, h))) => Some((w.parse()?, h.parse()?)),
                Some(None) => anyhow::bail!("--window takes a size: 400x300"),
            },
        },
    };
    let lab = Lab::new()?;
    let mut stage = lab.open(plate, state.ask, look)?;
    for step in state.steps {
        stage.act(*step);
        stage.step(0.);
    }
    let time: f64 = args.get("--time").map_or(Ok(1.), str::parse)?;
    // To the exact time, in a display's frames and the rest of one.
    for _ in 0..(time * motion::FPS) as usize {
        stage.step(1. / motion::FPS);
    }
    stage.step(time % (1. / motion::FPS));
    let s = read(&mut stage, plate, state.name)?;
    let to = args.get("--out").unwrap_or("plate.png");
    s.image.save(to)?;
    anyhow::ensure!(
        s.tier == MaterialTier::Full || look.person.opaque,
        "drawn at the {:?} tier: glass is not glass",
        s.tier
    );
    println!(
        "{to}: {} {} {} at {time} s, body {:?}",
        plate.id,
        state.name,
        look.name(),
        s.body
    );
    if args.has("--items") {
        println!(
            "focused {:?}",
            stage.read(|window, cx| (
                window.focused(cx).is_some(),
                window.last_input_was_keyboard(),
                window.is_window_active()
            ))?
        );
        for item in s.frame.items.iter() {
            println!("{item:?}");
        }
    }
    Ok(0)
}
