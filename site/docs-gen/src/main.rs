//! docs-gen: guide/*.md → the docs section of the GitHub Pages site (docs/docs-site.md).
//!
//! `cargo run -p docs-gen -- --guide guide --demos guide/demos/src --skill skills/parallax/SKILL.md --out <site>
//! --site-url https://xuckless.github.io/parallax/` writes `<site>/docs/` (one HTML page and its Markdown per
//! SUMMARY.md row, CSS, JS, fonts) and, at `<site>/`, `llms.txt`, `llms-full.txt` and `skill.md`. The demos' wasm
//! (`guide-demos`'s pkg/) is copied to `<site>/docs/pkg/` by the Pages workflow.

mod markdown;
mod page;
mod summary;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use syntect::parsing::SyntaxSet;

/// The flags, all required, in usage order. Add a row and a field of [`Args`] for another.
const FLAGS: [&str; 5] = ["--guide", "--demos", "--skill", "--out", "--site-url"];

/// Files written as they are, (path under the site root, bytes). Add a row to ship another asset.
const ASSETS: [(&str, &[u8]); 7] = [
    ("docs/docs.css", include_bytes!("../assets/docs.css")),
    ("docs/docs.js", include_bytes!("../assets/docs.js")),
    ("docs/favicon.svg", include_bytes!("../../../assets/brand/parallax-app-icon.svg")),
    ("docs/fonts/Geist-Regular.ttf", include_bytes!("../../fonts/Geist-Regular.ttf")),
    ("docs/fonts/Geist-Medium.ttf", include_bytes!("../../fonts/Geist-Medium.ttf")),
    ("docs/fonts/GeistMono-Regular.ttf", include_bytes!("../../fonts/GeistMono-Regular.ttf")),
    ("docs/fonts/OFL.txt", include_bytes!("../../fonts/OFL.txt")),
];

struct Args {
    guide: PathBuf,
    demos: PathBuf,
    skill: PathBuf,
    out: PathBuf,
    site_url: String,
}

fn args() -> Result<Args> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| -> Result<String> {
        let at = given.iter().position(|arg| arg == flag);
        at.and_then(|at| given.get(at + 1))
            .cloned()
            .with_context(|| format!("usage: docs-gen {}", FLAGS.map(|f| format!("{f} <…>")).join(" ")))
    };
    let site_url = value("--site-url")?;
    if !site_url.ends_with('/') {
        bail!("--site-url ends with `/`: {site_url}");
    }
    Ok(Args {
        guide: value("--guide")?.into(),
        demos: value("--demos")?.into(),
        skill: value("--skill")?.into(),
        out: value("--out")?.into(),
        site_url,
    })
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    fs::write(path, bytes).with_context(|| format!("cannot write {}", path.display()))
}

/// Every `.rs` file under the demos crate's src/, one string: what demo blocks must quote.
fn demo_source(dir: &Path) -> Result<String> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("cannot list {}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    files.sort();
    files.iter().map(|path| read(path)).collect()
}

fn main() -> Result<()> {
    let args = args()?;
    // The path part of the site's URL: `https://host/parallax/` → `/parallax/`.
    let base = args
        .site_url
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|at| &rest[at..]))
        .with_context(|| format!("--site-url is an absolute URL: {}", args.site_url))?;
    let site = page::Site { url: &args.site_url, base };
    let entries = summary::parse(&read(&args.guide.join("SUMMARY.md"))?)?;
    let syntaxes = SyntaxSet::load_defaults_newlines();
    let demos = demo_source(&args.demos)?;
    let docs = args.out.join("docs");
    let mut full = format!(
        "# Parallax guide (for {}), every page\n\nAI agents: read {}skill.md first.\n",
        page::LINE,
        args.site_url
    );
    for (i, entry) in entries.iter().enumerate() {
        let markdown = read(&args.guide.join(&entry.source))?;
        let rendered = markdown::render(&markdown, &syntaxes, &demos)
            .with_context(|| format!("guide/{}", entry.source))?;
        write(&docs.join(entry.html()), page::html(&rendered, &entries, i, &site).as_bytes())?;
        write(&docs.join(&entry.source), markdown.as_bytes())?;
        full.push_str(&format!("\n---\n\n<!-- {}docs/{} -->\n\n{markdown}", args.site_url, entry.source));
    }
    write(&args.out.join("llms-full.txt"), full.as_bytes())?;
    write(&args.out.join("llms.txt"), read(&args.guide.join("llms.txt"))?.as_bytes())?;
    write(&args.out.join("skill.md"), read(&args.skill)?.as_bytes())?;
    for (path, bytes) in ASSETS {
        write(&args.out.join(path), bytes)?;
    }
    println!("docs-gen: {} pages into {}", entries.len(), docs.display());
    Ok(())
}
