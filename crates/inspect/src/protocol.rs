// The shape ported from longbridge/nsh crates/nsh-dev/src/protocol.rs @ 138a434c (v0.10.0): tagged JSON messages, a
// protocol version, a token first, one reply per request id, the 64 MB cap. Copyright 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE-APACHE. The messages are Parallax's own.

//! The messages, each one JSON text. A client's first is [`ClientMessage::Attach`] with the token; after
//! [`AppMessage::Attached`] each [`ClientMessage::Request`] gets exactly one [`AppMessage::Reply`] with its id.
//!
//! Every length and place is in logical pixels from the window's top left corner.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The version of these messages; raise it on any change an older end can't read.
pub const PROTOCOL_VERSION: u32 = 2;

/// The longest message either end takes: a screenshot travels inside one.
pub const MAX_FRAME: usize = 64 << 20;

/// The longest first message: whoever sends it has shown no token yet.
pub const MAX_ATTACH_FRAME: usize = 4096;

/// The longest a `wait_for` or `wait_until_idle` may take.
pub const MAX_WAIT_MS: u64 = 60_000;

/// Where a page of the web build connects on its own origin.
pub const PAGE_PATH: &str = "/__parallax/inspect";

/// The `<meta>` the dev server puts its page's token in.
pub const PAGE_TOKEN_META: &str = "parallax-inspect-token";

/// From the client to the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// The first message.
    Attach {
        /// The client's [`PROTOCOL_VERSION`].
        protocol: u32,
        /// The token from the app's session file. A wrong one closes the connection with no answer.
        token: String,
    },
    /// Something to answer or do.
    Request {
        /// Chosen by the client; the reply has it.
        id: u64,
        /// The window ([`WindowInfo::id`]); `None`: the active one, or the only one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window: Option<u64>,
        /// What.
        request: Request,
    },
}

/// From the app to the client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AppMessage {
    /// The token was right.
    Attached {
        /// The app.
        app: AppInfo,
    },
    /// The token was right, but the two can't work together; the connection closes.
    Refused {
        /// Why, and what to do.
        message: String,
    },
    /// The one answer to a request.
    Reply {
        /// The request's.
        id: u64,
        /// What came of it.
        outcome: Outcome,
    },
}

/// A page's first message to the dev server, which then sends it [`ClientMessage::Request`]s.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageHello {
    /// The page's [`PROTOCOL_VERSION`].
    pub protocol: u32,
    /// The token of the page's [`PAGE_TOKEN_META`].
    pub token: String,
}

/// Which app answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    /// Its program's name, or its Android package.
    pub name: String,
    /// `linux`, `macos`, `windows`, `android`, `ios` or `web`.
    pub platform: String,
    /// Its process; the dev server's for the web.
    pub pid: u32,
}

/// What a client asks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Request {
    /// The open windows: a list of [`WindowInfo`].
    Windows,
    /// The semantics tree, or the part of it a selector names: a [`Node`].
    Tree {
        /// Only this node and what is in it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selector: Option<String>,
    },
    /// The stacks' boxes the layout inspector draws: a list of [`LayoutBox`].
    Layout,
    /// The window's pixels: a [`Screenshot`].
    Screenshot,
    /// The last log lines, oldest first: a list of [`LogLine`].
    Logs {
        /// At most this many.
        lines: usize,
    },
    /// How long the last frames took: a [`FrameTimes`].
    FrameTimes,
    /// A click, or a finger's tap on a phone.
    Tap {
        /// Where.
        at: Target,
    },
    /// A finger held past the app's long-press time.
    LongPress {
        /// Where.
        at: Target,
    },
    /// Text typed into what has the focus.
    Type {
        /// What to type; `\n` is the Enter key.
        text: String,
        /// Tapped first, to focus it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        into: Option<Target>,
    },
    /// The wheel turned over a place.
    Scroll {
        /// Where; `None`: the window's middle.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<Target>,
        /// Toward what is further right.
        right: f32,
        /// Toward what is further down.
        down: f32,
    },
    /// The pointer pressed at one place, moved and let go at another.
    Drag {
        /// Where it starts.
        from: Target,
        /// Where it ends.
        to: Target,
    },
    /// A key pressed and let go.
    Key {
        /// As GPUI writes it: `enter`, `ctrl-a`, `shift-tab`.
        key: String,
    },
    /// The system's back.
    Back,
    /// Waits until a selector names something shown, or nothing any more.
    WaitFor {
        /// The selector.
        selector: String,
        /// Until it is gone.
        #[serde(default)]
        gone: bool,
        /// At most this long, [`MAX_WAIT_MS`] at the longest.
        timeout_ms: u64,
    },
    /// Waits until the window has drawn nothing new for a moment.
    WaitUntilIdle {
        /// At most this long, [`MAX_WAIT_MS`] at the longest.
        timeout_ms: u64,
    },
    /// Puts a saved file's content into the running app, all windows: a [`Shown`].
    Change {
        /// What.
        change: Change,
    },
}

/// What `cargo parallax dev` changes in the running app without a compile (docs/cli-dev.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "of", rename_all = "snake_case")]
pub enum Change {
    /// The theme file.
    Theme {
        /// Its path as the person knows it, for the error the app shows.
        file: String,
        /// Its text.
        text: String,
    },
    /// The app's translations, all of them.
    Strings {
        /// Language → key → text.
        strings: BTreeMap<String, BTreeMap<String, String>>,
    },
    /// One picture among the app's assets.
    Picture {
        /// Its path inside the assets.
        path: String,
        /// The file, as base64.
        base64: String,
    },
    /// What is wrong with a file the sender reads itself, for the app to show; `None`: nothing any more.
    Problem {
        /// Its path as the person knows it.
        file: String,
        /// The error.
        problem: Option<String>,
    },
    /// The page loads again, with its new build. The web only.
    ReloadPage,
}

/// A place in the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// The middle of what the selector names, as far as it shows.
    Selector(String),
    /// A point.
    Point(Point),
}

/// A point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// From the left.
    pub x: f32,
    /// From the top.
    pub y: f32,
}

/// `120,48` is a point, anything else a selector.
impl From<&str> for Target {
    fn from(text: &str) -> Self {
        let point = text
            .split_once(',')
            .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)));
        match point {
            Some((x, y)) => Self::Point(Point { x, y }),
            None => Self::Selector(text.to_owned()),
        }
    }
}

/// How a request ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// Answered, or done: an act's value is an [`Acted`].
    Done {
        /// The answer.
        value: serde_json::Value,
    },
    /// Not done.
    Failed {
        /// Why.
        error: Failure,
    },
}

/// Why a request was not done.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Failure {
    /// This app, here and now, can't answer that.
    #[error("{what} is not available: {reason}")]
    NotAvailable {
        /// What was asked.
        what: String,
        /// Why, and what would make it so.
        reason: String,
    },
    /// The selector does not parse.
    #[error("{message}")]
    BadSelector {
        /// What is wrong with it.
        message: String,
    },
    /// The selector names nothing that shows.
    #[error("nothing matches `{selector}`; on screen: {}", on_screen.join(", "))]
    NoMatch {
        /// The selector.
        selector: String,
        /// Selectors of some of what shows.
        on_screen: Vec<String>,
    },
    /// The selector names several.
    #[error("`{selector}` names several; use the one you mean: {}. A selector of what it is in, in front (`role:dialog[Rename] >> {selector}`), works too", matches.join("; "))]
    Ambiguous {
        /// The selector.
        selector: String,
        /// Each match: the selector that picks it, what it is and what it is in.
        matches: Vec<String>,
    },
    /// It is there, but no part of it shows: scrolled out of view.
    #[error("`{selector}` is out of view; scroll it in first")]
    OutOfView {
        /// The selector.
        selector: String,
    },
    /// It did not happen in time.
    #[error("not within {timeout_ms} ms: {what}")]
    TimedOut {
        /// What was waited for.
        what: String,
        /// How long.
        timeout_ms: u64,
    },
    /// No such window, or several and none is active.
    #[error("{message}")]
    NoWindow {
        /// Which there are.
        message: String,
    },
    /// The key does not parse.
    #[error("{message}")]
    BadKey {
        /// Why.
        message: String,
    },
    /// A changed file does not parse; the app keeps the last good one and shows this too.
    #[error("{message}")]
    BadFile {
        /// Why.
        message: String,
    },
    /// Nothing has the focus to take text.
    #[error("no text field has the focus; tap one first, or name it with `into`")]
    NoFocus,
    /// The app ended, or its page went away, before it answered.
    #[error("the app ended before it answered")]
    Gone,
}

/// What an act came to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Acted {
    /// Where the pointer was; `None` for the keyboard and back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Whether an element took it. `false` for a back the app leaves to the system.
    pub handled: bool,
    /// Whether the window stood still afterwards; `false`: something still moves (a spinner, a video).
    pub settled: bool,
}

/// A change that shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    /// From the request's arrival to the end of the first frame drawn with it; `None`: no window drew one within a second
    /// (hidden, or none is open).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_ms: Option<f32>,
}

/// An open window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowInfo {
    /// What a request names it by.
    pub id: u64,
    /// Its title.
    pub title: String,
    /// Whether it has the focus.
    pub active: bool,
    /// Its content's width.
    pub width: f32,
    /// Its content's height.
    pub height: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
}

/// A box.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

impl Rect {
    /// What both cover; `None` when that is nothing.
    pub fn intersect(self, other: Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = (self.x + self.width).min(other.x + other.width) - x;
        let height = (self.y + self.height).min(other.y + other.height) - y;
        (width > 0. && height > 0.).then_some(Rect {
            x,
            y,
            width,
            height,
        })
    }

    /// Its middle.
    pub fn center(self) -> Point {
        Point {
            x: self.x + self.width / 2.,
            y: self.y + self.height / 2.,
        }
    }
}

/// A node of the semantics tree: what a screen reader is told. A field that says nothing is left out.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Node {
    /// What `id:` finds it by: its accessibility id, else its element's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// AccessKit's role: `Button`, `TextInput`, `Label`.
    pub role: String,
    /// Its accessible name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Its value: a field's text (a password's is masked), a text's words, a slider's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// What an empty field shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// More about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Its box, also where it is scrolled out of view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Rect>,
    /// The part of the box that shows; none: out of view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<Rect>,
    /// What assistive technology can do to it: `Click`, `Focus`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    /// What holds now: `focused`, `disabled`, `selected`, `checked`, `expanded`, `collapsed`, …
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state: Vec<String>,
    /// The OS's own view sits here; its own nodes follow as children where the target tells them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub native_view: bool,
    /// What is in it, in reading order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

/// A stack (`VStack`, `HStack`, `Cluster`, `Section`) as the layout inspector draws it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutBox {
    /// Its box.
    pub bounds: Rect,
    /// Its padding: top, right, bottom, left.
    pub padding: [f32; 4],
    /// The room between neighbouring children.
    pub gaps: Vec<Rect>,
    /// Its children.
    pub children: Vec<LayoutChild>,
}

/// A stack's child.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutChild {
    /// Its box.
    pub bounds: Rect,
    /// How far it reaches past the stack's edges; 0: it fits.
    pub overflow: f32,
}

/// A window's pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Screenshot {
    /// In device pixels.
    pub width: u32,
    /// In device pixels.
    pub height: u32,
    /// The PNG file, in base64.
    pub png_base64: String,
}

/// A log line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogLine {
    /// `ERROR`, `WARN`, `INFO`, `DEBUG` or `TRACE`.
    pub level: String,
    /// The module that wrote it.
    pub target: String,
    /// The line.
    pub message: String,
}

/// How a window's last frames went. Durations in milliseconds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct FrameTimes {
    /// How many frames the numbers are of.
    pub frames: usize,
    /// The display's time per frame, where the system tells it.
    pub refresh_ms: Option<f32>,
    /// Half the frames were drawn in this time or less.
    pub draw_p50_ms: f32,
    /// 95 of 100 were.
    pub draw_p95_ms: f32,
    /// The slowest.
    pub draw_max_ms: f32,
    /// Refreshes missed because a frame took too long; `None` where the system does not say when frames are due.
    pub dropped: Option<u64>,
    /// Each frame's drawing time, oldest first.
    pub recent_ms: Vec<f32>,
}
