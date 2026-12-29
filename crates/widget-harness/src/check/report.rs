//! What a check leaves behind: `report.json`, the lines it prints, and the owner's before-and-after page.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use parallax::gpui::MaterialTier;
use serde::{Deserialize, Serialize};

use super::rules::{Finding, RULES, Rule, Severity};
use super::stage::Lab;

/// One fault, however many stills or samples show it: the worst of them.
#[derive(Clone, Debug, Serialize)]
pub struct Fault {
    pub severity: Severity,
    pub rule: &'static str,
    pub plate: String,
    pub state: String,
    pub look: String,
    pub what: String,
    pub got: f32,
    pub limit: f32,
    pub unit: &'static str,
    /// How many times it was seen, and in which states and looks.
    pub times: usize,
    pub seen_in: Vec<String>,
}

/// A picture and the material tier it was drawn at: below Full its glass is not to be judged.
#[derive(Clone, Debug, Serialize)]
pub struct Shot {
    plate: String,
    state: String,
    look: String,
    tier: String,
}

impl Shot {
    pub fn of(plate: &str, state: &str, look: &str, tier: MaterialTier) -> Shot {
        Shot {
            plate: plate.into(),
            state: state.into(),
            look: look.into(),
            tier: format!("{tier:?}"),
        }
    }
}

#[derive(Serialize)]
pub struct Report {
    pub widget: String,
    /// What the GPU device says it draws of glass. The check draws all of it either way.
    pub device_tier: String,
    pub seconds: f64,
    pub peak_memory_mb: u64,
    pub motions: usize,
    pub faults: Vec<Fault>,
    pub notes: Vec<String>,
    pub shots: Vec<Shot>,
    pub rules: &'static [Rule],
}

/// The part of a report an earlier or a child's one is read back for.
#[derive(Deserialize)]
struct Past {
    seconds: f64,
    peak_memory_mb: u64,
    faults: Vec<PastFault>,
}

#[derive(Deserialize)]
struct PastFault {
    severity: String,
    rule: String,
    plate: String,
    state: String,
    what: String,
    got: f32,
    limit: f32,
}

impl Report {
    pub fn new(widget: &str) -> Report {
        Report {
            widget: widget.into(),
            device_tier: String::new(),
            seconds: 0.,
            peak_memory_mb: 0,
            motions: 0,
            faults: Vec::new(),
            notes: Vec::new(),
            shots: Vec::new(),
            rules: RULES,
        }
    }

    pub fn add(&mut self, plate: &str, f: Finding) {
        // The same sentence with other numbers is the same fault in another look or state.
        let side = |w: &&str| !["left", "right", "top", "bottom", "across", "down"].contains(w);
        let words = |t: &str| -> String {
            let t = t.split(' ').filter(side).collect::<String>();
            t.chars()
                .filter(|c| !c.is_ascii_digit() && !".-+".contains(*c))
                .collect()
        };
        let place = format!("{} {}", f.state, f.look);
        // How far past its limit: a contrast is worse the lower it is.
        let over = |got: f32, limit: f32| {
            if got > limit {
                got / limit.max(0.01)
            } else {
                limit / got.max(0.01)
            }
        };
        let same = (self.faults.iter_mut()).find(|o| {
            o.plate == plate && o.rule == f.rule.name && words(&o.what) == words(&f.what)
        });
        if let Some(old) = same {
            old.times += 1;
            if !old.seen_in.contains(&place) {
                old.seen_in.push(place);
            }
            if over(f.got, f.limit) > over(old.got, old.limit) {
                (old.got, old.what, old.state, old.look) = (f.got, f.what, f.state, f.look);
            }
            return;
        }
        self.faults.push(Fault {
            severity: f.rule.severity,
            rule: f.rule.name,
            plate: plate.into(),
            state: f.state,
            look: f.look,
            what: f.what,
            got: f.got,
            limit: f.limit,
            unit: f.rule.unit,
            times: 1,
            seen_in: vec![place],
        });
    }

    pub fn finish(&mut self, lab: &Lab, began: Instant) {
        self.device_tier = format!("{:?}", lab.device());
        self.seconds = began.elapsed().as_secs_f64();
        self.peak_memory_mb = peak();
        self.faults
            .sort_by(|a, b| (a.severity, a.rule, &a.plate).cmp(&(b.severity, b.rule, &b.plate)));
    }

    pub fn failures(&self) -> usize {
        self.faults
            .iter()
            .filter(|f| f.severity == Severity::Fail)
            .count()
    }

    pub fn save(&self, dir: &Path) -> anyhow::Result<()> {
        std::fs::write(dir.join("report.json"), serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    /// At most 40 lines: failures, then warnings; notes stay in the report.
    pub fn print(&self, dir: &Path) {
        const LINES: usize = 38;
        let told: Vec<&Fault> = self
            .faults
            .iter()
            .filter(|f| f.severity != Severity::Note)
            .collect();
        for f in told.iter().take(LINES) {
            println!(
                "{} {:<18} {:<24} {:<22} {} (limit {} {}){}",
                super::word(f.severity),
                f.rule,
                f.plate,
                format!("{} {}", f.state, f.look),
                f.what,
                f.limit,
                f.unit,
                if f.times > 1 {
                    format!(" x{}", f.times)
                } else {
                    String::new()
                }
            );
        }
        if told.len() > LINES {
            println!("... {} more in report.json", told.len() - LINES);
        }
        println!(
            "{}: {} failures, {} warnings; {} rules, {} pictures, {} motions; {:.1} s, {} MB; {}",
            self.widget,
            self.failures(),
            told.len() - self.failures(),
            RULES.len(),
            self.shots.len(),
            self.motions,
            self.seconds,
            self.peak_memory_mb,
            dir.display()
        );
    }
}

/// The most memory this process ever held, MB.
fn peak() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            let line = s.lines().find(|l| l.starts_with("VmHWM:"))?.to_string();
            line.split_whitespace().nth(1)?.parse::<u64>().ok()
        })
        .unwrap_or(0)
        / 1024
}

const STYLE: &str = "<meta charset=utf-8><meta name=viewport content='width=device-width'><style>
body{font:15px/1.5 system-ui;margin:2rem auto;max-width:1500px;padding:0 1rem;background:#f6f6f7;color:#1b1c1f}
h2{margin-top:2.5rem}table{border-collapse:collapse;width:100%}td,th{text-align:left;padding:.3rem .6rem;vertical-align:top}
tr+tr td{border-top:1px solid #ddd}img,video{max-width:100%;display:block}img.z{image-rendering:pixelated}
.two{display:grid;grid-template-columns:1fr 1fr;gap:1rem;margin:.5rem 0 1.5rem}.two>div{background:#fff;padding:.5rem;border-radius:8px;overflow:auto}
.fail{color:#a11616}.warn{color:#8a5a00}.good{color:#12652f}button{font:inherit;padding:.3rem .8rem}
@media(prefers-color-scheme:dark){body{background:#17181b;color:#e8e8ea}.two>div{background:#222429}tr+tr td{border-color:#333}
.fail{color:#ff9a90}.warn{color:#f0c060}.good{color:#7fdc9c}}</style>";

fn text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;")
}

/// The owner's page of one widget: each picture and video beside the earlier check's, and what changed. The earlier
/// pictures are copied in, so the folder stands by itself.
pub fn page(dir: &Path, now: &Report, against: Option<&Path>) -> anyhow::Result<()> {
    let past: Option<Past> = match against {
        None => None,
        Some(before) => {
            let bytes = std::fs::read(before.join("report.json"))
                .map_err(|e| anyhow::anyhow!("no earlier check in {}: {e}", before.display()))?;
            Some(serde_json::from_slice(&bytes)?)
        }
    };
    let mut files: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| (f.ends_with(".png") && !f.contains("-motion")) || f.ends_with(".webm"))
        .collect();
    files.sort();
    if let Some(before) = against {
        std::fs::create_dir_all(dir.join("before"))?;
        for file in &files {
            // A state that is new has no earlier picture.
            let _ = std::fs::copy(before.join(file), dir.join("before").join(file));
        }
    }
    let mut out = format!(
        "<!doctype html><title>{0}</title>{STYLE}<h1>{0}</h1>",
        text(&now.widget)
    );
    if let Some(past) = &past {
        let key = |rule: &str, plate: &str, state: &str| format!("{rule} · {plate} · {state}");
        let old: BTreeMap<String, String> = (past.faults.iter())
            .filter(|f| f.severity == "fail")
            .map(|f| (key(&f.rule, &f.plate, &f.state), f.what.clone()))
            .collect();
        let new: BTreeMap<String, String> = (now.faults.iter())
            .filter(|f| f.severity == Severity::Fail)
            .map(|f| (key(f.rule, &f.plate, &f.state), f.what.clone()))
            .collect();
        write!(
            out,
            "<h2>What changed</h2><p>{} failures before, {} now.</p><table>",
            old.len(),
            new.len()
        )?;
        let empty = String::new();
        for k in old
            .keys()
            .chain(new.keys().filter(|k| !old.contains_key(*k)))
        {
            let (a, b) = (old.get(k), new.get(k));
            let class = match (a, b) {
                (Some(_), None) => "good",
                (None, _) => "fail",
                _ => "warn",
            };
            write!(
                out,
                "<tr class={class}><td>{}<td>{}<td>{}",
                text(k),
                text(a.unwrap_or(&empty)),
                text(b.map_or("fixed", String::as_str))
            )?;
        }
        out += "</table>";
    }
    out += "<h2>Motion</h2><p><button onclick=play(1)>Full speed</button> <button onclick=play(.25)>Quarter speed</button></p>";
    let pair =
        |out: &mut String, file: &str, make: &dyn Fn(&str) -> String| -> anyhow::Result<()> {
            write!(
                out,
                "<h3>{}</h3><div class=two>",
                text(file.rsplit_once('.').map_or(file, |f| f.0))
            )?;
            if against.is_some() {
                let old = if dir.join("before").join(file).exists() {
                    make(&format!("before/{file}"))
                } else {
                    "none".into()
                };
                write!(out, "<div>Before{old}</div>")?;
            }
            write!(
                out,
                "<div>{}{}</div></div>",
                if against.is_some() { "After" } else { "" },
                make(file)
            )?;
            Ok(())
        };
    for file in files.iter().filter(|f| f.ends_with(".webm")) {
        pair(&mut out, file, &|src| {
            format!("<video src='{src}' muted loop playsinline controls></video>")
        })?;
    }
    out += "<h2>Stills</h2>";
    let sheet = |f: &str| f.contains("-still") || f.contains("-zoom");
    for file in files.iter().filter(|f| f.ends_with(".png") && !sheet(f)) {
        pair(&mut out, file, &|src| {
            format!("<img src='{src}' style='zoom:.5'>")
        })?;
    }
    out += "<h2>Close up</h2>";
    for file in files.iter().filter(|f| f.contains("-zoom")) {
        pair(&mut out, file, &|src| format!("<img class=z src='{src}'>"))?;
    }
    out += "<h2>What the check found</h2><table>";
    for f in &now.faults {
        let class = match f.severity {
            Severity::Fail => "fail",
            Severity::Warn => "warn",
            Severity::Note => "",
        };
        write!(
            out,
            "<tr><td class='{class}'>{}<td>{}<td>{} {}<td>{}",
            f.rule,
            text(&f.plate),
            text(&f.state),
            text(&f.look),
            text(&f.what)
        )?;
    }
    out += "</table><script>function play(r){for(const v of document.querySelectorAll('video')){v.currentTime=0;v.playbackRate=r;v.play()}}play(1)</script>";
    std::fs::write(dir.join("review.html"), out)?;
    Ok(())
}

/// A widget of an `--all` run and how its check ended (None: killed or crashed).
pub struct Row {
    pub name: String,
    pub code: Option<i32>,
}

/// The page over all widgets, `summary.json`, and the last lines. Returns the run's exit code: 2 when a check could not
/// run, else 1 when one fails.
pub fn index(out: &Path, rows: &[Row]) -> anyhow::Result<i32> {
    let mut page = format!(
        "<!doctype html><title>Widgets</title>{STYLE}<h1>Widgets</h1><table><tr><th>Widget<th>Failures<th>Warnings<th>Seconds<th>MB<th>Worst"
    );
    let mut summary = Vec::new();
    let (mut failures, mut broken) = (0, Vec::new());
    let mut by_rule: BTreeMap<String, (usize, f32)> = BTreeMap::new();
    for row in rows {
        let report = std::fs::read(out.join(&row.name).join("report.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Past>(&b).ok());
        let Some(report) = report.filter(|_| matches!(row.code, Some(0 | 1))) else {
            broken.push(row.name.clone());
            write!(
                page,
                "<tr><td>{}<td class=fail colspan=5>could not be checked",
                row.name
            )?;
            continue;
        };
        let count = |s: &str| report.faults.iter().filter(|f| f.severity == s).count();
        let (fail, warn) = (count("fail"), count("warn"));
        failures += fail;
        for f in report.faults.iter().filter(|f| f.severity == "fail") {
            let rule = by_rule.entry(f.rule.clone()).or_default();
            rule.0 += 1;
            rule.1 = rule.1.max(if f.got > f.limit { f.got } else { rule.1 });
        }
        let worst: Vec<String> = (report.faults.iter())
            .filter(|f| f.severity == "fail")
            .take(3)
            .map(|f| format!("{}: {} ({})", f.rule, f.what, f.plate))
            .collect();
        write!(
            page,
            "<tr><td><a href='{0}/review.html'>{0}</a><td>{fail}<td>{warn}<td>{1:.0}<td>{2}<td>{3}",
            row.name,
            report.seconds,
            report.peak_memory_mb,
            text(&worst.join("; "))
        )?;
        summary.push(serde_json::json!({
            "widget": row.name, "failures": fail, "warnings": warn,
            "seconds": report.seconds, "peak_memory_mb": report.peak_memory_mb,
        }));
    }
    page += "</table><h2>By rule</h2><table>";
    let mut rules: Vec<_> = by_rule.into_iter().collect();
    rules.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    for (rule, (n, _)) in &rules {
        write!(page, "<tr><td>{rule}<td>{n}")?;
        println!("{n:>5} {rule}");
    }
    page += "</table>";
    std::fs::write(out.join("index.html"), page)?;
    let whole = serde_json::json!({ "widgets": summary, "broken": broken, "by_rule": rules.iter().map(|(r, (n, _))| (r.clone(), *n)).collect::<BTreeMap<_, _>>() });
    std::fs::write(out.join("summary.json"), serde_json::to_vec_pretty(&whole)?)?;
    println!(
        "{} widgets, {failures} failures, not checked: {broken:?}; {}",
        rows.len(),
        out.join("index.html").display()
    );
    Ok(match (broken.is_empty(), failures) {
        (false, _) => 2,
        (true, 0) => 0,
        _ => 1,
    })
}
