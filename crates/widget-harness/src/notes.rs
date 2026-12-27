//! The owner's marks and comments: kept per widget in drafts/harness-notes/<widget>/canvas.json across relaunches,
//! and sent as notes.json plus shot.png into drafts/harness-notes/<widget>/<timestamp>/.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A point relative to the widget's top-left, logical px.
pub type Pt = (f32, f32);

/// One mark on the canvas.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Mark {
    Line { from: Pt, to: Pt },
    Rect { from: Pt, to: Pt },
    Circle { centre: Pt, edge: Pt },
    Arrow { from: Pt, to: Pt },
    Free { points: Vec<Pt> },
    Text { at: Pt, text: String },
}

/// A ruler guide, relative to the widget's top-left.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Guide {
    /// A vertical line at x.
    Vertical(f32),
    /// A horizontal line at y.
    Horizontal(f32),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Canvas {
    pub marks: Vec<Mark>,
    pub guides: Vec<Guide>,
}

/// drafts/harness-notes/ in the checkout the harness was built from.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../drafts/harness-notes")
}

fn canvas_path(widget: &str) -> PathBuf {
    root().join(widget).join("canvas.json")
}

pub fn load(widget: &str) -> Canvas {
    std::fs::read_to_string(canvas_path(widget))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(widget: &str, canvas: &Canvas) {
    let path = canvas_path(widget);
    let written = std::fs::create_dir_all(root().join(widget)).and_then(|()| {
        std::fs::write(
            &path,
            serde_json::to_string_pretty(canvas).unwrap_or_default(),
        )
    });
    if let Err(error) = written {
        log::warn!("harness: cannot save {}: {error}", path.display());
    }
}

/// What a send writes besides the marks.
#[derive(Serialize)]
pub struct Sent<'a> {
    pub widget: &'a str,
    pub frame: Option<f64>,
    pub time: Option<f64>,
    pub recording: Option<&'a str>,
    pub value: String,
    pub tuning: String,
    pub marks: &'a [Mark],
    pub comments: Vec<&'a str>,
    pub guides: &'a [Guide],
    pub sent_at: String,
}

/// Now, for a file name: to the millisecond, so two sends in one second don't share it.
pub fn stamp() -> String {
    jiff::Timestamp::now()
        .strftime("%Y%m%d-%H%M%S%.3f")
        .to_string()
}

/// Writes notes.json and shot.png into a new timestamped folder; returns it.
pub fn send(sent: &Sent, shot: Option<&image::RgbaImage>) -> std::io::Result<PathBuf> {
    let dir = root().join(sent.widget).join(stamp());
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("notes.json"),
        serde_json::to_string_pretty(sent).map_err(std::io::Error::other)?,
    )?;
    if let Some(shot) = shot {
        shot.save(dir.join("shot.png"))
            .map_err(std::io::Error::other)?;
    }
    Ok(dir)
}
