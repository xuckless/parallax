//! Edit profile, as X lays it out: the banner and avatar with camera buttons (the OS photo picker, a generated
//! picture where there is none), then a form of name, bio (several lines, a counter), location, website (checked on
//! Save: a bad address shakes the form and says why under the field), birthday (typed or picked) and the profile
//! accent (a colour picker). Each text keeps to X's limit: the bio through the field's own `max_length`, the one-line
//! fields through parallax-ext's `limit_length` formatter, both enforced the platform's way. Save in the header
//! stores it through `Paraphrase::update_profile` and the app accent; leaving with unsaved changes asks "Discard
//! changes?".

use std::time::Duration;

use parallax::ext::text_formatter::{TextEditingValue, limit_length};
use parallax::ext::text_selection::Selection;
use parallax::gpui::{
    App, AppContext as _, Context, Entity, FontWeight, Hsla, Image, ImageFormat, ImageSource,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img,
    px,
};
use parallax::icons::icon;
use parallax::platform::behaviour::{MaxLengthEnforcement, current_behaviour};
use parallax::prelude::{AnimateExt as _, Chain as _};
use parallax::widgets::generic::TextField as Field;
use parallax::widgets::jiff::{Timestamp, civil, tz::TimeZone};
use parallax::widgets::text_field::{TextField, TextFieldEvent};
use parallax::widgets::{
    ActiveTheme as _, Button, ColorPicker, ColorPickerEvent, ColorPickerState, Dialog, Form,
    FormRow, Modals, ScrollView,
};
use parallax_inlay::InlayScrollGroup;
use parallax_inlay_controls::{DatePicker, DatePickerInlayExt as _};
use parallax_system::{ImageKinds, ImagePick};

use crate::art::{Art, PHOTO_STYLES, Style};
use crate::nav;
use crate::state::{Paraphrase, ProfileEdit, toast};
use crate::theme::Palette;

/// Character limits, as X's: name, bio, location, website.
const LIMITS: [usize; 4] = [50, 160, 30, 100];

/// A one-line field's text as the formatters see it: the caret at its end, nothing composing.
fn edited(text: &str) -> TextEditingValue {
    TextEditingValue {
        text: text.into(),
        selection: Selection::collapsed(text.len()),
        composing: None,
    }
}

/// A day as the date picker has it: seconds since 1970, at its start in the person's time zone.
fn seconds(day: civil::Date) -> Option<f64> {
    let start = day.to_datetime(civil::Time::midnight());
    Some(TimeZone::system().to_timestamp(start).ok()?.as_second() as f64)
}

/// The end of today in the person's time zone: the latest birthday, steady for the whole day.
fn today_end() -> f64 {
    let today = TimeZone::system().to_datetime(Timestamp::now()).date();
    today
        .tomorrow()
        .ok()
        .and_then(seconds)
        .map_or(0., |next| next - 1.)
}

/// The day the date picker's value is in.
fn day(seconds: f64) -> Option<civil::Date> {
    let at = Timestamp::from_second(seconds as i64).ok()?;
    Some(TimeZone::system().to_datetime(at).date())
}

/// The accent swatches beside the picker: (colour, name). To add one: a row.
const SWATCHES: [(u32, &str); 6] = [
    (0xFF4A1C, "Tube"),
    (0xF91880, "Pink"),
    (0x7856FF, "Violet"),
    (0x1D9BF0, "Sky"),
    (0x00BA7C, "Green"),
    (0xFFD400, "Yellow"),
];

/// Which picture a camera button replaces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Picture {
    Banner,
    Avatar,
}

/// The form's values while editing; made on the first frame from the person's profile (`new` must not read the app).
struct Fields {
    name: SharedString,
    bio: Entity<TextField>,
    location: SharedString,
    website: SharedString,
    birthday: Option<civil::Date>,
    accent: Entity<ColorPickerState>,
    /// The accent the person picked, once they touch the picker.
    picked: Option<Hsla>,
    banner: Option<std::sync::Arc<Image>>,
    avatar: Option<std::sync::Arc<Image>>,
}

/// Whether the website is checked: not until a Save; after a failed one, on each change (`tries` replays the shake).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Unchecked,
    Failed { tries: usize },
}

pub struct EditProfile {
    pub app: Entity<Paraphrase>,
    fields: Option<Fields>,
    check: Check,
}

impl EditProfile {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        EditProfile {
            app,
            fields: None,
            check: Check::Unchecked,
        }
    }

    /// The form's values from the person's profile.
    fn fields(&self, window: &mut Window, cx: &mut Context<Self>) -> Fields {
        let store = self.app.read(cx).store.clone();
        let me = store.user(store.me);
        let bio = cx.new(|cx| {
            TextField::new("edit-bio", cx)
                .placeholder("Add your bio")
                .multi_line(3, Some(6), None)
                .max_length(LIMITS[1])
        });
        bio.update(cx, |field, cx| field.set_text(me.bio, window, cx));
        cx.subscribe(&bio, |_, _, event: &TextFieldEvent, cx| {
            if matches!(event, TextFieldEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let accent = Palette::of(cx).accent;
        let accent = cx.new(|cx| ColorPickerState::new("edit-accent", cx).default_value(accent));
        cx.subscribe(&accent, |edit, _, event: &ColorPickerEvent, cx| {
            let (ColorPickerEvent::Change(colour) | ColorPickerEvent::Release(colour)) = event
            else {
                return;
            };
            if let Some(fields) = edit.fields.as_mut() {
                fields.picked = Some(*colour);
            }
            cx.notify();
        })
        .detach();
        Fields {
            name: me.name.into(),
            bio,
            location: me.location.into(),
            website: me.website.into(),
            birthday: self.app.read(cx).birthday,
            accent,
            picked: None,
            banner: None,
            avatar: None,
        }
    }

    /// The website's problem: none while it is empty or looks like `example.com`.
    fn website_error(&self) -> Option<SharedString> {
        let site = self.fields.as_ref()?.website.trim().to_string();
        let host = site
            .trim_start_matches("https://")
            .trim_start_matches("http://");
        let fine = site.is_empty()
            || (host.contains('.')
                && !host.contains(' ')
                && !host.starts_with('.')
                && !host.ends_with('.'));
        match (self.check, fine) {
            (Check::Failed { .. }, false) => Some("Enter a web address like example.com".into()),
            (Check::Failed { .. }, true) | (Check::Unchecked, _) => None,
        }
    }

    /// The four texts as they stand: name, bio, location, website.
    fn texts(&self, cx: &App) -> Option<[String; 4]> {
        let f = self.fields.as_ref()?;
        Some([
            f.name.trim().to_string(),
            f.bio.read(cx).text().trim().to_string(),
            f.location.trim().to_string(),
            f.website.trim().to_string(),
        ])
    }

    /// Unsaved changes: a text, a picture or the accent differs from the profile.
    fn dirty(&self, cx: &App) -> bool {
        let store = self.app.read(cx).store.clone();
        let me = store.user(store.me);
        let saved = [me.name, me.bio, me.location, me.website];
        let (Some(texts), Some(f)) = (self.texts(cx), self.fields.as_ref()) else {
            return false;
        };
        texts.iter().zip(saved).any(|(a, b)| a != b)
            || f.picked.is_some()
            || f.banner.is_some()
            || f.avatar.is_some()
            || f.birthday != self.app.read(cx).birthday
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tries = match self.check {
            Check::Unchecked => 0,
            Check::Failed { tries } => tries,
        };
        self.check = Check::Failed { tries: tries + 1 };
        let bad = self.website_error().is_some()
            || self.texts(cx).is_some_and(|t| {
                t[0].is_empty() || t.iter().zip(LIMITS).any(|(t, n)| t.chars().count() > n)
            });
        if bad {
            cx.notify();
            return;
        }
        self.check = Check::Unchecked;
        let (Some([name, bio, location, website]), Some(f)) =
            (self.texts(cx), self.fields.as_ref())
        else {
            return;
        };
        let (picked, avatar, banner) = (f.picked, f.avatar.clone(), f.banner.clone());
        let birthday = f.birthday;
        self.app.update(cx, |app, cx| {
            app.update_profile(
                ProfileEdit {
                    name,
                    bio,
                    location,
                    website,
                    birthday,
                    avatar,
                    banner,
                },
                cx,
            );
        });
        if let Some(accent) = picked {
            self.app
                .update(cx, |app, cx| app.set_accent(Some(accent), window, cx));
        }
        toast("Profile saved", window, cx);
        nav::back(&self.app, window, cx);
    }

    /// Back: leaves, first asking "Discard changes?" when there are some.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.dirty(cx) {
            nav::back(&self.app, window, cx);
            return;
        }
        let app = self.app.clone();
        let opened = Modals::open(window, cx, move |dialog: Dialog, _, cx| {
            let palette = Palette::of(cx);
            let danger = cx.theme().colors.danger;
            let app = app.clone();
            let pill = move |id: &'static str, label: &'static str, ink: Hsla| {
                div()
                    .id(id)
                    .role(Role::Button)
                    .h(px(44.))
                    .w_full()
                    .rounded_full()
                    .border_1()
                    .border_color(palette.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(palette.raised_hover))
                    .child(
                        parallax::widgets::Text::body(label)
                            .font_weight(FontWeight::BOLD)
                            .text_color(ink),
                    )
            };
            dialog
                .alert()
                .width(px(320.))
                .title("Discard changes?")
                .description("This can't be undone and you'll lose your changes.")
                .content(move |_, _, _| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            pill("discard", "Discard", danger).on_click(move |_, window, cx| {
                                Modals::close(window, cx).ok();
                                nav::back(&app, window, cx);
                            }),
                        )
                        .child(pill("keep-editing", "Keep editing", palette.text).on_click(
                            |_, window, cx| {
                                Modals::close(window, cx).ok();
                            },
                        ))
                })
        });
        if let Err(error) = opened {
            log::error!("paraphrase: cannot ask to discard: {error}");
        }
    }

    /// A camera button: the OS photo picker; where there is none, a new generated picture and a toast.
    fn pick(&mut self, which: Picture, window: &mut Window, cx: &mut Context<Self>) {
        let task = parallax_system::pick_images(
            window,
            cx,
            ImagePick::new(ImageKinds::Images).limit(Some(1)),
        );
        let seed = cx.entity_id().as_u64();
        cx.spawn_in(window, async move |this, cx| {
            let image = match task.await {
                Ok(files) => match files.first() {
                    Some(file) => {
                        let read = cx.update(|_, cx| file.read(cx)).ok();
                        let format = file.mime.as_deref().and_then(ImageFormat::from_mime_type);
                        match (read, format) {
                            (Some(read), Some(format)) => read
                                .await
                                .ok()
                                .map(|bytes| std::sync::Arc::new(Image::from_bytes(format, bytes))),
                            (None, _) | (_, None) => None,
                        }
                    }
                    // The person cancelled.
                    None => return,
                },
                Err(error) => {
                    log::info!(
                        "paraphrase: no photo picker here ({error}); a generated picture stands in"
                    );
                    let (style, aspect) = match which {
                        Picture::Banner => (PHOTO_STYLES[seed as usize % PHOTO_STYLES.len()], 3.),
                        Picture::Avatar => (Style::Marble, 1.),
                    };
                    Some(Art::new(style, seed * 31 + 5, aspect).image)
                }
            };
            this.update_in(cx, |edit, window, cx| {
                if let Some(f) = edit.fields.as_mut() {
                    match which {
                        Picture::Banner => f.banner = image,
                        Picture::Avatar => f.avatar = image,
                    }
                }
                toast("Photo updated", window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// A camera button over a picture.
fn camera(
    id: &'static str,
    label: &'static str,
    palette: &Palette,
) -> parallax::gpui::Stateful<parallax::gpui::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .size(px(42.))
        .rounded_full()
        .bg(palette.scrim)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .child(icon("camera").size(px(20.)).color(palette.on_media))
}

impl Render for EditProfile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.fields.is_none() {
            self.fields = Some(self.fields(window, cx));
        }
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let me = store.user(store.me);
        let website_error = self.website_error();
        let tries = match self.check {
            Check::Unchecked => 0,
            Check::Failed { tries } => tries,
        };
        let Some(f) = &self.fields else {
            return div().into_any_element();
        };
        let bio_len = f.bio.read(cx).text().chars().count();
        let enforcement = current_behaviour().map_or(MaxLengthEnforcement::Enforced, |behaviour| {
            behaviour.max_length
        });
        let counter = |n: usize, limit: usize| format!("{n} / {limit}");
        // (row label, field id, value, limit index, setter). To add a text row: a row.
        type Set = fn(&mut Fields, SharedString);
        let texts: [(&str, &str, SharedString, usize, Set); 3] = [
            ("Name", "edit-name", f.name.clone(), 0, |f, v| f.name = v),
            (
                "Location",
                "edit-location",
                f.location.clone(),
                2,
                |f, v| f.location = v,
            ),
            ("Website", "edit-website", f.website.clone(), 3, |f, v| {
                f.website = v
            }),
        ];
        let rows: Vec<FormRow> = texts
            .into_iter()
            .map(|(label, id, value, limit, set)| {
                let n = value.chars().count();
                let old = value.to_string();
                let field = Field::new(id, value).on_change(cx.listener(
                    move |edit, text: &SharedString, _, cx| {
                        // X's limit, enforced the platform's way (Flutter's LengthLimitingTextInputFormatter): an edit
                        // past it keeps the old text.
                        let kept =
                            limit_length(edited(&old), edited(text), LIMITS[limit], enforcement);
                        if let Some(f) = edit.fields.as_mut() {
                            set(f, kept.text.into());
                        }
                        cx.notify();
                    },
                ));
                let row = FormRow::field(label, field).help(counter(n, LIMITS[limit]));
                match label {
                    "Website" => row.error(website_error.clone()),
                    "Name" => row.required(true),
                    _ => row,
                }
            })
            .collect();
        let mut rows = rows.into_iter();
        let mut form = Form::new("edit-profile-form");
        if let Some(name) = rows.next() {
            form = form.row(name);
        }
        form = form.row(FormRow::new("Bio", f.bio.clone()).help(counter(bio_len, LIMITS[1])));
        form = form.rows(rows);
        let set_birthday = {
            let edit = cx.entity();
            move |picked, cx: &mut App| {
                edit.update(cx, |edit, cx| {
                    if let Some(fields) = edit.fields.as_mut() {
                        fields.birthday = picked;
                    }
                    cx.notify();
                })
            }
        };
        // The OS's pickers have no empty value, so a button stands there until there is a birthday.
        let birthday = match f.birthday.and_then(seconds) {
            Some(picked) => super::control(
                "edit-birthday",
                "Birthday",
                palette.ground,
                DatePicker::new(picked)
                    .min_unix_seconds(seconds(civil::date(1920, 1, 1)))
                    .max_unix_seconds(today_end()),
            )
            .on_date_changed(move |picked, _, cx| set_birthday(day(*picked), cx))
            .into_any_element(),
            None => Button::new("edit-birthday-set")
                .label("Set")
                .on_click(move |_, _, cx| set_birthday(Some(civil::date(2000, 1, 1)), cx))
                .into_any_element(),
        };
        let swatches = SWATCHES.map(|(c, name)| (parallax::gpui::rgb(c), name));
        let form = form
            .row(
                FormRow::new("Birthday", birthday)
                    .help("Only you see the year; your followers see the day."),
            )
            .row(
                FormRow::new(
                    "Profile accent",
                    swatches.into_iter().fold(
                        ColorPicker::new(&f.accent).accessibility_label("Profile accent"),
                        |p, (c, name)| p.swatch(c, name),
                    ),
                )
                .help("Colours your check, links and buttons."),
            );
        let form = match tries {
            0 => form.into_any_element(),
            n => form
                .animate(("edit-shake", n))
                .shake_x(None, px(8.))
                .duration(Duration::from_millis(420))
                .into_any_element(),
        };
        let banner = f
            .banner
            .clone()
            .map_or(me.banner.image.clone(), ImageSource::Image);
        let avatar = f
            .avatar
            .clone()
            .map_or(me.avatar.image.clone(), ImageSource::Image);
        let header = div()
            .flex_none()
            .h(px(53.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(24.))
            .border_b_1()
            .border_color(palette.hairline)
            .child(
                div()
                    .id("edit-back")
                    .role(Role::Button)
                    .aria_label("Back")
                    .size(px(36.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(palette.raised_hover))
                    .child(icon("arrow-left").size(px(20.)).color(palette.text))
                    .on_click(cx.listener(|edit, _, window, cx| edit.leave(window, cx))),
            )
            .child(
                parallax::widgets::Text::body("Edit profile")
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .flex_1(),
            )
            .child(
                div()
                    .id("edit-save")
                    .role(Role::Button)
                    .aria_label("Save")
                    .h(px(34.))
                    .px(px(16.))
                    .rounded_full()
                    .bg(palette.text)
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .child(
                        parallax::widgets::Text::body("Save")
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.ground),
                    )
                    .on_click(cx.listener(|edit, _, window, cx| edit.save(window, cx))),
            );
        let pictures = div()
            .relative()
            .child(
                div()
                    .relative()
                    .w_full()
                    .aspect_ratio(3.)
                    .overflow_hidden()
                    .bg(palette.raised)
                    .child(img(banner).size_full().object_fit(ObjectFit::Cover))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(palette.scrim.opacity(0.5))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(camera("edit-banner", "Change banner", &palette).on_click(
                                cx.listener(|e, _, w, cx| e.pick(Picture::Banner, w, cx)),
                            )),
                    ),
            )
            .child(
                div().h(px(56.)).px(px(16.)).child(
                    div()
                        .relative()
                        .mt(px(-44.))
                        .size(px(88.))
                        .rounded_full()
                        .bg(palette.ground)
                        .p(px(4.))
                        .child(img(avatar).size_full().rounded_full())
                        .child(
                            div()
                                .absolute()
                                .inset(px(4.))
                                .rounded_full()
                                .bg(palette.scrim.opacity(0.5))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(camera("edit-avatar", "Change photo", &palette).on_click(
                                    cx.listener(|e, _, w, cx| e.pick(Picture::Avatar, w, cx)),
                                )),
                        ),
                ),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(header)
            .child(InlayScrollGroup::new(
                "edit-profile-page",
                ScrollView::new("edit-profile")
                    .flex_1()
                    .child(pictures)
                    .child(div().px(px(16.)).pt(px(8.)).pb(px(64.)).child(form)),
            ))
            .into_any_element()
    }
}
