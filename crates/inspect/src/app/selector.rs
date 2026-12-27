// Ported from longbridge/nsh crates/nsh-testing/src/selector.rs @ 138a434c (v0.10.0). Copyright 2026 Longbridge.
// Apache-2.0, see third_party/nsh/LICENSE-APACHE.
//
// Changed: matches [`Node`]s of the semantics tree (`find`, ours); a role is AccessKit's name in any case. Dropped:
// `view:` (nodes have no public number), `scope` (text spans).

//! What a request names a node with, in Playwright's manner: a matcher, then more after ` >> ` that look inside what the
//! one before matched, and `nth=<n>` picking one of the matches.
//!
//! | Matcher | Matches |
//! |---|---|
//! | `id:<id>` | the node with that accessibility id, else that element id |
//! | `label:<label>`, `label:/<regex>/<flags>` | the node with that accessible name |
//! | `text:<text>`, `text:/<regex>/<flags>` | the innermost node that reads it: its value, its name or, while empty, its placeholder |
//! | `role:<role>`, `role:<role>[<name>]` | a node with that role (`role:button[Save]`), its name (its label, else the texts in it) `<name>` |
//! | anything else | an id, else a label, else a text, as written |
//!
//! A part that starts with a lowercase word and a colon (`[a-z][a-z0-9-]*:`) names a prefix, and one not in `PREFIXES`
//! is an error rather than a text: a prefix added later then never changes what a selector that parses today means. A
//! text, label or id that starts so is written with its prefix, which takes the rest as written (`text:tapped: solo`,
//! `id:row:2`).
//!
//! A regex is written in the syntax of Rust's `regex` crate, which matches in linear time. Its flags `i`, `m` and `s`
//! apply; `u`, `g`, `y` and `d` mean nothing for a match. Hidden nodes match nothing.

use crate::protocol::{Failure, Node};
use regex::Regex;

/// The prefixes a selector's part may start with, in the order errors list
/// them.
const PREFIXES: &[&str] = &["id", "label", "role", "text"];

/// A parsed selector: its parts, in order, and how it was written.
#[derive(Debug, Clone)]
pub(super) struct Selector {
    pub(super) parts: Vec<Part>,
    source: String,
}

/// One part of a selector: what it matches, and which match it keeps.
#[derive(Debug, Clone)]
pub(super) struct Part {
    pub(super) matcher: Matcher,
    pub(super) nth: Option<usize>,
}

#[derive(Debug, Clone)]
pub(super) enum Matcher {
    Id(String),
    Label(TextMatch),
    Text(TextMatch),
    Role {
        role: String,
        name: Option<TextMatch>,
    },
    Any(String),
}

/// A text a matcher wants: exactly (spaces around either aside), or a
/// regex's match.
#[derive(Debug, Clone)]
pub(super) enum TextMatch {
    Exact(String),
    Regex(Regex),
}

impl TextMatch {
    fn parse(s: &str, whole: &str) -> Result<Self, String> {
        let Some(rest) = s.strip_prefix('/') else {
            return Ok(Self::Exact(s.trim().to_owned()));
        };
        let Some(end) = rest.rfind('/') else {
            return Ok(Self::Exact(s.trim().to_owned()));
        };
        let (pattern, flags) = (&rest[..end], &rest[end + 1..]);
        let mut inline = String::new();
        for flag in flags.chars() {
            match flag {
                'i' | 'm' | 's' => inline.push(flag),
                'u' | 'g' | 'y' | 'd' => {}
                other => return Err(format!("`{whole}`: not a regex flag: {other}")),
            }
        }
        let pattern = if inline.is_empty() {
            pattern.to_owned()
        } else {
            format!("(?{inline}){pattern}")
        };
        Regex::new(&pattern)
            .map(Self::Regex)
            .map_err(|e| format!("`{whole}`: {e}"))
    }

    pub(super) fn matches(&self, text: &str) -> bool {
        match self {
            Self::Exact(want) => text.trim() == want,
            Self::Regex(re) => re.is_match(text),
        }
    }
}

impl Selector {
    pub(super) fn parse(s: &str) -> Result<Self, Failure> {
        Self::parse_parts(s).map_err(|message| Failure::BadSelector { message })
    }

    fn parse_parts(s: &str) -> Result<Self, String> {
        if s.trim().is_empty() {
            return Err(format!("`{s}`: an empty selector"));
        }
        let mut parts: Vec<Part> = Vec::new();
        for piece in s.split(" >> ") {
            let piece = piece.trim();
            if piece.is_empty() {
                return Err(format!("`{s}`: an empty selector part"));
            }
            if let Some(n) = piece.strip_prefix("nth=") {
                let n = n
                    .parse()
                    .map_err(|e| format!("`{s}`: `{piece}`: not an index: {e}"))?;
                let last = parts
                    .last_mut()
                    .ok_or_else(|| format!("`{s}`: `nth=` follows what it picks from"))?;
                last.nth = Some(n);
                continue;
            }
            parts.push(Part {
                matcher: Matcher::parse(piece, s)?,
                nth: None,
            });
        }
        Ok(Self {
            parts,
            source: s.to_owned(),
        })
    }

    /// Every node it names, in reading order.
    pub(super) fn find_all<'a>(&self, root: &'a Node) -> Vec<&'a Node> {
        let mut found = vec![root];
        for (depth, part) in self.parts.iter().enumerate() {
            let mut inside = Vec::new();
            for scope in found {
                // The first part looks at the window itself too, a later one only inside what it is in.
                match depth {
                    0 => walk(scope, &mut inside),
                    _ => scope
                        .children
                        .iter()
                        .for_each(|child| walk(child, &mut inside)),
                }
            }
            // Two scopes, one in the other, find the same node twice.
            let mut seen = Vec::<*const Node>::new();
            inside.retain(|node| {
                let new = !seen.contains(&std::ptr::from_ref(*node));
                seen.push(*node);
                new
            });
            found = part.matcher.pick(&inside);
            if let Some(n) = part.nth {
                found = found.get(n).copied().into_iter().collect();
            }
        }
        found
    }

    /// The one node it names.
    pub(super) fn find_one<'a>(&self, root: &'a Node) -> Result<&'a Node, Failure> {
        let selector = self.source.clone();
        match self.find_all(root)[..] {
            [node] => Ok(node),
            [] => Err(Failure::NoMatch {
                selector,
                on_screen: on_screen(root),
            }),
            ref matches => {
                let mut named: Vec<String> = matches
                    .iter()
                    .take(NAMED_ON_SCREEN)
                    .enumerate()
                    .map(|(n, node)| {
                        let holder = match holder(root, node) {
                            Some(holder) => format!(" in `{}`", selector_of(holder)),
                            None => String::new(),
                        };
                        let view = match node.visible {
                            Some(_) => "",
                            None => ", out of view",
                        };
                        format!(
                            "`{selector} >> nth={n}` is {}{holder}{view}",
                            describe(node)
                        )
                    })
                    .collect();
                if matches.len() > named.len() {
                    named.push(format!("{} more", matches.len() - named.len()));
                }
                Err(Failure::Ambiguous {
                    selector,
                    matches: named,
                })
            }
        }
    }
}

/// `node` and everything in it that is not hidden, in reading order.
fn walk<'a>(node: &'a Node, into: &mut Vec<&'a Node>) {
    if node.state.iter().any(|state| state == "hidden") {
        return;
    }
    into.push(node);
    for child in &node.children {
        walk(child, into);
    }
}

/// The most nodes a failed selector's error names.
const NAMED_ON_SCREEN: usize = 24;

/// Selectors of what shows and has a name, for the error of one that matched nothing.
fn on_screen(root: &Node) -> Vec<String> {
    let mut nodes = Vec::new();
    walk(root, &mut nodes);
    nodes
        .into_iter()
        .filter(|node| node.visible.is_some() && (node.label.is_some() || node.id.is_some()))
        .take(NAMED_ON_SCREEN)
        .map(describe)
        .collect()
}

/// The way down from `at` to `node`, both in it; empty when it is not there.
fn way<'a>(at: &'a Node, node: &Node) -> Vec<&'a Node> {
    if std::ptr::eq(at, node) {
        return vec![at];
    }
    let mut way = at
        .children
        .iter()
        .map(|child| way(child, node))
        .find(|way| !way.is_empty())
        .unwrap_or_default();
    if !way.is_empty() {
        way.insert(0, at);
    }
    way
}

/// The nearest thing around `node` that has a name, the window aside.
fn holder<'a>(root: &'a Node, node: &Node) -> Option<&'a Node> {
    let way = way(root, node);
    let (_, around) = way.split_last()?;
    let (_, around) = around.split_first()?;
    around
        .iter()
        .rev()
        .find(|node| node.label.is_some() || node.id.is_some())
        .copied()
}

/// The selector that names a node, though maybe others too.
fn selector_of(node: &Node) -> String {
    let role = node.role.to_lowercase();
    match (&node.label, &node.id) {
        (Some(label), _) => format!("role:{role}[{label}]"),
        (None, Some(id)) => format!("id:{id}"),
        (None, None) => format!("role:{role}"),
    }
}

/// A node as the selector that names it, and where it is.
fn describe(node: &Node) -> String {
    let named = selector_of(node);
    match node.bounds {
        Some(at) => format!("`{named}` at {:.0},{:.0}", at.x, at.y),
        None => format!("`{named}`"),
    }
}

/// What a text reads: its value, its name or, while empty, its placeholder.
fn reads(node: &Node, want: &TextMatch) -> bool {
    let empty = node.value.as_deref().unwrap_or_default().is_empty();
    let placeholder = node.placeholder.as_ref().filter(|_| empty);
    [&node.value, &node.label]
        .into_iter()
        .flatten()
        .chain(placeholder)
        .any(|text| want.matches(text))
}

/// A node's name for `role:<role>[<name>]`: its label, else the texts in it.
fn name(node: &Node) -> String {
    if let Some(label) = &node.label {
        return label.clone();
    }
    let mut inside = Vec::new();
    walk(node, &mut inside);
    let texts: Vec<&str> = inside
        .iter()
        .skip(1)
        .filter_map(|node| node.label.as_deref().or(node.value.as_deref()))
        .collect();
    texts.join(" ")
}

impl Matcher {
    /// The nodes of `nodes` it matches.
    fn pick<'a>(&self, nodes: &[&'a Node]) -> Vec<&'a Node> {
        let keep = |matches: &dyn Fn(&Node) -> bool| -> Vec<&'a Node> {
            nodes.iter().copied().filter(|node| matches(node)).collect()
        };
        match self {
            Self::Id(id) => keep(&|node| node.id.as_deref() == Some(id)),
            Self::Label(want) => keep(&|node| {
                node.label
                    .as_deref()
                    .is_some_and(|label| want.matches(label))
            }),
            Self::Text(want) => keep(&|node| {
                // The innermost: a button reads what the text in it does.
                let mut inside = Vec::new();
                node.children
                    .iter()
                    .for_each(|child| walk(child, &mut inside));
                reads(node, want) && !inside.iter().any(|node| reads(node, want))
            }),
            Self::Role { role, name: want } => keep(&|node| {
                node.role.eq_ignore_ascii_case(role)
                    && want.as_ref().is_none_or(|want| want.matches(&name(node)))
            }),
            Self::Any(text) => {
                let exact = TextMatch::Exact(text.trim().to_owned());
                [
                    Self::Id(text.clone()),
                    Self::Label(exact.clone()),
                    Self::Text(exact),
                ]
                .iter()
                .map(|matcher| matcher.pick(nodes))
                .find(|found| !found.is_empty())
                .unwrap_or_default()
            }
        }
    }

    fn parse(s: &str, whole: &str) -> Result<Self, String> {
        Ok(match s.split_once(':') {
            Some(("id", v)) => Self::Id(v.to_owned()),
            Some(("label", v)) => Self::Label(TextMatch::parse(v, whole)?),
            Some(("text", v)) => Self::Text(TextMatch::parse(v, whole)?),
            Some(("role", v)) => match v.split_once('[') {
                Some((role, name)) => {
                    let name = name
                        .strip_suffix(']')
                        .ok_or_else(|| format!("`{whole}`: `[` without its `]`"))?;
                    Self::Role {
                        role: role.to_owned(),
                        name: Some(TextMatch::parse(name, whole)?),
                    }
                }
                None => Self::Role {
                    role: v.to_owned(),
                    name: None,
                },
            },
            Some((word, _)) if is_prefix_word(word) => {
                return Err(format!(
                    "`{whole}`: unknown selector prefix `{word}:`; known: {}. `text:{s}` matches \
                     it as a text",
                    PREFIXES.join(", ")
                ));
            }
            _ => Self::Any(s.to_owned()),
        })
    }
}

/// Whether `word`, before a part's first colon, has a prefix's shape: a
/// lowercase ASCII letter, then lowercase letters, digits and `-`.
fn is_prefix_word(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
