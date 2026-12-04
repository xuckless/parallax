//! guide/SUMMARY.md: the nav's order. `# Heading` lines start a section (the first, `# Summary`, is the file's
//! title), `- [Title](page.md)` lines are pages, everything else is ignored.

use anyhow::{Context as _, Result, bail};

/// One page in nav order.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    /// The section heading above it; `None` before the first section.
    pub section: Option<String>,
    pub title: String,
    /// The Markdown file, relative to guide/.
    pub source: String,
}

impl Entry {
    /// The page's HTML file name: README.md is the docs' index.
    pub fn html(&self) -> String {
        match self.source.as_str() {
            "README.md" => "index.html".to_string(),
            source => format!("{}.html", source.trim_end_matches(".md")),
        }
    }
}

pub fn parse(text: &str) -> Result<Vec<Entry>> {
    let mut section = None;
    let mut entries = Vec::new();
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    if lines.next() != Some("# Summary") {
        bail!("SUMMARY.md must start with `# Summary`");
    }
    for line in lines {
        if let Some(heading) = line.strip_prefix("# ") {
            section = Some(heading.to_string());
        } else if let Some(link) = line.strip_prefix("- [") {
            let (title, rest) = link
                .split_once("](")
                .with_context(|| format!("SUMMARY.md: not `- [Title](page.md)`: {line}"))?;
            let source = rest
                .strip_suffix(')')
                .filter(|source| source.ends_with(".md") && !source.contains('/'))
                .with_context(|| format!("SUMMARY.md: a page is a guide/*.md file: {line}"))?;
            entries.push(Entry {
                section: section.clone(),
                title: title.to_string(),
                source: source.to_string(),
            });
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries() {
        let entry = |section: Option<&str>, title: &str, source: &str| Entry {
            section: section.map(str::to_string),
            title: title.to_string(),
            source: source.to_string(),
        };
        // (name, SUMMARY.md, pages or None for an error)
        let rows: [(&str, &str, Option<Vec<Entry>>); 5] = [
            ("empty", "# Summary\n", Some(vec![])),
            (
                "sections",
                "# Summary\n\n- [Intro](README.md)\n\n# Basics\n- [First](first-app.md)\n",
                Some(vec![
                    entry(None, "Intro", "README.md"),
                    entry(Some("Basics"), "First", "first-app.md"),
                ]),
            ),
            ("no title", "- [Intro](README.md)\n", None),
            ("not markdown", "# Summary\n- [Intro](intro.html)\n", None),
            ("subdirectory", "# Summary\n- [Intro](a/intro.md)\n", None),
        ];
        for (name, text, expected) in rows {
            assert_eq!(parse(text).ok(), expected, "{name}");
        }
    }

    #[test]
    fn html_names() {
        for (source, html) in [("README.md", "index.html"), ("first-app.md", "first-app.html")] {
            let entry = Entry {
                section: None,
                title: String::new(),
                source: source.to_string(),
            };
            assert_eq!(entry.html(), html, "{source}");
        }
    }
}
