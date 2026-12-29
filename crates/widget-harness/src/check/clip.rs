//! `--clip`: the glass widgets at work as one film, at true speed: the widgets themselves, drawn offscreen under a drawn
//! pointer, over a photo and over the plain page, in both themes. For a person's eye; it judges nothing.

use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use image::{Rgba, RgbaImage};
use parallax::gpui::{
    AnyElement, App, BackdropMaterial, Global, Hsla, ImageFrame, IntoElement, MouseButton,
    RenderImage, SharedString, Window, WindowAppearance, div, img, prelude::*, px,
};
use parallax::icons::icon;
use parallax::widgets::{
    ActiveTheme as _, AppBar, Appearance, BottomAppBar, Button, ButtonPart, ButtonVariant,
    ControlSize, Dialog, DropdownMenu, MenuBuilder as _, MenuItem, Modals, SegmentItem,
    SegmentedControl, Slider, SliderState, Switch, TabBar, TabBarItem, stained,
};

use super::glass::BLUE;
use super::motion::FPS;
use super::plates::{self, Ask, Make, Plate};
use super::stage::{Lab, Look, ORIGIN};

/// The page, logical px; the film is drawn at twice that.
const ROOM: (f32, f32) = (960., 540.);

/// What the pointer does, each at its second; between two `To`s it travels.
#[derive(Clone, Copy)]
enum Beat {
    To(f32, f32),
    Down,
    Up,
    /// The name of what comes next.
    Name(&'static str),
}
use Beat::{Down, Name, To, Up};

struct Scene {
    make: fn(Ask, &mut Window, &mut App) -> AnyElement,
    beats: &'static [(f64, Beat)],
    seconds: f64,
}

const CONTROLS: Scene = Scene {
    make: controls,
    beats: &[
        (0., Name("Segmented control")),
        (0., To(700., 300.)),
        (0.45, To(586., 100.)),
        (0.5, Down),
        (0.6, Up),
        (1.15, To(374., 100.)),
        (1.2, Down),
        (1.3, Up),
        (1.6, Name("Tab bar")),
        (1.9, To(613., 455.)),
        (1.95, Down),
        (2.05, Up),
        (2.6, To(347., 455.)),
        (2.65, Down),
        (2.75, Up),
        (3., Name("Slider")),
        (3.25, To(450., 180.)),
        (3.35, Down),
        (3.6, To(452., 180.)),
        (4.05, To(580., 180.)),
        (4.45, To(400., 180.)),
        (4.55, Up),
        (4.6, Name("Switch")),
        (4.95, To(480., 250.)),
        (5., Down),
        (5.15, Up),
        (5.3, Name("Clear and stained glass")),
        (5.65, To(405., 325.)),
        (5.8, Down),
        (6.05, Up),
        (6.4, To(555., 325.)),
        (6.5, Down),
        (6.75, Up),
    ],
    seconds: 7.,
};

const POPUPS: Scene = Scene {
    make: popups,
    beats: &[
        (0., Name("Menu")),
        (0., To(700., 300.)),
        (0.4, To(350., 90.)),
        (0.45, Down),
        (0.5, Up),
        (1.1, To(370., 170.)),
        (1.3, Down),
        (1.35, Up),
        (1.6, Name("Dialog")),
        (1.9, To(480., 90.)),
        (1.95, Down),
        (2., Up),
        (2.8, To(700., 420.)),
        (3., Down),
        (3.05, Up),
        (3.3, Name("Toast")),
        (3.6, To(610., 90.)),
        (3.65, Down),
        (3.7, Up),
        (4.6, To(700., 300.)),
    ],
    seconds: 4.8,
};

/// The film: a board, dark or light, over its photo or not.
const FILM: [(&Scene, bool, bool); 4] = [
    (&CONTROLS, false, true),
    (&POPUPS, true, true),
    (&CONTROLS, true, false),
    (&POPUPS, false, false),
];

/// What a board reads besides its theme.
struct Set {
    photo: Option<Arc<RenderImage>>,
    name: SharedString,
}
impl Global for Set {}

/// Films it to `to`: `photos` are the light and the dark page's, 1920 by 1080. With `still`, only the frame at that second
/// of the film, as a picture.
pub fn film(photos: [&Path; 2], to: &Path, still: Option<f64>) -> anyhow::Result<()> {
    let photos = [photo(photos[0])?, photo(photos[1])?];
    let (w, h) = ((ROOM.0 * 2.) as u32, (ROOM.1 * 2.) as u32);
    let lab = Lab::new()?;
    let mut film = match still {
        None => Some(ffmpeg(w, h, to)?),
        Some(_) => None,
    };
    let mut from = 0.;
    for (scene, dark, over_photo) in FILM {
        let until = from + scene.seconds;
        if still.is_some_and(|at| at >= until) {
            from = until;
            continue;
        }
        let shot = over_photo.then(|| photos[usize::from(dark)].clone());
        lab.set(Set {
            photo: shot,
            name: SharedString::default(),
        });
        let plate = Plate {
            make: Make::Build(scene.make),
            room: ROOM,
            ..plates::BASE
        };
        let look = Look {
            dark,
            ..Look::LIGHT
        };
        let mut stage = lab.open(&plate, Ask::default(), look)?;
        let (mut done, mut pressed, mut last) = (0, false, None);
        for frame in 0..(scene.seconds * FPS) as usize {
            let now = frame as f64 / FPS;
            let at = pointer(scene.beats, now);
            if last != Some(at) {
                last = Some(at);
                stage.mouse(at, |cx, at| {
                    cx.simulate_mouse_move(
                        at,
                        pressed.then_some(MouseButton::Left),
                        Default::default(),
                    )
                });
            }
            while let Some((_, beat)) = scene.beats.get(done).filter(|(t, _)| *t <= now) {
                done += 1;
                match beat {
                    To(..) => {}
                    Down | Up => {
                        pressed = matches!(beat, Down);
                        stage.mouse(at, |cx, at| match beat {
                            Down => {
                                cx.simulate_mouse_down(at, MouseButton::Left, Default::default())
                            }
                            _ => cx.simulate_mouse_up(at, MouseButton::Left, Default::default()),
                        });
                    }
                    Name(name) => stage.read(|window, cx| {
                        cx.global_mut::<Set>().name = SharedString::new_static(name);
                        window.refresh();
                    })?,
                }
            }
            stage.step(1. / FPS);
            if still.is_some_and(|at| from + now < at) {
                continue;
            }
            let (mut picture, _) = stage.picture()?;
            dot(&mut picture, at, pressed);
            match &mut film {
                Some(child) => child
                    .stdin
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("ffmpeg takes no input"))?
                    .write_all(picture.as_raw())?,
                None => return Ok(picture.save(to)?),
            }
        }
        from = until;
    }
    if let Some(mut child) = film {
        drop(child.stdin.take());
        anyhow::ensure!(child.wait()?.success(), "ffmpeg failed");
    }
    Ok(())
}

/// Where the pointer is: it eases from each `To` to the next.
fn pointer(beats: &[(f64, Beat)], now: f64) -> (f32, f32) {
    let stops = beats.iter().filter_map(|(t, beat)| match beat {
        To(x, y) => Some((*t, (*x, *y))),
        _ => None,
    });
    let (mut from, mut at) = (0., (0., 0.));
    for (t, to) in stops {
        if t > now {
            // It sets off half a second before it is due, or from its last stop.
            let start = f64::max(from, t - 0.5);
            let k = ((now - start) / (t - start)).clamp(0., 1.) as f32;
            let k = k * k * (3. - 2. * k);
            return (at.0 + (to.0 - at.0) * k, at.1 + (to.1 - at.1) * k);
        }
        (from, at) = (t, to);
    }
    at
}

/// The pointer: a faint dot in a light ring, smaller while it presses; what it holds shows through.
fn dot(picture: &mut RgbaImage, at: (f32, f32), pressed: bool) {
    let radius = if pressed { 11. } else { 15. };
    let (cx, cy) = (at.0 * 2., at.1 * 2.);
    let mut mix = |x: u32, y: u32, level: f32, k: f32| {
        if let Some(Rgba([r, g, b, _])) = picture.get_pixel_mut_checked(x, y) {
            for c in [r, g, b] {
                *c = (f32::from(*c) * (1. - k) + level * k) as u8;
            }
        }
    };
    let reach = radius as i32 + 4;
    for (dx, dy) in (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |y| (x, y))) {
        let (x, y) = (cx + dx as f32, cy + dy as f32);
        let off = ((dx * dx + dy * dy) as f32).sqrt();
        let inside = |r: f32| (r - off + 0.5).clamp(0., 1.);
        if x >= 0. && y >= 0. {
            mix(
                x as u32,
                y as u32,
                255.,
                (inside(radius + 3.) - inside(radius)) * 0.9,
            );
            mix(x as u32, y as u32, 40., inside(radius) * 0.25);
        }
    }
}

fn photo(path: &Path) -> anyhow::Result<Arc<RenderImage>> {
    let mut image = image::open(path)?.to_rgba8();
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let (w, h) = image.dimensions();
    let frame = ImageFrame::from_bgra(w, h, image.into_raw(), Duration::ZERO)?;
    Ok(Arc::new(RenderImage::from_frames([frame])))
}

pub(super) fn ffmpeg(w: u32, h: u32, to: &Path) -> anyhow::Result<std::process::Child> {
    let (size, rate) = (format!("{w}x{h}"), FPS.to_string());
    #[rustfmt::skip]
    let args = [
        "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", &rate, "-i", "-",
        "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-colorspace", "bt709", "-color_primaries", "bt709",
        "-color_trc", "bt709", "-c:v", "h264_nvenc", "-preset", "p7", "-rc", "constqp", "-qp", "14", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
    ];
    Ok(std::process::Command::new("ffmpeg")
        .args(args)
        .arg(to)
        .stdin(std::process::Stdio::piped())
        .spawn()?)
}

/// A board: the photo or the plain page, the bar with the name, and `parts` by their boxes on the page.
fn board(parts: Vec<((f32, f32, f32, f32), AnyElement)>, cx: &App) -> AnyElement {
    let set = cx.global::<Set>();
    let page = |x: f32, y: f32, w: f32, h: f32| {
        div()
            .absolute()
            .left(px(x - ORIGIN))
            .top(px(y - ORIGIN))
            .w(px(w))
            .h(px(h))
    };
    let bar = AppBar::new("name").title(set.name.clone()).safe_area(false);
    div()
        .relative()
        .size_full()
        .children(
            (set.photo.clone())
                .map(|photo| page(0., 0., ROOM.0, ROOM.1).child(img(photo).size_full())),
        )
        .child(page(0., 0., ROOM.0, 48.).child(bar))
        .children(parts.into_iter().map(|((x, y, w, h), part)| {
            page(x, y, w, h)
                .flex()
                .items_center()
                .justify_center()
                .child(part)
        }))
        .into_any_element()
}

fn page_of(cx: &App) -> WindowAppearance {
    match cx.theme().appearance {
        Appearance::Light => WindowAppearance::Light,
        Appearance::Dark => WindowAppearance::Dark,
    }
}

fn controls(_: Ask, window: &mut Window, cx: &mut App) -> AnyElement {
    let segment = window.use_keyed_state("segment", cx, |_, _| 0usize);
    let tab = window.use_keyed_state("tab", cx, |_, _| 0usize);
    let on = window.use_keyed_state("on", cx, |_, _| false);
    let volume = window.use_keyed_state("volume", cx, |_, _| {
        SliderState::new().min(0.).max(100.).default_value(40.)
    });
    let (page, ink) = (page_of(cx), cx.theme().colors.foreground);
    let blue = stained(BackdropMaterial::stained_glass(page, BLUE));
    let glass = |id: &'static str, label: &'static str, glass: BackdropMaterial, ink: Hsla| {
        Button::new(id)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Large)
            .over_text(false)
            .part(ButtonPart::Surface, move |s| {
                s.backdrop(glass).text_color(ink).rounded_full()
            })
            .child(label)
    };
    let segmented = SegmentedControl::new("sg")
        .accessibility_label("Period")
        .selected(Some(*segment.read(cx)))
        .segments(["Day", "Week", "Month"].map(SegmentItem::new))
        .on_change(plates::keep(&segment));
    let tabs = TabBar::new("tb")
        .accessibility_label("Sections")
        .safe_area(false)
        .selected(*tab.read(cx))
        .item(TabBarItem::new("Home").icon(icon("house")))
        .item(TabBarItem::new("Search").icon(icon("search")))
        .item(TabBarItem::new("Profile").icon(icon("user")))
        .on_select(plates::keep(&tab));
    let parts = vec![
        (
            (320., 78., 320., 44.),
            div().w_full().child(segmented).into_any_element(),
        ),
        (
            (330., 158., 300., 44.),
            Slider::new(&volume)
                .accessibility_label("Volume")
                .into_any_element(),
        ),
        (
            (450., 228., 60., 44.),
            Switch::new("sw")
                .accessibility_label("Wi-Fi")
                .checked(*on.read(cx))
                .on_change(plates::keep_click(&on))
                .into_any_element(),
        ),
        (
            (335., 300., 140., 50.),
            glass(
                "clear",
                "Clear glass",
                BackdropMaterial::clear_glass(page),
                ink,
            )
            .into_any_element(),
        ),
        (
            (485., 300., 140., 50.),
            glass("stained", "Stained glass", blue.material, blue.ink).into_any_element(),
        ),
        (
            (280., 420., 400., 70.),
            div().w_full().child(tabs).into_any_element(),
        ),
    ];
    board(parts, cx)
}

fn popups(_: Ask, _: &mut Window, cx: &mut App) -> AnyElement {
    let menu = DropdownMenu::new("me")
        .accessibility_label("Edit")
        .trigger(
            Button::new("me-b")
                .variant(ButtonVariant::Secondary)
                .child("Menu"),
        )
        .items([
            MenuItem::new("Cut").shortcut("Ctrl+X"),
            MenuItem::new("Copy").shortcut("Ctrl+C"),
            MenuItem::new("Paste").shortcut("Ctrl+V"),
            MenuItem::separator(),
            MenuItem::checkbox("Word wrap", true),
            MenuItem::new("Delete").danger(),
        ]);
    let opens = |id: &'static str, label: &'static str, open: fn(&mut Window, &mut App)| {
        Button::new(id)
            .variant(ButtonVariant::Secondary)
            .child(label)
            .on_click(move |_, window, cx| open(window, cx))
            .into_any_element()
    };
    let bottom = BottomAppBar::new("bottom")
        .label("Actions")
        .safe_area(false)
        .action(
            Button::new("bb-1")
                .variant(ButtonVariant::Ghost)
                .child("Edit"),
        )
        .action(
            Button::new("bb-2")
                .variant(ButtonVariant::Ghost)
                .child("Share"),
        );
    let parts = vec![
        ((300., 68., 100., 44.), menu.into_any_element()),
        (
            (430., 68., 100., 44.),
            opens("dialog", "Dialog", open_dialog),
        ),
        (
            (560., 68., 100., 44.),
            opens("toast", "Toast", plates::open_toast),
        ),
        (
            (0., 499., ROOM.0, 41.),
            div().w_full().child(bottom).into_any_element(),
        ),
    ];
    board(parts, cx)
}

fn open_dialog(window: &mut Window, cx: &mut App) {
    plates::shown(Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .title("Rename the file")
            .description("Everyone it is shared with sees the new name.")
            .footer(
                Button::new("d-cancel")
                    .variant(ButtonVariant::Secondary)
                    .child("Cancel"),
            )
            .footer(Button::new("d-rename").child("Rename"))
    }));
}
