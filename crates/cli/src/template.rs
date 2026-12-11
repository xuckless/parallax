//! Generated project files: `{{key}}` templates, escaping for the files values land in, and reading and writing files.

use std::path::Path;

use crate::config::Config;
use crate::error::CliError;

/// `template` with every `{{key}}` replaced by its value in one pass, so a value containing `{{other}}` is never
/// expanded by a later key.
pub fn render(template: &str, vars: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        let Some(close) = after_open.find("}}") else {
            out.push_str(&rest[open..]);
            return out;
        };
        let key = &after_open[..close];
        match vars.iter().find(|(k, _)| *k == key) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&rest[open..open + 2 + close + 2]),
        }
        rest = &after_open[close + 2..];
    }
    out.push_str(rest);
    out
}

/// Text for inside an XML (or HTML) element or attribute.
pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Reads `path`; the error names it.
pub fn read(path: &Path) -> Result<Vec<u8>, CliError> {
    std::fs::read(path).map_err(|source| CliError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes `bytes` to `path`, making its directory first.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    let io = |source| CliError::Io {
        path: path.to_path_buf(),
        source,
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    std::fs::write(path, bytes).map_err(io)
}

/// Removes `dir` if it exists, so a generated tree holds no file from an earlier run.
pub fn clear(dir: &Path) -> Result<(), CliError> {
    match dir.exists() {
        true => std::fs::remove_dir_all(dir).map_err(|source| CliError::Io {
            path: dir.to_path_buf(),
            source,
        }),
        false => Ok(()),
    }
}

/// `app.assets` copied as-is to `to`, every file at its path inside the directory, after clearing `to` (no file from an
/// earlier run stays); without `app.assets` `to` is left alone (Linux's and Windows' `to` is shared by the target
/// directory's apps). Where `to` is, per target (docs/cli.md#assets): iOS the project's `assets/`, which the Xcode
/// build phase copies into the `.app`; Android `src/main/assets/` (the APK's `assets/`); the web `assets/` in the
/// site; macOS `Contents/Resources/assets/`; Linux and Windows `assets/` next to the binary.
pub fn copy_assets(app_dir: &Path, config: &Config, to: &Path) -> Result<(), CliError> {
    let Some(dir) = &config.assets else {
        return Ok(());
    };
    clear(to)?;
    let from = app_dir.join(dir);
    let mut pending = vec![from.clone()];
    while let Some(next) = pending.pop() {
        let io = |source| CliError::Io {
            path: next.clone(),
            source,
        };
        for entry in std::fs::read_dir(&next).map_err(io)? {
            let path = entry.map_err(io)?.path();
            match path.is_dir() {
                true => pending.push(path),
                false => {
                    let inside = path.strip_prefix(&from).unwrap_or(&path);
                    write(&to.join(inside), &read(&path)?)?;
                }
            }
        }
    }
    Ok(())
}

/// The check every target's template test makes: each rendered file has no `{{key}}` left and does not hold `raw` (a
/// value with characters its file must escape) unescaped.
#[cfg(test)]
pub fn assert_filled<'a>(row: &str, files: impl IntoIterator<Item = (&'a str, String)>, raw: &str) {
    for (path, text) in files {
        assert!(!text.contains("{{"), "{row}: {path} keeps a placeholder");
        assert!(!text.contains(raw), "{row}: {path} holds {raw:?} unescaped");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_and_escape_table() {
        // (row name, template, vars, expected)
        type Case<'a> = (&'a str, &'a str, Vec<(&'a str, String)>, &'a str);
        let cases: [Case; 5] = [
            (
                "fills every key",
                "{{a}}-{{b}}-{{a}}",
                vec![("a", "1".into()), ("b", "2".into())],
                "1-2-1",
            ),
            (
                "unknown key stays",
                "{{c}}",
                vec![("a", "1".into())],
                "{{c}}",
            ),
            (
                "escaped value",
                "<s>{{n}}</s>",
                vec![("n", xml_escape("Tom & 'J' <x>"))],
                "<s>Tom &amp; &apos;J&apos; &lt;x&gt;</s>",
            ),
            (
                "value holding another placeholder is not re-expanded",
                "{{a}}-{{b}}",
                vec![("a", "{{b}}".into()), ("b", "secret".into())],
                "{{b}}-secret",
            ),
            (
                "unclosed placeholder stays literal",
                "x{{a",
                vec![("a", "1".into())],
                "x{{a",
            ),
        ];
        for (name, template, vars, want) in cases {
            assert_eq!(render(template, &vars), want, "{name}");
        }
    }
}
