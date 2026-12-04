//! The guide's ```rust demo=<id>``` blocks and src/lib.rs say the same thing (guide/README.md, Live demos).
//! One row of checks per block: its signature is the guide's, its id is unique, and `pub ` + the block is in lib.rs
//! verbatim. And the reverse: every `pub fn demo_*` in lib.rs has a block.

#![allow(clippy::unwrap_used, clippy::panic)] // tests may unwrap (AGENTS.md, Errors)

use std::{collections::BTreeMap, fs, path::Path};

/// (id, block text, page) for every demo block under guide/*.md.
fn blocks(guide: &Path) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    let mut pages: Vec<_> = fs::read_dir(guide)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    pages.sort();
    for page in pages
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
    {
        let text = fs::read_to_string(page).unwrap();
        let mut open: Option<(String, Vec<&str>)> = None;
        for line in text.lines() {
            match (&mut open, line) {
                (None, l) if l.starts_with("```rust demo=") => {
                    open = Some((l["```rust demo=".len()..].trim().to_string(), Vec::new()));
                }
                (Some((id, body)), "```") => {
                    let name = page.file_name().unwrap().to_string_lossy().to_string();
                    found.push((id.clone(), body.join("\n") + "\n", name));
                    open = None;
                }
                (Some((_, body)), l) => body.push(l),
                (None, _) => {}
            }
        }
        assert!(
            open.is_none(),
            "{}: a demo block is never closed",
            page.display()
        );
    }
    found
}

#[test]
fn every_demo_block_matches_the_crate() {
    let guide = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let source =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs")).unwrap();
    let found = blocks(&guide);
    assert!(!found.is_empty(), "no demo blocks found under guide/");
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for (id, block, page) in &found {
        let name = format!("demo_{id}");
        let first = block.lines().next().unwrap_or("");
        let window = ["window", "_window"].map(|w| format!("fn {name}({w}: &mut Window, "));
        let signature_ok = window.iter().any(|w| {
            ["cx", "_cx"]
                .iter()
                .any(|c| first == format!("{w}{c}: &mut App) -> impl IntoElement {{"))
        });
        assert!(
            signature_ok,
            "{page}: demo={id}: the first line is not the guide's signature: {first}"
        );
        if let Some(other) = seen.insert(id.clone(), page.clone()) {
            panic!("{page}: demo={id} is already used in {other}");
        }
        assert!(
            source.contains(&format!("pub {block}")),
            "{page}: demo={id} differs from guide/demos/src/lib.rs"
        );
    }
    for line in source.lines().filter(|l| l.starts_with("pub fn demo_")) {
        let id = line["pub fn demo_".len()..].split('(').next().unwrap();
        assert!(
            seen.contains_key(id),
            "lib.rs has demo_{id} but no guide page has demo={id}"
        );
    }
}
