//! The agent skill on the site: skills/parallax/SKILL.md as `skill.md` and the notes it links to under `skill/`. The
//! files link to each other, the guide and the repo by relative path, which only works in the repo, so every link
//! becomes a full URL.

use std::path::{Component, Path, PathBuf};

use crate::markdown::REPO_BLOB;

/// The skill's `*.md` files, (path in the skill's directory, path under the site root), SKILL.md included.
pub fn files(dir: &Path) -> std::io::Result<Vec<(PathBuf, PathBuf)>> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(next) = open.pop() {
        for entry in std::fs::read_dir(next)? {
            let path = entry?.path();
            if path.is_dir() {
                open.push(path);
            } else if path.extension().is_some_and(|ext| ext == "md")
                && let Ok(inside) = path.strip_prefix(dir)
            {
                found.push((inside.to_path_buf(), on_site(inside)));
            }
        }
    }
    found.sort();
    Ok(found)
}

fn on_site(inside: &Path) -> PathBuf {
    if inside == Path::new("SKILL.md") {
        "skill.md".into()
    } else {
        Path::new("skill").join(inside)
    }
}

/// `markdown` with its relative links made absolute. `dir` is the skill's directory in the repo (`skills/parallax`),
/// `inside` the file's path in it. Skill files write `](` only for links, in code blocks too.
pub fn absolute_links(markdown: &str, dir: &Path, inside: &Path, site_url: &str) -> String {
    let mut parts = markdown.split("](");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        out.push_str("](");
        match part.split_once(')') {
            Some((link, rest)) if !link.contains("://") && !link.starts_with('#') => {
                let from = dir.join(inside).with_file_name(link);
                out.push_str(&url(&repo_path(&from), dir, site_url));
                out.push(')');
                out.push_str(rest);
            }
            _ => out.push_str(part),
        }
    }
    out
}

/// `skills/parallax/app/../SKILL.md` → `skills/parallax/SKILL.md`.
fn repo_path(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            Component::Normal(_) | Component::RootDir | Component::Prefix(_) => clean.push(part),
        }
    }
    clean
}

/// Skill files and guide pages are on the site (as Markdown); the rest of the repo is on GitHub.
fn url(path: &Path, dir: &Path, site_url: &str) -> String {
    if let Ok(inside) = path.strip_prefix(dir) {
        return format!("{site_url}{}", on_site(inside).display());
    }
    match path.strip_prefix("guide") {
        Ok(page) => format!("{site_url}docs/{}", page.display()),
        Err(_) => format!("{REPO_BLOB}{}", path.display()),
    }
}
