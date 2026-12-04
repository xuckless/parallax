//! The nav's order is guide/llms.txt's: one list for agents and the site. `## Heading` lines start a section;
//! `- [Title](<site>docs/<page>.html)…` lines are guide pages (guide/<page>.md); other links (SKILL.md, the API
//! files, docs.rs) are not pages and the site lists them its own way.

use anyhow::{Context as _, Result};

/// One page in nav order.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    /// The section heading above it; `None` before the first section.
    pub section: Option<String>,
    pub title: String,
    /// The page's name: guide/<stem>.md becomes docs/<stem>.html.
    pub stem: String,
}

impl Entry {
    pub fn html(&self) -> String {
        format!("{}.html", self.stem)
    }

    pub fn source(&self) -> String {
        format!("{}.md", self.stem)
    }
}

/// The guide pages `llms` lists, where `docs_url` is the docs' URL (`https://…/parallax/docs/`).
pub fn parse(llms: &str, docs_url: &str) -> Result<Vec<Entry>> {
    let mut section = None;
    let mut entries = Vec::new();
    for line in llms.lines().map(str::trim) {
        if let Some(heading) = line.strip_prefix("## ") {
            section = Some(heading.to_string());
            continue;
        }
        let Some(link) = line.strip_prefix("- [") else {
            continue;
        };
        let (title, rest) = link
            .split_once("](")
            .with_context(|| format!("llms.txt: not `- [Title](url)`: {line}"))?;
        let Some(stem) = rest
            .strip_prefix(docs_url)
            .and_then(|page| page.split_once(".html)"))
            .map(|(stem, _)| stem)
        else {
            continue;
        };
        entries.push(Entry {
            section: section.clone(),
            title: title.to_string(),
            stem: stem.to_string(),
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCS: &str = "https://x.io/p/docs/";

    #[test]
    fn llms_lists() {
        let entry = |section: Option<&str>, title: &str, stem: &str| Entry {
            section: section.map(str::to_string),
            title: title.to_string(),
            stem: stem.to_string(),
        };
        // (name, llms.txt, pages or None for an error)
        let rows: [(&str, &str, Option<Vec<Entry>>); 4] = [
            ("empty", "# Parallax\n\n> Summary.\n", Some(vec![])),
            (
                "sections, descriptions, other links skipped",
                "# P\n- [Home](https://x.io/p/docs/README.html): start\n## Widgets\n\
                 - [SKILL.md](https://x.io/p/skill.md): rules\n- [Buttons](https://x.io/p/docs/widgets-buttons.html)\n",
                Some(vec![
                    entry(None, "Home", "README"),
                    entry(Some("Widgets"), "Buttons", "widgets-buttons"),
                ]),
            ),
            ("not a link", "- [Broken\n", None),
            ("plain list item", "- words\n", Some(vec![])),
        ];
        for (name, text, expected) in rows {
            assert_eq!(parse(text, DOCS).ok(), expected, "{name}");
        }
    }
}
