//! The set of icons a theme holds: the built-in table by default, any name overridable or added with path strings or
//! a 24 x 24 SVG file's elements.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

use gpui::SharedString;

use crate::{
    Error, ICONS,
    path::{Seg, parse_path},
};

/// Parsed drawings: one segment list per stroked path.
pub type Paths = Arc<[Vec<Seg>]>;

/// Name → drawing. [`IconSet::default`] is the built-in Lucide set, every name and alias in [`ICONS`], with the app's
/// own drawings over it. Cloning is cheap (two `Arc`s), so a theme clone never copies the table.
#[derive(Clone, Debug)]
pub struct IconSet {
    /// The app's drawings ([`IconSet::with`], [`IconSet::with_svg`]): they win over a built-in of the same name.
    /// Copied only when a clone that shares it adds one.
    icons: Arc<BTreeMap<SharedString, Paths>>,
    /// One slot per [`ICONS`] row, parsed on first use and kept for every clone of this set; `None` for
    /// [`IconSet::empty`]. Parsing on use keeps a theme build from parsing the 2,500 built-ins up front.
    builtin: Option<Arc<[Builtin]>>,
}

/// A built-in row: its name, and its drawing once something has asked for it (`None` inside: it does not parse).
#[derive(Debug)]
struct Builtin {
    name: SharedString,
    paths: OnceLock<Option<Paths>>,
}

impl Default for IconSet {
    fn default() -> Self {
        Self {
            icons: Arc::default(),
            builtin: Some(
                ICONS
                    .iter()
                    .map(|row| Builtin {
                        name: SharedString::new_static(row.name),
                        paths: OnceLock::new(),
                    })
                    .collect(),
            ),
        }
    }
}

fn parse_all(paths: &[&str]) -> Result<Paths, Error> {
    paths.iter().map(|d| parse_path(d)).collect()
}

impl IconSet {
    /// A set with no icons (an app that ships only its own).
    pub fn empty() -> Self {
        Self {
            icons: Arc::default(),
            builtin: None,
        }
    }

    /// This set with `name` drawn by `paths` (SVG path strings on the 24 grid): replaces the built-in or adds a new name.
    pub fn with(mut self, name: impl Into<SharedString>, paths: &[&str]) -> Result<Self, Error> {
        Arc::make_mut(&mut self.icons).insert(name.into(), parse_all(paths)?);
        Ok(self)
    }

    /// This set with `name` drawn by the shapes of a 24 x 24 SVG file's text ([`parse_svg`]).
    pub fn with_svg(mut self, name: impl Into<SharedString>, svg: &str) -> Result<Self, Error> {
        Arc::make_mut(&mut self.icons).insert(name.into(), parse_svg(svg)?);
        Ok(self)
    }

    /// The drawing named `name`: the app's own, else the built-in (parsed the first time it is asked for).
    pub fn get(&self, name: &str) -> Option<&Paths> {
        if let Some(paths) = self.icons.get(name) {
            return Some(paths);
        }
        let builtin = self.builtin.as_ref()?;
        let i = ICONS.binary_search_by(|row| row.name.cmp(name)).ok()?;
        builtin[i]
            .paths
            .get_or_init(|| {
                parse_all(ICONS[i].paths)
                    .map_err(|error| {
                        log::error!("icons: built-in `{name}` does not parse: {error}")
                    })
                    .ok()
            })
            .as_ref()
    }

    /// Every name, sorted.
    pub fn names(&self) -> impl Iterator<Item = &SharedString> {
        let builtin = self
            .builtin
            .iter()
            .flat_map(|rows| rows.iter().map(|row| &row.name));
        self.icons
            .keys()
            .chain(builtin)
            .collect::<BTreeSet<_>>()
            .into_iter()
    }
}

/// The attribute `key` of an element's attribute text (double or single quoted).
fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = attrs;
    while let Some(at) = rest.find(key) {
        let before_ok = rest[..at]
            .chars()
            .last()
            .is_none_or(|c| c.is_ascii_whitespace());
        let after = rest[at + key.len()..].trim_start();
        if before_ok && let Some(value) = after.strip_prefix('=') {
            let value = value.trim_start();
            let quote = value.chars().next().filter(|q| matches!(q, '"' | '\''))?;
            let body = &value[1..];
            return body.find(quote).map(|end| &body[..end]);
        }
        rest = &rest[at + key.len()..];
    }
    None
}

/// The path data of one shape element, written as the equal path string (`rect` with `rx`/`ry` uses arcs).
fn shape_to_d(element: &'static str, attrs: &str) -> Result<String, Error> {
    let num = |name: &'static str, default: Option<f32>| -> Result<f32, Error> {
        match attr(attrs, name) {
            Some(v) => v.trim().parse().map_err(|_| Error::Attr {
                element,
                attr: name,
            }),
            None => default.ok_or(Error::Attr {
                element,
                attr: name,
            }),
        }
    };
    Ok(match element {
        "path" => attr(attrs, "d")
            .ok_or(Error::Attr { element, attr: "d" })?
            .to_string(),
        "line" => format!(
            "M{} {}L{} {}",
            num("x1", Some(0.))?,
            num("y1", Some(0.))?,
            num("x2", Some(0.))?,
            num("y2", Some(0.))?
        ),
        "polyline" | "polygon" => {
            let points = attr(attrs, "points").ok_or(Error::Attr {
                element,
                attr: "points",
            })?;
            let numbers: Vec<&str> = points
                .split(|c: char| c.is_ascii_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .collect();
            let mut d = String::new();
            for (i, pair) in numbers.chunks(2).enumerate() {
                d += &format!(
                    "{}{} {}",
                    if i == 0 { "M" } else { "L" },
                    pair[0],
                    pair.get(1).unwrap_or(&"0")
                );
            }
            if element == "polygon" {
                d.push('Z');
            }
            d
        }
        "circle" | "ellipse" => {
            let (cx, cy) = (num("cx", Some(0.))?, num("cy", Some(0.))?);
            let rx = if element == "circle" {
                num("r", None)?
            } else {
                num("rx", None)?
            };
            let ry = if element == "circle" {
                rx
            } else {
                num("ry", None)?
            };
            format!(
                "M{} {}a{rx} {ry} 0 1 0 {} 0a{rx} {ry} 0 1 0 {} 0Z",
                cx - rx,
                cy,
                2. * rx,
                -2. * rx
            )
        }
        "rect" => {
            let (x, y) = (num("x", Some(0.))?, num("y", Some(0.))?);
            let (w, h) = (num("width", None)?, num("height", None)?);
            let rx = num("rx", None).or_else(|_| num("ry", Some(0.)))?;
            let ry = num("ry", None).unwrap_or(rx);
            if rx == 0. || ry == 0. {
                format!("M{x} {y}h{w}v{h}h{}Z", -w)
            } else {
                format!(
                    "M{} {y}h{}a{rx} {ry} 0 0 1 {rx} {ry}v{}a{rx} {ry} 0 0 1 {} {ry}h{}a{rx} {ry} 0 0 1 {} {}v{}a{rx} {ry} 0 0 1 {rx} {}Z",
                    x + rx,
                    w - 2. * rx,
                    h - 2. * ry,
                    -rx,
                    -(w - 2. * rx),
                    -rx,
                    -ry,
                    -(h - 2. * ry),
                    -ry
                )
            }
        }
        _ => return Err(Error::Empty),
    })
}

/// Shape elements an icon file may hold; to support another, add its name here and an arm in [`shape_to_d`].
const SHAPES: &[&str] = &[
    "path", "circle", "ellipse", "rect", "line", "polyline", "polygon",
];

/// Parses a 24 x 24 SVG file's text: every `<path d>`, `<circle>`, `<ellipse>`, `<rect>`, `<line>`, `<polyline>` and
/// `<polygon>`, in file order, as one stroked path each. Fills, transforms and styles are ignored: icons are
/// stroke drawings, coloured by [`crate::IconStyle`]. A `viewBox` other than `0 0 24 24` is refused (scale the file first).
pub fn parse_svg(svg: &str) -> Result<Paths, Error> {
    svg_paths(svg)?.iter().map(|d| parse_path(d)).collect()
}

/// The path strings [`parse_svg`] draws, one per shape element in file order, each shape written as the equal path
/// string (the Lucide generator, `crates/icons-gen`, writes the built-in table with it).
pub fn svg_paths(svg: &str) -> Result<Vec<String>, Error> {
    let mut paths = Vec::new();
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        rest = &rest[open + 1..];
        let end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..end];
        let name = tag
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if name == "svg" {
            if let Some(view_box) = attr(tag, "viewBox") {
                let norm = view_box.replace(',', " ");
                let norm = norm.split_whitespace().collect::<Vec<_>>().join(" ");
                if norm != "0 0 24 24" {
                    return Err(Error::NotGrid(view_box.to_string()));
                }
            }
        } else if let Some(&element) = SHAPES.iter().find(|s| **s == name) {
            paths.push(shape_to_d(element, &tag[name.len()..])?);
        }
        rest = &rest[end..];
    }
    if paths.is_empty() {
        return Err(Error::Empty);
    }
    Ok(paths)
}
