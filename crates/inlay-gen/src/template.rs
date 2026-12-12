//! Filling `{name}` holes in a template. A hole alone on its line takes a block: every line of it gets the hole's
//! indentation, and an empty one takes its line away, with one of the blank lines around it. Filled text is never searched for holes, so a spec's strings
//! can hold braces.

pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for line in template.lines() {
        let hole = line.trim_start();
        let indent = &line[..line.len() - hole.len()];
        let block = values.iter().find(|(name, _)| {
            hole.strip_prefix('{')
                .and_then(|rest| rest.strip_suffix('}'))
                == Some(name)
        });
        match block {
            Some((_, block)) => {
                for line in block.lines() {
                    if !line.is_empty() {
                        out += indent;
                        out += line;
                    }
                    out.push('\n');
                }
            }
            None if line.is_empty() && out.ends_with("\n\n") => {}
            None => {
                out += &inline(line, values);
                out.push('\n');
            }
        }
    }
    // As `template`: a final newline only where it has one.
    if !template.ends_with('\n') {
        out.pop();
    }
    out
}

fn inline(line: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find('{') {
        out += &rest[..at];
        rest = &rest[at..];
        let filled = values.iter().find_map(|(name, value)| {
            let after = rest
                .strip_prefix('{')?
                .strip_prefix(name)?
                .strip_prefix('}')?;
            Some((value, after))
        });
        match filled {
            Some((value, after)) => {
                out += value;
                rest = after;
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// Items as a block, one per line or group of lines.
pub fn lines(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().collect::<Vec<_>>().join("\n")
}
