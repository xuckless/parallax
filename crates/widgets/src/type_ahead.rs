//! Type-ahead (WAI-ARIA APG): letters typed quickly form one search that moves the highlight to the next item whose
//! label starts with it. One rule for the menu, the select and combobox list, and the virtual list; only the search
//! window differs, per widget, as data below.

use std::time::Duration;

use web_time::Instant;

/// A menu's search window (Radix's and APG's menus: half a second).
pub const MENU_TIMEOUT: Duration = Duration::from_millis(500);

/// A list box's search window (APG's listbox example; the select and combobox list).
pub const LISTBOX_TIMEOUT: Duration = Duration::from_millis(500);

/// A grid list's search window (React Aria's `TYPEAHEAD_DEBOUNCE_WAIT_MS`; the virtual list).
pub const GRID_LIST_TIMEOUT: Duration = Duration::from_millis(1000);

/// The item a type-ahead `query` lands on, searching from `from`: a new letter starts after the active item (so
/// repeating it cycles), a longer query may stay on it. A query of one repeated letter cycles through the items
/// starting with that letter (APG). Case-insensitive; items whose flag is false (disabled) are skipped.
pub fn type_ahead(labels: &[(&str, bool)], query: &str, from: Option<usize>) -> Option<usize> {
    let query = query.to_lowercase();
    let mut letters = query.chars();
    let first_letter = letters.next()?;
    let repeated = letters.all(|letter| letter == first_letter);
    let (needle, start) = match (query.chars().count(), repeated) {
        (1, _) | (_, true) => (first_letter.to_string(), from.map_or(0, |ix| ix + 1)),
        _ => (query, from.unwrap_or(0)),
    };
    let len = labels.len();
    (0..len)
        .map(|offset| (start + offset) % len)
        .find(|&ix| labels[ix].1 && labels[ix].0.to_lowercase().starts_with(&needle))
}

/// The type-ahead buffer: idle, or a query and when its last letter came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeAhead {
    Idle,
    Typing { query: String, last: Instant },
}

impl TypeAhead {
    /// Adds `text` typed at `now` and returns the query to search: the buffer starts over after a pause longer
    /// than the widget's `window`.
    pub fn push(&mut self, text: &str, now: Instant, window: Duration) -> &str {
        let query = match std::mem::replace(self, TypeAhead::Idle) {
            TypeAhead::Typing { mut query, last } if within(last, now, window) => {
                query.push_str(text);
                query
            }
            TypeAhead::Typing { .. } | TypeAhead::Idle => text.to_owned(),
        };
        *self = TypeAhead::Typing { query, last: now };
        match self {
            TypeAhead::Typing { query, .. } => query,
            TypeAhead::Idle => "",
        }
    }

    /// Whether a search is still running at `now`: a key typed now extends it (a Space then types a space).
    pub fn is_typing(&self, now: Instant, window: Duration) -> bool {
        match self {
            TypeAhead::Typing { last, .. } => within(*last, now, window),
            TypeAhead::Idle => false,
        }
    }
}

fn within(last: Instant, now: Instant, window: Duration) -> bool {
    now.duration_since(last) <= window
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_ahead_rows() {
        let labels = [
            ("Apple", true),
            ("Apricot", true),
            ("Banana", true),
            ("Blueberry", false),
            ("Cherry", true),
            ("avocado", true),
        ];
        #[rustfmt::skip]
        let rows: &[(&str, &str, Option<usize>, Option<usize>)] = &[
            ("a letter finds the first match", "b", None, Some(2)),
            ("matching ignores case", "C", None, Some(4)),
            ("a letter starts after the active option", "a", Some(0), Some(1)),
            ("repeating a letter cycles and wraps", "aaa", Some(5), Some(0)),
            ("a longer query may stay on the active option", "apr", Some(1), Some(1)),
            ("a longer query", "av", Some(0), Some(5)),
            ("disabled options are skipped", "bl", None, None),
            ("no match", "z", Some(0), None),
            ("an empty query", "", Some(0), None),
        ];
        for (name, query, from, found) in rows {
            assert_eq!(type_ahead(&labels, query, *from), *found, "{name}");
        }
        assert_eq!(type_ahead(&[], "a", None), None, "an empty list");
    }

    /// The buffer per widget window: (name, window, text, typed at ms, query after).
    #[test]
    fn type_ahead_buffer_starts_over_after_a_pause() {
        let start = Instant::now();
        let rows = [
            ("list box: first letter", LISTBOX_TIMEOUT, "a", 0, "a"),
            (
                "list box: within the window",
                LISTBOX_TIMEOUT,
                "p",
                300,
                "ap",
            ),
            (
                "list box: at the window's edge",
                LISTBOX_TIMEOUT,
                "r",
                800,
                "apr",
            ),
            ("list box: after a pause", LISTBOX_TIMEOUT, "b", 1400, "b"),
            ("grid list: first letter", GRID_LIST_TIMEOUT, "c", 0, "c"),
            (
                "grid list: within a second",
                GRID_LIST_TIMEOUT,
                "h",
                900,
                "ch",
            ),
            (
                "grid list: after a second",
                GRID_LIST_TIMEOUT,
                "e",
                2000,
                "e",
            ),
        ];
        let mut buffer = TypeAhead::Idle;
        for (name, window, text, at_ms, query) in rows {
            if at_ms == 0 {
                buffer = TypeAhead::Idle;
            }
            let now = start + Duration::from_millis(at_ms);
            assert_eq!(buffer.push(text, now, window), query, "{name}");
        }
        let after = |ms: u64| start + Duration::from_millis(2000 + ms);
        // (name, window, ms after the last letter, still typing)
        let typing = [
            (
                "grid list: at the window's edge",
                GRID_LIST_TIMEOUT,
                1000,
                true,
            ),
            (
                "grid list: the search ended",
                GRID_LIST_TIMEOUT,
                1001,
                false,
            ),
            ("list box: the search ended", LISTBOX_TIMEOUT, 501, false),
        ];
        for (name, window, ms, expected) in typing {
            assert_eq!(buffer.is_typing(after(ms), window), expected, "{name}");
        }
        assert!(!TypeAhead::Idle.is_typing(start, MENU_TIMEOUT), "idle");
    }
}
