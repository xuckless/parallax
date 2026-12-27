//! Addresses as data: which page an address shows, and which address a page has.

use std::str::FromStr;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::Error;

/// What a name or value keeps as it is in an address: JavaScript's `encodeURIComponent`.
const ENCODED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

/// The most pages [`PageRow::over`] puts under one: a chain that leads back to itself ends here.
const MAX_UNDER: usize = 16;

/// The values in an address by name: the pattern's `{name}`s and the query's. From a link they are whatever its
/// author wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageValues(Vec<(String, String)>);

impl PageValues {
    /// No values: the page of a pattern without any.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `name`: it fills the pattern's `{name}`, or else joins the query.
    pub fn with(mut self, name: &str, value: impl ToString) -> Self {
        self.0.push((name.to_owned(), value.to_string()));
        self
    }

    /// [`Self::with`] when there is a value.
    pub fn with_optional(self, name: &str, value: Option<impl ToString>) -> Self {
        match value {
            Some(value) => self.with(name, value),
            None => self,
        }
    }

    /// The value of `name`, if the address has one that parses as `T`. The pattern's come before the query's.
    pub fn get<T: FromStr>(&self, name: &str) -> Option<T> {
        self.0
            .iter()
            .find(|(have, _)| have == name)
            .and_then(|(_, value)| value.parse().ok())
    }
}

/// One kind of page: its address's pattern, and the page to its values and back.
///
/// ```ignore
/// PageRow::new(
///     "/notes/{id}",
///     |values| Some(Page::Note { id: values.get("id")? }),
///     |page| match page {
///         Page::Note { id } => Some(PageValues::new().with("id", id)),
///         _ => None,
///     },
/// )
/// .over(|_| Page::Home)
/// ```
pub struct PageRow<P> {
    pattern: &'static str,
    page: fn(&PageValues) -> Option<P>,
    values: fn(&P) -> Option<PageValues>,
    over: Option<fn(&P) -> P>,
}

impl<P> PageRow<P> {
    /// A row for `pattern`: `/notes`, `/notes/{id}` (one part of the path) or `/files/{*path}` (all that is left).
    /// `page` answers `None` for values that are no page, `values` for a page that is another row's.
    pub const fn new(
        pattern: &'static str,
        page: fn(&PageValues) -> Option<P>,
        values: fn(&P) -> Option<PageValues>,
    ) -> Self {
        Self {
            pattern,
            page,
            values,
            over: None,
        }
    }

    /// The page under this one when it is opened from nothing (`go`, a link), so back leads there. go_router reads it
    /// from its nested routes. Without it the page opens alone.
    pub const fn over(mut self, over: fn(&P) -> P) -> Self {
        self.over = Some(over);
        self
    }
}

/// An app's pages: a row per kind of page, and the page an address no row knows shows.
pub struct PageTable<P> {
    rows: Vec<PageRow<P>>,
    /// Each row's pattern → its index.
    patterns: matchit::Router<usize>,
    unknown: fn(&str) -> P,
}

impl<P: Clone + PartialEq> PageTable<P> {
    /// A table of `rows`, in any order. `unknown` makes the page for an address that is no page's (go_router's
    /// `errorBuilder`). Fails when two patterns match the same addresses.
    pub fn new(
        rows: impl IntoIterator<Item = PageRow<P>>,
        unknown: fn(&str) -> P,
    ) -> Result<Self, Error> {
        let rows = Vec::from_iter(rows);
        let mut patterns = matchit::Router::new();
        for (index, row) in rows.iter().enumerate() {
            patterns
                .insert(encoded_pattern(row.pattern), index)
                .map_err(|reason| Error::Pattern {
                    pattern: row.pattern,
                    reason: reason.to_string(),
                })?;
        }
        Ok(Self {
            rows,
            patterns,
            unknown,
        })
    }

    /// The page at `path` (`/notes/3?edit=true`), or `None` when no row knows it.
    pub fn parse(&self, path: &str) -> Option<P> {
        let (path, query) = split(path);
        let path = canonical_path(path)?;
        let found = self.patterns.at(&path).ok()?;
        let mut values = PageValues::new();
        for (name, value) in found.params.iter() {
            values = values.with(name, decoded(value)?);
        }
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            // A form writes a space as `+`, as `URLSearchParams` does.
            let [name, value] = [name, value].map(|text| decoded(&text.replace('+', " ")));
            values = values.with(&name?, value?);
        }
        (self.rows[*found.value].page)(&values)
    }

    /// The address of `page`. A page no row writes has none of its own (the unknown page): it is logged, and gets `/`.
    /// So does one with a value its pattern can't hold (empty, `.` or `..` in the path, which a browser rewrites).
    pub fn path(&self, page: &P) -> String {
        let written = self
            .row_of(page)
            .and_then(|(row, values)| written(row.pattern, values));
        written.unwrap_or_else(|| {
            log::error!("a page has no address: no row writes it, or a value in its path is empty");
            "/".to_owned()
        })
    }

    /// The page at `path` and its address, the unknown page's being `path` itself.
    pub(crate) fn open(&self, path: &str) -> (P, String) {
        match self.parse(path) {
            Some(page) => {
                let path = self.path(&page);
                (page, path)
            }
            None => self.unknown(path),
        }
    }

    pub(crate) fn unknown(&self, path: &str) -> (P, String) {
        let (path, query) = split(path);
        // One that is not even text has no address to keep.
        let mut address = canonical_path(path).unwrap_or_else(|| "/".to_owned());
        if !query.is_empty() {
            address = format!("{address}?{query}");
        }
        ((self.unknown)(&address), address)
    }

    /// The pages under `page`, bottom first ([`PageRow::over`]).
    pub(crate) fn under(&self, page: &P) -> Vec<P> {
        let mut pages = vec![page.clone()];
        while pages.len() <= MAX_UNDER
            && let Some(below) = pages
                .last()
                .and_then(|top| self.row_of(top)?.0.over.map(|over| over(top)))
            && !pages.contains(&below)
        {
            pages.push(below);
        }
        pages.reverse();
        pages.pop();
        pages
    }

    fn row_of(&self, page: &P) -> Option<(&PageRow<P>, PageValues)> {
        self.rows
            .iter()
            .find_map(|row| (row.values)(page).map(|values| (row, values)))
    }
}

/// An address's path and query; a fragment is no part of a page's address.
fn split(address: &str) -> (&str, &str) {
    let address = address.split('#').next().unwrap_or_default();
    address.split_once('?').unwrap_or((address, ""))
}

fn decoded(text: &str) -> Option<String> {
    Some(percent_decode_str(text).decode_utf8().ok()?.into_owned())
}

fn encoded(text: &str) -> String {
    utf8_percent_encode(text, ENCODED).to_string()
}

/// `path` in the one form patterns are matched in: a slash before each part and none at the end (go_router's
/// `canonicalUri`), each part encoded one way. `None` when it holds `.` or `..`, or is not UTF-8.
fn canonical_path(path: &str) -> Option<String> {
    let mut canonical = String::new();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        let part = decoded(part)?;
        if matches!(&*part, "." | "..") {
            return None;
        }
        canonical.push('/');
        canonical.push_str(&encoded(&part));
    }
    if canonical.is_empty() {
        canonical.push('/');
    }
    Some(canonical)
}

/// `pattern` with its own text encoded as [`canonical_path`] encodes an address; parts with a `{name}` stay.
fn encoded_pattern(pattern: &str) -> String {
    let parts = pattern.split('/').map(|part| match part.contains('{') {
        true => part.to_owned(),
        false => encoded(part),
    });
    parts.collect::<Vec<_>>().join("/")
}

/// go_router's `patternToPath`, with the values the pattern does not name as the query. `None` when one it names is
/// missing or can't stand in a path.
fn written(pattern: &str, PageValues(mut values): PageValues) -> Option<String> {
    let mut path = String::new();
    let pattern = encoded_pattern(pattern);
    let mut rest = &*pattern;
    while let Some((text, after)) = rest.split_once('{') {
        let (name, after) = after.split_once('}')?;
        path.push_str(text);
        let (name, all_that_is_left) = match name.strip_prefix('*') {
            Some(name) => (name, true),
            None => (name, false),
        };
        let index = values.iter().position(|(have, _)| have == name)?;
        let (_, value) = values.remove(index);
        let parts = match all_that_is_left {
            true => value.split('/').collect(),
            false => vec![&*value],
        };
        if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
            return None;
        }
        path.push_str(&parts.into_iter().map(encoded).collect::<Vec<_>>().join("/"));
        rest = after;
    }
    path.push_str(rest);
    let query = values
        .iter()
        .map(|(name, value)| format!("{}={}", encoded(name), encoded(value)))
        .collect::<Vec<_>>()
        .join("&");
    if !query.is_empty() {
        path = format!("{path}?{query}");
    }
    Some(path)
}
