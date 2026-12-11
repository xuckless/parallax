//! Video posts: the OS's own player in a `NativeView` cutout (docs/native-views-guide.md), with GPUI's overlays
//! (remaining time or LIVE, mute, progress) over the hole. One file per player, picked by target below: AVPlayer in an
//! AVPlayerLayer on iOS and macOS, MediaPlayer on a SurfaceControl on Android, each playing the progressive MP4 of the
//! first codec the device decodes in hardware (AV1, HEVC, H.264), and a `<video>` with AV1 then HEVC then H.264
//! `<source>`s on the web. Linux, Windows and a player that fails show the poster with a play glyph. The HLS master is
//! the ladder's index (and what a streaming server would hand AVPlayer); no player reads it from local files.
//!
//! Like X's feed: a video plays muted when at least half of it shows, pauses when it doesn't, and one plays at a time
//! (`Stage`); tap opens the media viewer. With data saver on (Settings) the feed never plays (poster only) and every
//! player takes the lowest rung.
//!
//! The files are `assets/video/` (made by tools/encode-video.sh), shipped by `app.assets` (docs/cli-assets.md). Any
//! file in `assets/` is found at run time with [`asset`]: iOS and macOS in the bundle's `Resources/assets/`, Android
//! at that path in the APK's `assets/` (open it through the Activity's `AssetManager`, e.g. `openFd`), the web at the
//! relative URL, Linux and Windows next to the binary (a plain `cargo run`: the crate's `assets/`). The pictures can
//! ship the same way.
//!
//! For the media viewer: [`viewer`]`(id, clip, window, cx) -> AnyElement` fills its parent with the clip at 4:5,
//! playing with sound whatever shows; tap pauses and plays. The feed's tile is [`player`].

#[cfg_attr(any(target_os = "macos", target_os = "ios"), path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_family = "wasm", path = "web.rs")]
#[cfg_attr(
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_family = "wasm"
    )),
    path = "poster.rs"
)]
mod native;

use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc, time::Duration};

use parallax::gpui::{
    AnyElement, App, Bounds, Context, ElementId, EntityId, FontWeight, Hsla, Image, ImageFormat,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Pixels, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Task, Window, canvas, div, img,
    prelude::FluentBuilder as _, px, relative, rgb,
};
use parallax::icons::icon;
use parallax::widgets::{Root, Text};

use crate::art::Picture;
use crate::data::Clip;
use crate::nav::{self, Route};
use crate::state::Paraphrase;
use crate::theme::Palette;

/// The poster frame (an SDR AVIF; GPUI's decoder finds AVIF by its bytes, whatever `ImageFormat` says).
const POSTER: &[u8] = include_bytes!("../../assets/video/poster.avif");
/// The poster's BlurHash: its average colour fills the tile until the poster decodes.
const POSTER_BLURHASH: &str = include_str!("../../assets/video/poster.blurhash");

// Linux and Windows have no player (poster.rs): only the players read the ladder.
#[cfg_attr(
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_family = "wasm"
    )),
    allow(dead_code, reason = "no player on this target reads the ladder")
)]
mod ladder;

pub use ladder::Want;

/// The clip's poster frame as a picture (decoded by GPUI when first drawn).
pub fn poster() -> Picture {
    Picture::upload(
        Arc::new(Image::from_bytes(ImageFormat::Png, POSTER.to_vec())),
        4. / 5.,
    )
}

/// Where the app's `assets/` file `path` is at run time (module docs): a file path, or on the web a URL.
pub fn asset(path: &str) -> PathBuf {
    native::asset_root()
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .join(path)
}

/// A player that could not start: the tile shows the poster instead.
#[derive(Debug)]
pub enum Error {
    /// This target has no player here (Linux, Windows, Android before API 29).
    Unsupported(&'static str),
    /// The OS refused: its message.
    #[cfg_attr(
        not(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "android",
            target_family = "wasm"
        )),
        allow(dead_code, reason = "only a player makes it")
    )]
    Platform(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unsupported(what) => write!(f, "no video player: {what}"),
            Error::Platform(message) => write!(f, "the video player failed: {message}"),
        }
    }
}

/// Where the native player has got to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    /// Its first frame is on screen: the poster over it can go.
    pub ready: bool,
    /// Seconds into the clip.
    pub at: f32,
}

/// Which video plays: X plays one at a time. Shared by every clip of the store (data.rs makes one), so it lives as
/// long as the world; the player holding it is the one that plays.
#[derive(Clone, Default)]
pub struct Stage(Rc<Cell<Option<EntityId>>>);

impl Stage {
    /// Takes the stage if it is free (or already `id`'s).
    fn claim(&self, id: EntityId) -> bool {
        let free = self.0.get().is_none_or(|holder| holder == id);
        if free {
            self.0.set(Some(id));
        }
        free
    }

    /// The media viewer takes it from whoever holds it.
    fn take(&self, id: EntityId) {
        self.0.set(Some(id));
    }

    fn release(&self, id: EntityId) {
        if self.0.get() == Some(id) {
            self.0.set(None);
        }
    }
}

/// Where a player sits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Feed,
    Viewer,
}

struct ModeRow {
    /// Starts muted (the feed, as X) or with sound (the viewer).
    muted: bool,
    /// How often the overlays re-read the player's time while it plays.
    tick: Duration,
    /// The share of the tile that must show for it to play.
    show: f32,
    /// The widest the tile gets, in logical px: the rung is picked for it.
    width: Option<f32>,
}

/// Per mode. To add a mode: a variant and its row.
const fn row(mode: Mode) -> ModeRow {
    match mode {
        Mode::Feed => ModeRow {
            muted: true,
            tick: Duration::from_millis(1000),
            show: 0.5,
            width: Some(600.),
        },
        Mode::Viewer => ModeRow {
            muted: false,
            tick: Duration::from_millis(100),
            show: 0.,
            width: None,
        },
    }
}

/// A video post's player filling its parent (the feed's media tile); `id` keys it.
pub fn player(id: impl Into<ElementId>, clip: &Clip, _: &mut Window, _: &mut App) -> AnyElement {
    Video {
        id: id.into(),
        clip: clip.clone(),
        mode: Mode::Feed,
    }
    .into_any_element()
}

/// The media viewer's player: the clip at 4:5 filling its parent's height or width, with sound, playing whatever
/// shows (it takes the stage from the feed); tap pauses and plays.
pub fn viewer(id: impl Into<ElementId>, clip: &Clip, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .max_w_full()
                .max_h_full()
                .h_full()
                .aspect_ratio(4. / 5.)
                .child(Video {
                    id: id.into(),
                    clip: clip.clone(),
                    mode: Mode::Viewer,
                }),
        )
        .into_any_element()
}

#[derive(IntoElement)]
struct Video {
    id: ElementId,
    clip: Clip,
    mode: Mode,
}

/// The player's lifecycle on this tile.
enum State {
    /// No player: none on this target, it failed (logged once), or data saver keeps the feed still.
    Poster,
    /// The OS's player in its cutout.
    Native { native: native::Native, play: Play },
}

/// Transitions: `Player::seen` (state × wanted → next) and `Player::toggle_play` (the viewer's tap).
enum Play {
    /// Stopped because it doesn't show enough, or another clip has the stage.
    Paused,
    /// Playing; the task re-renders the overlays every `ModeRow::tick`.
    Playing(#[allow(dead_code, reason = "held, not read: dropping it stops the ticks")] Task<()>),
    /// The person paused it (the viewer's tap): showing doesn't restart it, only another tap.
    Held,
}

struct Player {
    me: EntityId,
    clip: Clip,
    mode: Mode,
    state: State,
    muted: bool,
    /// Drawn since the last tick. A feed player that wasn't (its page is covered, or popped and kept) stops as if
    /// scrolled away; prepaint only runs for what's on screen, so this is the one signal for it.
    drawn: bool,
}

impl Player {
    fn new(clip: Clip, mode: Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let row = row(mode);
        let saver = app(window, cx).is_some_and(|app| app.read(cx).prefs.data_saver);
        let viewport = window.viewport_size().width.as_f32();
        let want = Want {
            width: row.width.map_or(viewport, |w| w.min(viewport)) * window.scale_factor(),
            lowest: saver,
        };
        let state = match (mode, saver) {
            (Mode::Feed, true) => State::Poster,
            _ => match native::Native::new(want, row.muted, window, cx) {
                Ok(native) => State::Native {
                    native,
                    play: Play::Paused,
                },
                Err(error) => {
                    log::warn!("paraphrase: video: {error}");
                    State::Poster
                }
            },
        };
        Player {
            me: cx.entity_id(),
            clip,
            mode,
            state,
            muted: row.muted,
            drawn: false,
        }
    }

    /// A frame showed `share` of the tile: play or pause by the mode's rule and the stage.
    fn seen(&mut self, share: f32, cx: &mut Context<Self>) {
        self.drawn = true;
        self.decide(share, cx);
    }

    /// Each tick re-renders for the overlays; a feed player not drawn since the last one stops.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let drawn = std::mem::replace(&mut self.drawn, false);
        if self.mode == Mode::Feed && !drawn {
            self.decide(0., cx);
        }
        cx.notify();
    }

    /// Plays or pauses for how much of the player shows (`share`, 0 to 1) and who holds the stage.
    fn decide(&mut self, share: f32, cx: &mut Context<Self>) {
        let stage = &self.clip.stage;
        let wants = match self.mode {
            Mode::Viewer => {
                stage.take(self.me);
                true
            }
            Mode::Feed if share >= row(self.mode).show => stage.claim(self.me),
            Mode::Feed => {
                stage.release(self.me);
                false
            }
        };
        let State::Native { native, play } = &mut self.state else {
            return;
        };
        // `seen` runs in prepaint, where a notify is lost (the window is mid-draw): it re-renders once the frame is done.
        let me = self.me;
        match (&play, wants) {
            (Play::Paused, true) => {
                native.play(true);
                *play = Play::Playing(ticker(self.mode, cx));
                cx.defer(move |cx| cx.notify(me));
            }
            (Play::Playing(_), false) => {
                native.play(false);
                *play = Play::Paused;
                cx.defer(move |cx| cx.notify(me));
            }
            (Play::Paused, false) | (Play::Playing(_), true) | (Play::Held, _) => {}
        }
    }

    fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.muted = !self.muted;
        if let State::Native { native, .. } = &self.state {
            native.set_muted(self.muted);
        }
        cx.notify();
    }

    /// The viewer's tap: pause a playing clip, play a paused one.
    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        let State::Native { native, play } = &mut self.state else {
            return;
        };
        *play = match play {
            Play::Playing(_) => {
                native.play(false);
                Play::Held
            }
            Play::Paused | Play::Held => {
                native.play(true);
                Play::Playing(ticker(self.mode, cx))
            }
        };
        cx.notify();
    }
}

/// Re-renders the overlays every `ModeRow::tick` while it lives (`Play::Playing` holds it).
fn ticker(mode: Mode, cx: &mut Context<Player>) -> Task<()> {
    let tick = row(mode).tick;
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(tick).await;
            if this.update(cx, |player, cx| player.tick(cx)).is_err() {
                break;
            }
        }
    })
}

impl Drop for Player {
    fn drop(&mut self) {
        self.clip.stage.release(self.me);
    }
}

/// The app state, through the window's root: the player is drawn deep inside posts that don't carry it.
fn app(window: &Window, cx: &App) -> Option<parallax::gpui::Entity<Paraphrase>> {
    let root = window.root::<Root>().flatten()?;
    let frame = root
        .read(cx)
        .view()
        .clone()
        .downcast::<crate::Frame>()
        .ok()?;
    Some(frame.read(cx).app.clone())
}

/// The BlurHash's DC term: the picture's average colour (woltapp/blurhash's encoding of it, 4 base-83 digits after
/// the size and maximum).
fn average_colour(hash: &str) -> Hsla {
    const DIGITS: &str =
        "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";
    let value = hash
        .get(2..6)
        .unwrap_or("0000")
        .chars()
        .fold(0u32, |n, c| n * 83 + DIGITS.find(c).unwrap_or(0) as u32);
    rgb(value).into()
}

fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl RenderOnce for Video {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (clip, mode) = (self.clip.clone(), self.mode);
        let player = window.use_keyed_state(self.id.clone(), cx, move |window, cx| {
            Player::new(clip, mode, window, cx)
        });
        let state = player.read(cx);
        let (progress, playing) = match &state.state {
            State::Poster => (Progress::default(), false),
            State::Native { native, play } => (native.progress(), matches!(play, Play::Playing(_))),
        };
        let native = match &state.state {
            State::Poster => None,
            State::Native { native, .. } => Some(native.view().clone()),
        };
        let seconds = self.clip.seconds;
        let left = seconds.saturating_sub(progress.at as u32);
        let chip = |child: AnyElement| {
            div()
                .px(px(6.))
                .py(px(1.))
                .rounded(px(4.))
                .bg(palette.scrim)
                .child(child)
        };
        let corner_label = match self.clip.live {
            true => div()
                .px(px(6.))
                .py(px(1.))
                .rounded(px(4.))
                .bg(palette.like)
                .child(
                    Text::caption("LIVE")
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff)),
                )
                .into_any_element(),
            false => chip(
                Text::caption(clock(left))
                    .text_color(palette.on_media)
                    .into_any_element(),
            )
            .into_any_element(),
        };
        let poster = img(self.clip.poster.image.clone())
            .size_full()
            .object_fit(ObjectFit::Cover)
            .with_loading({
                let fill = average_colour(POSTER_BLURHASH);
                move || div().size_full().bg(fill).into_any_element()
            });
        let muted = state.muted;
        let has_native = native.is_some();
        let glyph = (!playing).then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .size(px(56.))
                        .rounded_full()
                        .bg(palette.accent)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("play").size(px(26.)).color(palette.on_accent)),
                )
        });
        let (tap_player, mute_player, seen_player) = (player.clone(), player.clone(), player);
        let post = self.clip.post;
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .children(native.map(|view| view.into_element()))
            // The poster covers the hole until the first frame is up, as X fades from thumbnail to video.
            .when(!progress.ready, |d| {
                d.child(div().absolute().inset_0().child(poster))
            })
            // Over a native view this blocks the mouse, so GPUI gets the tap on every target (macOS and the web give
            // an uncovered view its own pointer); scrolling still reaches the feed.
            .child(
                div()
                    .id(self.id.clone())
                    .absolute()
                    .inset_0()
                    .block_mouse_except_scroll()
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        match mode {
                            Mode::Feed => {
                                if let Some(app) = app(window, cx) {
                                    nav::push(&app, Route::Media { post, index: 0 }, window, cx);
                                }
                            }
                            Mode::Viewer => tap_player.update(cx, |p, cx| p.toggle_play(cx)),
                        }
                    })
                    .children(glyph)
                    .child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .bottom(px(10.))
                            .child(corner_label),
                    )
                    .when(has_native, |d| {
                        d.child(
                            div()
                                .id("mute")
                                .absolute()
                                .right(px(10.))
                                .bottom(px(10.))
                                .size(px(28.))
                                .rounded_full()
                                .bg(palette.scrim)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    icon(if muted { "volume-x" } else { "volume-2" })
                                        .size(px(16.))
                                        .color(palette.on_media),
                                )
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    mute_player.update(cx, |p, cx| p.toggle_mute(cx));
                                }),
                        )
                    })
                    .when(has_native && !self.clip.live, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .h(px(2.))
                                .bg(palette.scrim)
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative((progress.at / seconds.max(1) as f32).min(1.)))
                                        .bg(palette.accent),
                                ),
                        )
                    }),
            )
            // How much of the tile shows this frame (its clip by every scroll container and the window).
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let shown = bounds.intersect(&window.content_mask().bounds);
                        let area = |b: Bounds<Pixels>| {
                            (b.size.width.as_f32() * b.size.height.as_f32()).max(0.)
                        };
                        let share = area(shown) / area(bounds).max(1.);
                        seen_player.update(cx, |p, cx| p.seen(share, cx));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
    }
}
