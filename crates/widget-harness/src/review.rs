//! The review page (`--review`): the owner walks every registered widget, approves or declines it with a comment.
//! Verdicts append to `drafts/harness-notes/verdicts.json`; the latest per widget is its state.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::notes;

/// A widget's review state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Pending,
    Approved,
    Declined,
}

/// One line of the verdict log.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub widget: String,
    pub verdict: Verdict,
    pub comment: String,
    pub timestamp: String,
    pub screenshot: Option<String>,
}

/// Widgets the owner passed before the review page existed; seeded into the log once.
const PASSED: [&str; 3] = ["slider", "switch", "glass"];

/// The review's state: verdicts by widget (lower-cased name), which widgets the walk shows, and the comment being
/// written.
pub struct Review {
    pub verdicts: HashMap<String, Verdict>,
    pub filter: Filter,
    pub comment: Comment,
}

/// Which widgets the walk shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// Every widget.
    All,
    /// Widgets whose latest verdict is not approved: declined, or reopened as pending after a fix or a change (F).
    Open,
}

/// The comment box: shown, or being typed into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comment {
    Idle(String),
    Editing(String),
}

impl Comment {
    pub fn text(&self) -> &str {
        match self {
            Comment::Idle(t) | Comment::Editing(t) => t,
        }
    }
}

fn path() -> PathBuf {
    notes::root().join("verdicts.json")
}

fn read() -> Vec<Entry> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write(entries: &[Entry]) -> std::io::Result<()> {
    std::fs::create_dir_all(notes::root())?;
    let text = serde_json::to_string_pretty(entries).map_err(std::io::Error::other)?;
    std::fs::write(path(), text)
}

pub fn now() -> String {
    jiff::Timestamp::now().to_string()
}

impl Review {
    /// Loads the log, seeding the widgets passed before it.
    pub fn load() -> Self {
        let mut entries = read();
        let missing: Vec<&str> = PASSED
            .into_iter()
            .filter(|w| !entries.iter().any(|e| e.widget == *w))
            .collect();
        if !missing.is_empty() {
            entries.extend(missing.into_iter().map(|w| Entry {
                widget: w.into(),
                verdict: Verdict::Approved,
                comment: "Passed by the owner before the review page.".into(),
                timestamp: now(),
                screenshot: None,
            }));
            if let Err(e) = write(&entries) {
                log::warn!("review: could not seed verdicts: {e}");
            }
        }
        let verdicts = entries.into_iter().map(|e| (e.widget, e.verdict)).collect();
        Self {
            verdicts,
            filter: Filter::All,
            comment: Comment::Idle(String::new()),
        }
    }

    /// A widget's state.
    pub fn of(&self, widget: &str) -> Verdict {
        self.verdicts
            .get(widget)
            .copied()
            .unwrap_or(Verdict::Pending)
    }

    /// Whether the walk shows `widget` under the filter.
    pub fn shows(&self, widget: &str) -> bool {
        match self.filter {
            Filter::All => true,
            Filter::Open => self.of(widget) != Verdict::Approved,
        }
    }

    /// Appends `entry` to the log and makes it the widget's state; clears the comment.
    pub fn record(&mut self, entry: Entry) -> std::io::Result<()> {
        let mut entries = read();
        self.verdicts.insert(entry.widget.clone(), entry.verdict);
        entries.push(entry);
        self.comment = Comment::Idle(String::new());
        write(&entries)
    }
}
