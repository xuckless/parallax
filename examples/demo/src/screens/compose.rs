//! New post, as X composes one: who sees it (a pill of audiences), the text with its character ring, who can reply,
//! the toolbar (media from the OS picker, a GIF picker of the app's motion posts, a poll, emoji, a schedule, the
//! location), and a thread: "+" adds a post under a connector line. Post is on once there is something to send; a
//! post too long or a poll without two choices shakes and says why in a banner. Sent, the sheet closes, the post
//! tops Home and a toast offers to view it. Closing with text asks to save a draft (the OS action sheet on iOS and
//! Android).
//!
//! `open` presents it the way the window suits (`present`): a sheet on a phone, a centred dialog wider up. The
//! `compose` launch route arrives as a pushed page; that page hands over to `open` on its first frame.

use std::time::Duration;

use parallax::gpui::{
    AnyElement, AnyView, App, AppContext as _, Bounds, Context, Entity, FontWeight, Image,
    ImageFormat, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, PathBuilder,
    Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Window, canvas, div, img, point, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::motion::Spring;
use parallax::prelude::{AnimateExt as _, Chain as _, Focusable as _, ImplicitExt as _};
use parallax::widgets::generic::{RadioGroup, Select, SpinButton, TextField as Choice};
use parallax::widgets::jiff::civil::{Date, Time, date, time};
use parallax::widgets::text_field::{TextField, TextFieldEvent, TextFieldPart};
use parallax::widgets::{
    ActiveTheme as _, AutoGrid, Banner, Button, ButtonVariant, Calendar, CalendarEvent,
    CalendarState, ControlSize, Detent, Dialog, DialogPart, HourCycle, Modals, Picked, Placement,
    Popover, ScrollView, Space, Text, TimeDial, TimeDialEvent, TimeDialState, TimeField,
    TimeFieldEvent, TimeFieldState, Toast, Toasts,
};
use parallax_native_ui::{ActionSheet, AlertButton, ImageKinds, ImagePick, Item};

use crate::art::Picture;
use crate::data::{Media, Poll};
use crate::nav::{self, Route};
use crate::state::{Paraphrase, keep, toast};
use crate::theme::Palette;

/// X's limit per post.
const LIMIT: usize = 280;
/// Left at which the ring turns amber and shows the count.
const WARN: i64 = 20;
/// A poll's choices: at least, at most.
const CHOICES: (usize, usize) = (2, 4);
/// A phone's sheet height, a share of the window.
const SHEET: f32 = 0.94;
/// Pictures per post.
const MEDIA: usize = 4;

/// Who sees the post. To add an audience: a row.
const AUDIENCES: [&str; 5] = [
    "Everyone",
    "Circle",
    "Parallax Builders",
    "Rust GUI",
    "Night Owls",
];

/// Who can reply: (label, icon). To add a setting: a row.
const REPLIES: [(&str, &str); 4] = [
    ("Everyone", "globe"),
    ("Accounts you follow", "user-check"),
    ("Verified accounts", "badge-check"),
    ("Only accounts you mention", "at-sign"),
];

/// The emoji grid. To add one: a row.
const EMOJI: [&str; 40] = [
    "😀", "😂", "🥹", "😍", "🤩", "😎", "🤔", "🫡", "😴", "🤯", "🥳", "😭", "🙌", "👏", "🙏", "💪",
    "👀", "🔥", "✨", "💯", "❤️", "🧡", "💜", "🖤", "🎉", "🚀", "🌅", "🌙", "⚡", "🌈", "☕", "🍕",
    "🎧", "📸", "🎮", "💻", "🦀", "📈", "✅", "🫶",
];

/// A toolbar tool.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Media,
    Gif,
    Poll,
    Emoji,
    Schedule,
    Location,
}

/// The toolbar: (tool, icon, accessible name). To add a tool: a variant, a row and its arm in `Compose::tool`.
const TOOLS: [(Tool, &str, &str); 6] = [
    (Tool::Media, "image", "Add photos or video"),
    (Tool::Gif, "image-play", "Add a GIF"),
    (Tool::Poll, "list-checks", "Add a poll"),
    (Tool::Emoji, "smile", "Add emoji"),
    (Tool::Schedule, "calendar-clock", "Schedule"),
    (Tool::Location, "map-pin", "Tag location"),
];

/// A launch scene of the `compose` route (`compose:1`, `compose:2`): what the composer opens with, for screenshots
/// and deep links. To add one: a variant, its number in `Scene::of` and its arm in `Compose::stage`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Empty,
    /// Text and a poll.
    Poll,
    /// Text, and the schedule sheet open.
    Schedule,
}

impl Scene {
    pub fn of(n: usize) -> Scene {
        match n {
            1 => Scene::Poll,
            2 => Scene::Schedule,
            _ => Scene::Empty,
        }
    }
}

/// How this composer shows.
enum Shown {
    /// A page pushed by the launch route: on its first frame it pops and opens the composer as `open` would.
    Page(Scene),
    /// The page has handed over.
    HandedOver,
    /// In the sheet or dialog `open` presented.
    Modal,
}

/// One post of the thread: its text field and pictures.
struct Part {
    field: Entity<TextField>,
    media: Vec<Media>,
}

/// The poll being built: its choices and how long it runs.
struct PollDraft {
    choices: Vec<SharedString>,
    days: i32,
    hours: i32,
    minutes: i32,
}

/// The schedule sheet's widgets and the day and time they show.
struct Clock {
    calendar: Entity<CalendarState>,
    field: Entity<TimeFieldState>,
    dial: Entity<TimeDialState>,
    day: Date,
    at: Time,
}

/// Whether the draft can go: what Post does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Nothing typed or attached: Post is off.
    Empty,
    Ready,
    /// A post past the limit (its index in the thread).
    TooLong(usize),
    /// A poll with fewer than two choices.
    PollIncomplete,
}

pub struct Compose {
    pub app: Entity<Paraphrase>,
    shown: Shown,
    audience: usize,
    reply: usize,
    parts: Vec<Part>,
    /// Text fields made so far: each new one gets the next id.
    made: usize,
    poll: Option<PollDraft>,
    clock: Option<Clock>,
    /// When it sends, if scheduled.
    when: Option<(Date, Time)>,
    location: bool,
    /// Failed posts so far: each replays the shake.
    errors: usize,
    /// Why the last Post failed (the banner).
    problem: Option<&'static str>,
}

/// Today in the app's fake world (posts are dated Dec 11, 2026).
const TODAY: Date = date(2026, 12, 11);

impl Compose {
    /// The launch route's page (nav.rs); it hands over to `open`.
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        Compose::scene(app, Scene::Empty, cx)
    }

    /// The launch route's page with a scene.
    pub fn scene(app: Entity<Paraphrase>, scene: Scene, cx: &mut Context<Self>) -> Self {
        let mut compose = Compose::blank(app, cx);
        compose.shown = Shown::Page(scene);
        compose
    }

    fn blank(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        let mut compose = Compose {
            app,
            shown: Shown::Modal,
            audience: 0,
            reply: 0,
            parts: Vec::new(),
            made: 0,
            poll: None,
            clock: None,
            when: None,
            location: false,
            errors: 0,
            problem: None,
        };
        compose.add_part(cx);
        compose
    }

    /// A new post at the end of the thread, its field watched so the ring and Post follow the text.
    fn add_part(&mut self, cx: &mut Context<Self>) -> Entity<TextField> {
        let placeholder = match self.parts.is_empty() {
            true => "What's happening?",
            false => "Add another post",
        };
        let id = self.made;
        self.made += 1;
        let field = cx.new(|cx| {
            TextField::new(format!("compose-text-{id}"), cx)
                .placeholder(placeholder)
                .multi_line(2, None, None)
                .part(TextFieldPart::Field, |s| {
                    s.border_0().bg(parallax::gpui::transparent_black()).p_0()
                })
                .part(TextFieldPart::Input, |s| s.text_size(px(20.)))
                .part(TextFieldPart::Placeholder, |s| s.text_size(px(20.)))
        });
        cx.subscribe(&field, |compose, _, event: &TextFieldEvent, cx| {
            if matches!(event, TextFieldEvent::Change) {
                compose.problem = None;
                cx.notify();
            }
        })
        .detach();
        self.parts.push(Part {
            field: field.clone(),
            media: Vec::new(),
        });
        field
    }

    /// Opens with `scene`'s content (the launch scenes).
    fn stage(&mut self, scene: Scene, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.parts[0].field.clone();
        let text = match scene {
            Scene::Empty => "",
            Scene::Poll => "Which do you reach for first when a layout breaks? #parallax",
            Scene::Schedule => {
                "Parallax 0.9 lands tomorrow morning. Same Rust, every screen. #parallax"
            }
        };
        first.update(cx, |field, cx| field.set_text(text, window, cx));
        match scene {
            Scene::Empty | Scene::Schedule => {}
            Scene::Poll => {
                self.poll = Some(PollDraft {
                    choices: vec!["The inspector".into(), "println!".into(), "".into()],
                    days: 1,
                    hours: 0,
                    minutes: 0,
                })
            }
        }
        let focus = first.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }

    fn texts(&self, cx: &App) -> Vec<String> {
        self.parts
            .iter()
            .map(|p| p.field.read(cx).text().trim().to_string())
            .collect()
    }

    /// Anything the person would lose by closing.
    fn dirty(&self, cx: &App) -> bool {
        self.texts(cx).iter().any(|t| !t.is_empty())
            || self.parts.iter().any(|p| !p.media.is_empty())
            || self.poll.is_some()
    }

    fn verdict(&self, cx: &App) -> Verdict {
        let texts = self.texts(cx);
        let long = texts.iter().position(|t| t.chars().count() > LIMIT);
        let empty = texts[0].is_empty() && self.parts[0].media.is_empty();
        let choices = self
            .poll
            .as_ref()
            .map(|p| p.choices.iter().filter(|c| !c.trim().is_empty()).count());
        match (empty, long, choices) {
            (true, _, _) => Verdict::Empty,
            (false, Some(part), _) => Verdict::TooLong(part),
            (false, None, Some(n)) if n < CHOICES.0 => Verdict::PollIncomplete,
            (false, None, _) => Verdict::Ready,
        }
    }

    /// Post: sends the thread (or schedules it), or shakes and says why.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let problem = match self.verdict(cx) {
            Verdict::Empty => return,
            Verdict::TooLong(_) => {
                Some("Your post is over 280 characters. Trim it or split it into a thread.")
            }
            Verdict::PollIncomplete => Some("A poll needs at least two choices."),
            Verdict::Ready => None,
        };
        if let Some(problem) = problem {
            self.problem = Some(problem);
            self.errors += 1;
            cx.notify();
            return;
        }
        if let Some((day, at)) = self.when {
            toast(
                format!("Your post will send on {}", when_text(day, at)),
                window,
                cx,
            );
            close(window, cx);
            return;
        }
        let texts = self.texts(cx);
        let poll = self.poll.as_ref().map(|p| Poll {
            options: p
                .choices
                .iter()
                .filter(|c| !c.trim().is_empty())
                .map(|c| (keep(c.trim()), 0))
                .collect(),
            status: keep(&poll_length(p)),
        });
        let location = self.location.then(|| {
            let store = self.app.read(cx).store.clone();
            store.user(store.me).location
        });
        let mut parts = self.parts.iter().zip(texts);
        let Some((first, text)) = parts.next() else {
            return;
        };
        let text = match location {
            Some(place) if !place.is_empty() => format!("{text}\n📍 {place}"),
            Some(_) | None => text,
        };
        let media = first.media.clone();
        let rest: Vec<String> = parts.map(|(_, t)| t).filter(|t| !t.is_empty()).collect();
        let id = self.app.update(cx, |app, cx| {
            let id = app.post_new(&text, media, poll, cx);
            rest.iter().fold(id, |to, text| app.reply(to, text, cx));
            id
        });
        close(window, cx);
        let app = self.app.clone();
        let sent = Toast::new("Your post was sent").action("View", move |window, cx| {
            nav::push(&app, Route::Post(id), window, cx)
        });
        if let Err(error) = Toasts::show(window, cx, sent) {
            log::error!("paraphrase: cannot show a toast: {error}");
        }
    }

    /// Cancel: closes, first asking to save a draft when there is one.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.dirty(cx) {
            true => ask_draft(window, cx),
            false => close(window, cx),
        }
    }

    /// The field the toolbar adds to: the thread's last.
    fn last(&self) -> Entity<TextField> {
        self.parts[self.parts.len() - 1].field.clone()
    }

    /// A toolbar tool pressed (the GIF and emoji tools open their popovers instead).
    fn tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        match tool {
            Tool::Media => pick_media(cx.entity(), window, cx),
            Tool::Poll => {
                self.poll = match self.poll {
                    Some(_) => None,
                    None => Some(PollDraft {
                        choices: vec!["".into(), "".into()],
                        days: 1,
                        hours: 0,
                        minutes: 0,
                    }),
                }
            }
            // Deferred: the sheet reads this composer, which is mid-update here.
            Tool::Schedule => {
                let me = cx.entity();
                window.defer(cx, move |window, cx| schedule(&me, window, cx));
            }
            Tool::Location => self.location = !self.location,
            Tool::Gif | Tool::Emoji => {}
        }
        cx.notify();
    }

    /// The header: Cancel, Drafts and the Post pill.
    fn header(&self, verdict: Verdict, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let on = verdict != Verdict::Empty;
        let label = match (self.when, self.parts.len()) {
            (Some(_), _) => "Schedule",
            (None, 1) => "Post",
            (None, _) => "Post all",
        };
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .pb(px(8.))
            .child(
                div()
                    .id("compose-cancel")
                    .role(Role::Button)
                    .cursor_pointer()
                    .child(
                        Text::body("Cancel")
                            .text_size(px(16.))
                            .text_color(palette.text),
                    )
                    .on_click(cx.listener(|c, _, window, cx| c.cancel(window, cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("compose-drafts")
                    .role(Role::Button)
                    .cursor_pointer()
                    .child(
                        Text::body("Drafts")
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.accent),
                    )
                    .on_click(|_, window, cx| toast("No drafts yet", window, cx)),
            )
            .child(
                div()
                    .id("compose-post")
                    .role(Role::Button)
                    .aria_label(label)
                    .h(px(34.))
                    .px(px(16.))
                    .rounded_full()
                    .bg(palette.accent)
                    .flex()
                    .items_center()
                    .when(!on, |b| b.opacity(0.5))
                    .when(on, |b| {
                        b.cursor_pointer()
                            .hover(|s| s.bg(cx.theme().colors.primary_hover))
                    })
                    .child(
                        Text::body(label)
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.on_accent),
                    )
                    .on_click(cx.listener(|c, _, window, cx| c.send(window, cx))),
            )
            .into_any_element()
    }

    /// One post of the thread: the avatar with the connector down to the next, then its text and attachments.
    fn part(&self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let me = store.user(store.me);
        let part = &self.parts[ix];
        let first = ix == 0;
        let last = ix + 1 == self.parts.len();
        let audience = first.then(|| {
            div().flex().child(
                Select::new("compose-audience", Some(self.audience), AUDIENCES)
                    .width(170.)
                    .on_change(cx.listener(|c, chosen: &Option<usize>, _, cx| {
                        c.audience = chosen.unwrap_or(0);
                        cx.notify();
                    })),
            )
        });
        let thumbs = (!part.media.is_empty()).then(|| {
            let tiles = part.media.iter().enumerate().map(|(i, media)| {
                let picture = match media {
                    Media::Image(art) => img(art.image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    Media::Motion(m) => crate::art::motion(("compose-gif", ix * 8 + i), *m),
                    Media::Hdr(picture, _) => img(picture.image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    Media::Video(clip) => img(clip.poster.image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                };
                div()
                    .relative()
                    .flex_1()
                    .h(px(if part.media.len() == 1 { 220. } else { 140. }))
                    .rounded(px(16.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(palette.hairline)
                    .child(picture)
                    .child(
                        div()
                            .id(("compose-unattach", ix * 8 + i))
                            .role(Role::Button)
                            .aria_label("Remove")
                            .absolute()
                            .top(px(6.))
                            .right(px(6.))
                            .size(px(28.))
                            .rounded_full()
                            .bg(palette.scrim)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icon("x").size(px(16.)).color(palette.on_media))
                            .on_click(cx.listener(move |c, _, _, cx| {
                                c.parts[ix].media.remove(i);
                                cx.notify();
                            })),
                    )
            });
            div().mt(px(12.)).flex().gap(px(8.)).children(tiles)
        });
        let remove = (!first).then(|| {
            div()
                .id(("compose-remove-part", ix))
                .role(Role::Button)
                .aria_label("Remove post")
                .size(px(28.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(palette.raised_hover))
                .child(icon("x").size(px(16.)).color(palette.muted))
                .on_click(cx.listener(move |c, _, _, cx| {
                    c.parts.remove(ix);
                    cx.notify();
                }))
        });
        let poll = (first && self.poll.is_some()).then(|| self.poll_builder(window, cx));
        let location = (first && self.location).then(|| {
            div()
                .mt(px(8.))
                .flex()
                .items_center()
                .gap(px(4.))
                .child(icon("map-pin").size(px(14.)).color(palette.accent))
                .child(Text::caption(me.location).text_color(palette.accent))
        });
        div()
            .flex()
            .gap(px(12.))
            .child(
                div()
                    .flex_none()
                    .w(px(40.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(img(me.avatar.image.clone()).size(px(40.)).rounded_full())
                    .when(!last, |c| {
                        c.child(div().flex_1().w(px(2.)).mt(px(4.)).bg(palette.hairline))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pb(px(16.))
                    .flex()
                    .flex_col()
                    .children(audience)
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .pt(px(6.))
                                    .child(part.field.clone()),
                            )
                            .children(remove),
                    )
                    .children(location)
                    .children(thumbs)
                    .children(poll),
            )
            .into_any_element()
    }

    /// The poll builder: 2–4 choice fields, "Add a choice", the length in days, hours and minutes, Remove poll.
    fn poll_builder(&self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let Some(poll) = &self.poll else {
            return div().into_any_element();
        };
        let n = poll.choices.len();
        let choices = poll.choices.iter().enumerate().map(|(i, text)| {
            let placeholder = match i < CHOICES.0 {
                true => format!("Choice {}", i + 1),
                false => format!("Choice {} (optional)", i + 1),
            };
            Choice::new(("poll-choice", i), text.clone())
                .placeholder(placeholder)
                .on_change(cx.listener(move |c, text: &SharedString, _, cx| {
                    if let Some(poll) = c.poll.as_mut() {
                        poll.choices[i] = text.clone();
                        c.problem = None;
                        cx.notify();
                    }
                }))
        });
        // (label, value, most, setter). To add a unit: a row.
        type Set = fn(&mut PollDraft, i32);
        let units: [(&str, i32, i32, Set); 3] = [
            ("Days", poll.days, 7, |p, v| p.days = v),
            ("Hours", poll.hours, 23, |p, v| p.hours = v),
            ("Minutes", poll.minutes, 59, |p, v| p.minutes = v),
        ];
        let units = units.into_iter().map(|(label, value, most, set)| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(Text::muted(label))
                .child(
                    SpinButton::new(("poll-length", most as usize), value, label)
                        .range(0, most, 1)
                        .on_change(cx.listener(move |c, v: &i32, _, cx| {
                            if let Some(poll) = c.poll.as_mut() {
                                set(poll, *v);
                                cx.notify();
                            }
                        })),
                )
        });
        div()
            .mt(px(12.))
            .rounded(px(16.))
            .border_1()
            .border_color(palette.hairline)
            .flex()
            .flex_col()
            .child(
                div()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(choices)
                    .when(n < CHOICES.1, |c| {
                        c.child(
                            div()
                                .id("poll-add")
                                .role(Role::Button)
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .cursor_pointer()
                                .child(icon("plus").size(px(16.)).color(palette.accent))
                                .child(Text::body("Add a choice").text_color(palette.accent))
                                .on_click(cx.listener(|c, _, _, cx| {
                                    if let Some(poll) = c.poll.as_mut() {
                                        poll.choices.push("".into());
                                        cx.notify();
                                    }
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .p(px(12.))
                    .border_t_1()
                    .border_color(palette.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(Text::body("Poll length").font_weight(FontWeight::BOLD))
                    // X's one row of Days, Hours, Minutes; a phone too narrow for three 44 pt steppers wraps it.
                    .child(div().flex().flex_wrap().gap(px(12.)).children(units)),
            )
            .child(
                div()
                    .id("poll-remove")
                    .role(Role::Button)
                    .p(px(12.))
                    .border_t_1()
                    .border_color(palette.hairline)
                    .flex()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(palette.raised))
                    .child(Text::body("Remove poll").text_color(cx.theme().colors.danger))
                    .on_click(cx.listener(|c, _, _, cx| {
                        c.poll = None;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// Who can reply: a chip that opens a popover of choices.
    fn reply_chip(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let (label, glyph) = REPLIES[self.reply];
        let me = cx.entity();
        let at = self.reply;
        Popover::new("compose-reply")
            .accessibility_label("Who can reply?")
            .trigger(
                Button::new("compose-reply-chip")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .rounded_full()
                    .px(px(8.))
                    .h(px(30.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon(glyph).size(px(16.)).color(palette.accent))
                            .child(
                                Text::body(format!("{label} can reply"))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(palette.accent),
                            ),
                    ),
            )
            .content(move |_, _, cx| {
                let popover = cx.entity();
                div()
                    .w(px(300.))
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        Text::body("Who can reply?")
                            .text_size(px(17.))
                            .font_weight(FontWeight::EXTRA_BOLD),
                    )
                    .child(Text::muted(
                        "Pick who can reply to this post. Anyone mentioned can always reply.",
                    ))
                    .child(
                        RadioGroup::new("compose-reply-group", Some(at), REPLIES.map(|(l, _)| l))
                            .on_change(move |ix, window, cx| {
                                me.update(cx, |c, cx| {
                                    c.reply = *ix;
                                    cx.notify();
                                });
                                popover.update(cx, |p, cx| p.dismiss(window, cx));
                            }),
                    )
            })
            .into_any_element()
    }

    /// The toolbar: the tools in the accent, then the ring and "+" (another post).
    fn toolbar(&self, used: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let full = self.parts[self.parts.len() - 1].media.len() >= MEDIA;
        let tools = TOOLS.iter().map(|(tool, glyph, label)| {
            let tool = *tool;
            let off = match tool {
                Tool::Media | Tool::Gif => full || self.poll.is_some(),
                Tool::Poll => self.parts.iter().any(|p| !p.media.is_empty()),
                Tool::Emoji | Tool::Schedule | Tool::Location => false,
            };
            let lit = match tool {
                Tool::Poll => self.poll.is_some(),
                Tool::Schedule => self.when.is_some(),
                Tool::Location => self.location,
                Tool::Media | Tool::Gif | Tool::Emoji => false,
            };
            let button = Button::new(("compose-tool", tool as usize))
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .accessibility_label(*label)
                .w(px(34.))
                .h(px(34.))
                .rounded_full()
                .child(
                    icon(*glyph)
                        .size(px(20.))
                        .stroke(if lit { 2.6 } else { 1.8 })
                        .color(palette.accent.opacity(if off { 0.4 } else { 1. })),
                );
            match tool {
                Tool::Gif => self.gif_picker(button, cx),
                Tool::Emoji => self.emoji_picker(button, cx),
                Tool::Media | Tool::Poll | Tool::Schedule | Tool::Location => button
                    .on_click(cx.listener(move |c, _, window, cx| {
                        // An unavailable tool (media beside a poll) only dims: no grey disabled fill in X's bar.
                        if !off {
                            c.tool(tool, window, cx)
                        }
                    }))
                    .into_any_element(),
            }
        });
        let more = used > 0;
        div()
            .flex()
            .items_center()
            .pt(px(8.))
            .border_t_1()
            .border_color(palette.hairline)
            .child(div().flex().items_center().ml(px(-6.)).children(tools))
            .child(div().flex_1())
            .child(ring(used, window, cx))
            .child(div().w(px(1.)).h(px(24.)).mx(px(10.)).bg(palette.hairline))
            .child(
                div()
                    .id("compose-thread")
                    .role(Role::Button)
                    .aria_label("Add another post")
                    .size(px(26.))
                    .rounded_full()
                    .border_1()
                    .border_color(palette.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(more, |b| b.cursor_pointer())
                    .child(
                        icon("plus")
                            .size(px(16.))
                            .stroke(2.4)
                            .color(palette.accent.opacity(if more { 1. } else { 0.4 })),
                    )
                    .on_click(cx.listener(move |c, _, window, cx| {
                        if more {
                            let field = c.add_part(cx);
                            let focus = field.read(cx).focus_handle(cx);
                            window.focus(&focus, cx);
                            cx.notify();
                        }
                    })),
            )
            .into_any_element()
    }

    /// The GIF tool: a popover grid of the app's looping motion posts; one tap attaches it.
    fn gif_picker(&self, trigger: Button, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity();
        let store = self.app.read(cx).store.clone();
        let loops: Vec<crate::art::Motion> = store
            .posts
            .iter()
            .flat_map(|p| p.media.iter())
            .filter_map(|m| match m {
                Media::Motion(m) => Some(*m),
                Media::Image(_) | Media::Hdr { .. } | Media::Video(_) => None,
            })
            .collect();
        Popover::new("compose-gif")
            .accessibility_label("GIFs")
            .trigger(trigger)
            .content(move |_, _, cx| {
                let popover = cx.entity();
                let cells = loops.iter().enumerate().map(|(i, m)| {
                    let (me, popover, m) = (me.clone(), popover.clone(), *m);
                    div()
                        .id(("gif", i))
                        .role(Role::Button)
                        .aria_label("GIF")
                        .h(px(90.))
                        .rounded(px(8.))
                        .overflow_hidden()
                        .cursor_pointer()
                        .child(crate::art::motion(("gif-cell", i), m))
                        .on_click(move |_, window, cx| {
                            me.update(cx, |c, cx| {
                                let n = c.parts.len() - 1;
                                c.parts[n].media.push(Media::Motion(m));
                                cx.notify();
                            });
                            popover.update(cx, |p, cx| p.dismiss(window, cx));
                        })
                });
                div()
                    .w(px(340.))
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(Text::body("Motion").font_weight(FontWeight::BOLD))
                    .child(
                        AutoGrid::min_col("gif-grid", px(100.))
                            .gap(Space::Inline)
                            .children(cells),
                    )
            })
            .into_any_element()
    }

    /// The emoji tool: a popover grid; a tap types it where the last post's caret is.
    fn emoji_picker(&self, trigger: Button, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let field = self.last();
        Popover::new("compose-emoji")
            .accessibility_label("Emoji")
            .trigger(trigger)
            .content(move |_, _, _| {
                let cells = EMOJI.iter().enumerate().map(|(i, e)| {
                    let field = field.clone();
                    let e = *e;
                    div()
                        .id(("emoji", i))
                        .role(Role::Button)
                        .aria_label(e)
                        .h(px(36.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(palette.raised_hover))
                        .child(Text::body(e).text_size(px(22.)))
                        .on_click(move |_, window, cx| {
                            field.update(cx, |f, cx| {
                                use parallax::gpui::EntityInputHandler as _;
                                f.replace_text_in_range(None, e, window, cx)
                            })
                        })
                });
                div().w(px(320.)).p(px(8.)).child(
                    AutoGrid::min_col("emoji-grid", px(36.))
                        .gap(Space::Inline)
                        .children(cells),
                )
            })
            .into_any_element()
    }
}

/// The character ring: the share of the limit used, the accent, amber in the last 20 (with the count), red past it.
fn ring(used: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let palette = Palette::of(cx);
    let left = LIMIT as i64 - used as i64;
    let colors = cx.theme().colors;
    let tint = match left {
        l if l < 0 => colors.danger,
        l if l < WARN => palette.gold,
        _ => palette.accent,
    };
    let share = window.animated(
        "compose-ring",
        (used as f32 / LIMIT as f32).min(1.),
        Spring::SNAPPY,
        cx,
    );
    let size = if left < WARN { 30. } else { 22. };
    let track = palette.hairline;
    div()
        .relative()
        .size(px(size))
        .when(used > 0, |r| {
            r.child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<parallax::gpui::Pixels>, _, window, _| {
                        let r = f32::from(b.size.width) / 2. - 2.;
                        let c = b.center();
                        let at = |t: f32| {
                            let a = std::f32::consts::TAU * t - std::f32::consts::FRAC_PI_2;
                            point(c.x + px(r * a.cos()), c.y + px(r * a.sin()))
                        };
                        // A full turn of 48 steps; the arc takes the used share of them.
                        let mut draw = |to: f32, colour| {
                            let mut path = PathBuilder::stroke(px(2.5));
                            path.move_to(at(0.));
                            let steps = (48. * to).ceil().max(1.) as usize;
                            for i in 1..=steps {
                                path.line_to(at(to * i as f32 / steps as f32));
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, colour);
                            }
                        };
                        draw(1., track);
                        draw(share.max(0.001), tint);
                    },
                )
                .absolute()
                .inset_0(),
            )
        })
        .when(left < WARN, |r| {
            r.flex().items_center().justify_center().child(
                Text::caption(left.to_string())
                    .text_size(px(11.))
                    .text_color(if left < 0 {
                        colors.danger
                    } else {
                        palette.muted
                    }),
            )
        })
        .into_any_element()
}

/// "1 day", "2 days 3 hours", "30 minutes": the poll's length as a status line.
fn poll_length(poll: &PollDraft) -> String {
    let units = [
        (poll.days, "day"),
        (poll.hours, "hour"),
        (poll.minutes, "minute"),
    ];
    let parts: Vec<String> = units
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n} {unit}{}", if *n == 1 { "" } else { "s" }))
        .collect();
    match parts.is_empty() {
        true => "Final results".to_string(),
        false => format!("{} left", parts.join(" ")),
    }
}

/// "Sat, Dec 12, 2026 at 9:00 AM".
fn when_text(day: Date, at: Time) -> String {
    format!(
        "{} at {}",
        day.strftime("%a, %b %-d, %Y"),
        at.strftime("%-I:%M %p")
    )
}

/// Closes the composer's sheet or dialog.
fn close(window: &mut Window, cx: &mut App) {
    if let Err(error) = Modals::close(window, cx) {
        log::error!("paraphrase: cannot close the composer: {error}");
    }
}

/// "Save post?": the OS action sheet where it has one (iOS, Android), else a dialog. Save keeps a draft (a toast says
/// so), Discard drops it; either closes the composer.
fn ask_draft(window: &mut Window, cx: &mut App) {
    const TITLE: &str = "Save post?";
    const LINE: &str = "You can save this to send later from your Drafts.";
    let answer = |save: bool, window: &mut Window, cx: &mut App| {
        close(window, cx);
        if save {
            toast("Draft saved", window, cx);
        }
    };
    if parallax_native_ui::route(Item::ActionSheet) == parallax_native_ui::Route::Native {
        let anchor = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
        let sheet = ActionSheet::new(anchor)
            .title(TITLE)
            .message(LINE)
            .action(AlertButton::new("Save"))
            .action(AlertButton::destructive("Discard"))
            .action(AlertButton::cancel("Cancel"));
        let task = parallax_native_ui::action_sheet(window, cx, sheet);
        let handle = window.window_handle();
        cx.spawn(async move |cx| {
            let chosen = task.await;
            handle
                .update(cx, |_, window, cx| match chosen {
                    Ok(Some(0)) => answer(true, window, cx),
                    Ok(Some(1)) => answer(false, window, cx),
                    Ok(_) => {}
                    Err(error) => log::error!("paraphrase: action sheet: {error}"),
                })
                .ok();
        })
        .detach();
        return;
    }
    let opened = Modals::open(window, cx, move |dialog: Dialog, _, cx| {
        let palette = Palette::of(cx);
        let danger = cx.theme().colors.danger;
        let button = move |id: &'static str, label: &'static str, save: bool, fill, ink| {
            div()
                .id(id)
                .role(Role::Button)
                .h(px(44.))
                .w_full()
                .rounded_full()
                .bg(fill)
                .border_1()
                .border_color(palette.hairline)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(
                    Text::body(label)
                        .font_weight(FontWeight::BOLD)
                        .text_color(ink),
                )
                .on_click(move |_, window, cx| {
                    // The question, then the composer.
                    close(window, cx);
                    answer(save, window, cx);
                })
        };
        dialog
            .alert()
            .width(px(320.))
            .title(TITLE)
            .description(LINE)
            .content(move |_, _, _| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(button(
                        "draft-save",
                        "Save",
                        true,
                        palette.text,
                        palette.ground,
                    ))
                    .child(button(
                        "draft-discard",
                        "Discard",
                        false,
                        palette.ground,
                        danger,
                    ))
            })
    });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot ask about the draft: {error}");
    }
}

/// Media: the OS photo picker; where it has none (or fails), a generated photo stands in, and a toast says so.
fn pick_media(me: Entity<Compose>, window: &mut Window, cx: &mut App) {
    let task = parallax_native_ui::pick_images(
        window,
        cx,
        ImagePick::new(ImageKinds::Images).limit(Some(MEDIA)),
    );
    cx.spawn(async move |cx| {
        let picked = task.await;
        let mut media = Vec::new();
        let fallback = match picked {
            Ok(files) => {
                for file in files.iter().take(MEDIA) {
                    let read = cx.update(|cx| file.read(cx));
                    let format = file.mime.as_deref().and_then(ImageFormat::from_mime_type);
                    if let Some(format) = format
                        && let Ok(bytes) = read.await
                    {
                        media.push(Media::Image(Picture::upload(
                            std::sync::Arc::new(Image::from_bytes(format, bytes)),
                            1.,
                        )));
                    }
                }
                false
            }
            Err(error) => {
                log::info!("paraphrase: no photo picker here ({error}); a sample photo stands in");
                true
            }
        };
        me.update(cx, |c, cx| {
            if fallback {
                let n = c.parts.iter().map(|p| p.media.len()).sum::<usize>();
                media.push(Media::Image(Picture::sample(n)));
            }
            let last = c.parts.len() - 1;
            let room = MEDIA - c.parts[last].media.len().min(MEDIA);
            c.parts[last].media.extend(media.into_iter().take(room));
            cx.notify();
        });
    })
    .detach();
}

/// The schedule sheet: a banner saying when it will send, the calendar, the time typed or on the dial; Confirm sets
/// it, Clear goes back to now.
fn schedule(me: &Entity<Compose>, window: &mut Window, cx: &mut App) {
    let made = me.read(cx).clock.is_some();
    if !made {
        let calendar = cx.new(|cx| {
            let mut calendar = CalendarState::new(window, cx);
            calendar.apply_date(TODAY.tomorrow().unwrap_or(TODAY).into());
            calendar
        });
        let at = time(9, 0, 0, 0);
        let field = cx.new(|cx| {
            let mut field = TimeFieldState::new(window, cx).hour_cycle(HourCycle::H12, cx);
            field.set_time(at, window, cx);
            field
        });
        let dial = cx.new(|cx| TimeDialState::new(at, cx).hour_cycle(HourCycle::H12));
        // The calendar, the field and the dial keep one day and time between them.
        let watch = me.clone();
        cx.subscribe(&calendar, move |_, event: &CalendarEvent, cx| {
            let CalendarEvent::Selected(Picked::Single(Some(day))) = event else {
                return;
            };
            let day = *day;
            watch.update(cx, |c, cx| {
                if let Some(clock) = c.clock.as_mut() {
                    clock.day = day;
                }
                cx.notify();
            });
        })
        .detach();
        let (watch, dial_) = (me.clone(), dial.clone());
        cx.subscribe(&field, move |_, event: &TimeFieldEvent, cx| {
            let TimeFieldEvent::Change(at) = event else {
                return;
            };
            let at = *at;
            dial_.update(cx, |d, cx| d.set_time(at, Spring::SNAPPY, cx));
            watch.update(cx, |c, cx| {
                if let Some(clock) = c.clock.as_mut() {
                    clock.at = at;
                }
                cx.notify();
            });
        })
        .detach();
        let (watch, field_) = (me.clone(), field.clone());
        cx.subscribe(&dial, move |_, event: &TimeDialEvent, cx| {
            let TimeDialEvent::Changed(at) = event else {
                return;
            };
            let at = *at;
            let field = field_.clone();
            watch.update(cx, |c, cx| {
                if let Some(clock) = c.clock.as_mut() {
                    clock.at = at;
                }
                cx.notify();
            });
            cx.defer(move |cx| {
                if let Some(handle) = cx.active_window() {
                    handle
                        .update(cx, |_, window, cx| {
                            field.update(cx, |f, cx| f.set_time(at, window, cx))
                        })
                        .ok();
                }
            });
        })
        .detach();
        let day = TODAY.tomorrow().unwrap_or(TODAY);
        me.update(cx, |c, _| {
            c.clock = Some(Clock {
                calendar,
                field,
                dial,
                day,
                at,
            })
        });
    }
    let me = me.clone();
    let opened =
        Modals::open(window, cx, move |dialog: Dialog, window, cx| {
            let me = me.clone();
            let palette = Palette::of(cx);
            present(dialog, window, cx)
                .title("Schedule")
                .content(move |_, _, cx| {
                    let c = me.read(cx);
                    let Some(clock) = &c.clock else {
                        return div().into_any_element();
                    };
                    let (day, at) = (clock.day, clock.at);
                    let scheduled = c.when.is_some();
                    let (confirm, clear) = (me.clone(), me.clone());
                    let pill = |id: &'static str, label: &'static str, fill, ink| {
                        div()
                            .id(id)
                            .role(Role::Button)
                            .h(px(36.))
                            .px(px(18.))
                            .rounded_full()
                            .bg(fill)
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .child(
                                Text::body(label)
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(ink),
                            )
                    };
                    let times = div()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(TimeField::new("schedule-time", &clock.field).label("Time"))
                        .child(
                            div()
                                .flex()
                                .justify_center()
                                .child(TimeDial::new("schedule-dial", &clock.dial)),
                        );
                    let pickers = div()
                        .flex()
                        .gap(px(24.))
                        .flex_wrap()
                        .child(Calendar::new("schedule-calendar", &clock.calendar))
                        .child(times);
                    ScrollView::new("schedule")
                        .max_h(px(720.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(16.))
                                .child(
                                    Banner::new("schedule-banner")
                                        .title(format!("Will send on {}", when_text(day, at)))
                                        .revealed(true)
                                        .rounded(px(12.)),
                                )
                                .child(pickers)
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.))
                                        .justify_end()
                                        .when(scheduled, |row| {
                                            row.child(
                                                pill(
                                                    "schedule-clear",
                                                    "Clear",
                                                    palette.raised_hover,
                                                    palette.text,
                                                )
                                                .on_click(move |_, window, cx| {
                                                    clear.update(cx, |c, cx| {
                                                        c.when = None;
                                                        cx.notify();
                                                    });
                                                    close(window, cx);
                                                }),
                                            )
                                        })
                                        .child(
                                            pill(
                                                "schedule-confirm",
                                                "Confirm",
                                                palette.text,
                                                palette.ground,
                                            )
                                            .on_click(
                                                move |_, window, cx| {
                                                    confirm.update(cx, |c, cx| {
                                                        c.when = Some((day, at));
                                                        cx.notify();
                                                    });
                                                    close(window, cx);
                                                },
                                            ),
                                        ),
                                ),
                        )
                        .into_any_element()
                })
        });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot open the schedule: {error}");
    }
}

impl Render for Compose {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        if let Shown::Page(scene) = self.shown {
            // The launch route: pop this page and open the composer as the app does.
            self.shown = Shown::HandedOver;
            let app = self.app.clone();
            window.defer(cx, move |window, cx| {
                nav::back(&app, window, cx);
                open_scene(&app, scene, window, cx);
            });
        }
        match self.shown {
            Shown::Page(_) | Shown::HandedOver => {
                return div().size_full().bg(palette.ground).into_any_element();
            }
            Shown::Modal => {}
        }
        let verdict = self.verdict(cx);
        let used = self.parts[self.parts.len() - 1]
            .field
            .read(cx)
            .text()
            .chars()
            .count();
        let parts: Vec<AnyElement> = (0..self.parts.len())
            .map(|ix| self.part(ix, window, cx))
            .collect();
        let scheduled = self.when.map(|(day, at)| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .pb(px(8.))
                .child(icon("calendar-clock").size(px(16.)).color(palette.muted))
                .child(Text::caption(format!(
                    "Will send on {}",
                    when_text(day, at)
                )))
        });
        let problem = self.problem.map(|text| {
            Banner::new("compose-problem")
                .title(text)
                .revealed(true)
                .rounded(px(12.))
                .mb(px(8.))
        });
        // On a phone the sheet's height: the thread takes what the header and toolbar leave.
        let tall = match nav::compact(window) {
            true => f32::from(window.viewport_size().height) * SHEET - 56.,
            false => 0.,
        };
        let body = div()
            .id("compose")
            .min_h(px(tall))
            .flex()
            .flex_col()
            .text_color(palette.text)
            .child(self.header(verdict, cx))
            .children(scheduled)
            .children(problem)
            .child(
                ScrollView::new("compose-thread")
                    .flex_1()
                    .max_h(px(520.))
                    .child(
                        div()
                            .w_full()
                            .pt(px(8.))
                            .pr(px(10.))
                            .flex()
                            .flex_col()
                            .children(parts),
                    ),
            )
            .child(div().pb(px(8.)).flex().child(self.reply_chip(cx)))
            .child(self.toolbar(used, window, cx));
        // A failed Post shakes it (a new id per failure replays the shake).
        match self.errors {
            0 => body.into_any_element(),
            n => body
                .animate(("compose-shake", n))
                .shake_x(None, px(8.))
                .duration(Duration::from_millis(420))
                .into_any_element(),
        }
    }
}

/// A modal the way this window shows one: a sheet from the bottom on a phone, a centred dialog wider up (X's
/// compose and people lists). Compose, the profile's people and the schedule all present through it.
pub fn present(dialog: Dialog, window: &Window, cx: &App) -> Dialog {
    let ground = Palette::of(cx).ground;
    match nav::compact(window) {
        true => dialog
            .sheet(Placement::Bottom)
            .detents([Detent::Fraction(SHEET)])
            .grabber(true),
        false => dialog.width(px(600.)),
    }
    // X's sheets and dialogs sit on the ground colour, not a raised surface.
    .part(DialogPart::Surface, |s| s.bg(ground))
}

/// Starts a new post (the FAB, the side bar's Post button).
pub fn open(app: &Entity<Paraphrase>, window: &mut Window, cx: &mut App) {
    open_scene(app, Scene::Empty, window, cx);
}

/// Starts a new post opened with `scene`.
fn open_scene(app: &Entity<Paraphrase>, scene: Scene, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| Compose::blank(app.clone(), cx));
    let shown = view.clone();
    let opened = Modals::open(window, cx, move |dialog: Dialog, window, cx| {
        let (content, cancel) = (shown.clone(), shown.clone());
        present(dialog, window, cx)
            .accessibility_id("compose")
            .close_button(false)
            .on_cancel(move |window, cx| {
                // Text in it: ask first (after this close attempt settles), and stay open.
                let dirty = cancel.read(cx).dirty(cx);
                if dirty {
                    window.defer(cx, ask_draft);
                }
                !dirty
            })
            .content(move |_, _, _| AnyView::from(content.clone()))
    });
    if let Err(error) = opened {
        log::error!("paraphrase: cannot open the composer: {error}");
        return;
    }
    view.update(cx, |c, cx| c.stage(scene, window, cx));
    if scene == Scene::Schedule {
        schedule(&view, window, cx);
    }
}
