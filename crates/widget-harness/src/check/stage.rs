//! One widget alone on the theme's plain page, in a headless app on a virtual clock: given a theme, a scale and real
//! input, it answers with the frame it drew, or its picture. No window, no display.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Context, GpuTier,
    InteractiveElement, IntoElement, MaterialTier, Modifiers, MouseButton, ParentElement as _,
    Pixels, Point, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
    size,
};
use parallax::platform::{Contrast, Target, behaviour::behaviour};
use parallax::widgets::slider::elastic::{Clock, Part, Timed};
use parallax::widgets::{self, ActiveTheme as _, Appearance, LayoutDirection, Root, Theme};

use super::plates::{Ask, Make, Plate, Step, Trait};
use super::record::{Frame, Log, Recorder, Rect, Shared};
use crate::subject::{Act, DynSubject, Model};

/// Where the widget's box starts, logical px: a whole device pixel at 1, 1.25, 1.5 and 2.
pub const ORIGIN: f32 = 80.;

/// What the page behind the widget shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    /// The theme's background.
    Plain,
    /// Grey ramps of one level a device px, across and down: where glass takes its light from.
    RampX,
    RampY,
    /// Dark lines of text height, for the eye: what a page of text does to glass.
    Text,
    White,
    Black,
}

/// Everything about a still but the widget and its state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub touch: bool,
    pub scale: f32,
    pub reduce: bool,
    pub paper: Paper,
    pub person: Person,
}

/// What the person set in the OS besides light and dark, and the room the window leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    /// The OS's text size.
    pub text: f32,
    /// A language read from the right.
    pub rtl: bool,
    /// More contrast.
    pub contrast: bool,
    /// Less transparency.
    pub opaque: bool,
    /// The window's size, logical px, instead of the plate's.
    pub room: Option<(f32, f32)>,
}

impl Person {
    pub const USUAL: Person = Person {
        text: 1.,
        rtl: false,
        contrast: false,
        opaque: false,
        room: None,
    };
}

impl Look {
    pub const LIGHT: Look = Look {
        dark: false,
        touch: false,
        scale: 2.,
        reduce: false,
        paper: Paper::Plain,
        person: Person::USUAL,
    };

    pub fn name(&self) -> String {
        format!(
            "{}/{}@{}",
            if self.dark { "dark" } else { "light" },
            if self.touch { "finger" } else { "mouse" },
            self.scale
        )
    }
}

/// The app all stages of a run share: one text system, one GPU device.
pub struct Lab {
    cx: TestAppContext,
    log: Rc<Log>,
}

impl Lab {
    pub fn new() -> anyhow::Result<Lab> {
        let log = Rc::new(Log::default());
        let inner: Shared = Rc::new(RefCell::new(
            gpui_platform::current_headless_renderer()?
                .ok_or_else(|| anyhow::anyhow!("no headless renderer on this system"))?,
        ));
        let cx = TestAppContext::builder()
            .with_text_system(Arc::new(gpui_wgpu::CosmicTextSystem::new("IBM Plex Sans")))
            .with_renderer_factory({
                let log = log.clone();
                move || {
                    Ok(Some(Box::new(Recorder {
                        inner: inner.clone(),
                        log: log.clone(),
                    })))
                }
            })
            .build();
        cx.update(widgets::init);
        cx.update(super::plates::init);
        Ok(Lab { cx, log })
    }

    /// Gives the app a value its plates read.
    pub fn set(&self, value: impl parallax::gpui::Global) {
        self.cx.update(|cx| cx.set_global(value));
    }

    /// Changes the app its plates are in.
    pub fn update(&self, change: impl FnOnce(&mut App)) {
        self.cx.update(change);
    }

    /// What the device says it draws of glass by itself.
    pub fn device(&self) -> GpuTier {
        self.log.device.get()
    }

    pub fn open(&self, plate: &Plate, ask: Ask, look: Look) -> anyhow::Result<Stage> {
        let target = if look.touch {
            Target::Android
        } else {
            Target::Linux
        };
        let row = *behaviour(Some(target))?;
        let appearance = if look.dark {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        self.cx.update(|cx| {
            let contrast = match look.person.contrast {
                true => Contrast::More,
                false => Contrast::Standard,
            };
            Theme::neutral(appearance, &row)
                .with_contrast(contrast)
                .set(cx);
            match look.person.rtl {
                true => LayoutDirection::Rtl,
                false => LayoutDirection::Ltr,
            }
            .set_global(cx);
            cx.set_text_scale_factor(look.person.text);
            cx.set_reduce_motion(look.reduce);
            cx.set_reduce_transparency(look.person.opaque);
            cx.set_material_tier_cap(MaterialTier::Full);
        });
        let body = Rc::new(Cell::new(Bounds::default()));
        let parts = Rc::new(RefCell::new(Vec::new()));
        let subject: Rc<RefCell<Option<Rc<dyn DynSubject>>>> = Rc::default();
        let (make, width) = (plate.make, plate.width);
        let room = look.person.room.unwrap_or(plate.room);
        let window = {
            let (body, parts, subject) = (body.clone(), parts.clone(), subject.clone());
            self.cx
                .open_headless_window(size(px(room.0), px(room.1)), move |window, cx| {
                    if let Make::Subject(new) = make {
                        let made: Rc<dyn DynSubject> = Rc::from(new(window, cx));
                        if ask.disabled {
                            made.toggle_disabled(cx);
                        }
                        *subject.borrow_mut() = Some(made);
                    }
                    let host = cx.new(|_| Host {
                        make,
                        ask,
                        width,
                        subject,
                        body,
                        parts,
                        paper: look.paper,
                    });
                    cx.new(|cx| Root::new(host, window, cx))
                })?
        };
        let platform = self.cx.test_window(window.into());
        platform.simulate_scale_factor_change(look.scale);
        // The glass is drawn as glass whatever the device is (a software one reports no tier), and the window is told
        // no frame times, so its governor never judges a slow frame and never lowers the tier (fork patches 0156, 0269).
        platform.set_gpu_tier(GpuTier::High);
        platform.set_gpu_frame_time(None);
        let mut stage = Stage {
            cx: self.cx.clone(),
            window: window.into(),
            log: self.log.clone(),
            body,
            parts,
            subject: subject.borrow().clone(),
            look,
            at: plate.at,
            drags: plate.is(Trait::Drags),
            reached: Cell::new(true),
        };
        stage.cx.update_window(stage.window, |_, window, _| {
            window.activate_window();
            window.refresh();
        })?;
        stage.settle(0.4);
        Ok(stage)
    }
}

/// An open widget.
pub struct Stage {
    cx: TestAppContext,
    window: AnyWindowHandle,
    log: Rc<Log>,
    body: Rc<Cell<Bounds<Pixels>>>,
    parts: Rc<RefCell<Vec<Part>>>,
    pub subject: Option<Rc<dyn DynSubject>>,
    pub look: Look,
    at: (f32, f32),
    /// A press moves its value: it is let go where it was pressed.
    drags: bool,
    /// Whether Tab found it, once `Step::Focus` asked.
    pub reached: Cell<bool>,
}

impl Stage {
    /// A mouse event at `at` on the page, logical px.
    pub fn mouse(&self, at: (f32, f32), event: impl FnOnce(&mut VisualTestContext, Point<Pixels>)) {
        let mut cx = VisualTestContext::from_window(self.window, &self.cx);
        event(&mut cx, point(px(at.0), px(at.1)));
    }

    /// Moves the clock by `dt` seconds and draws the frame the display then asks for. Returns whether the window
    /// wanted one.
    pub fn step(&self, dt: f64) -> bool {
        self.cx.advance_clock(Duration::from_secs_f64(dt));
        self.cx.run_until_parked();
        let ticked = self.cx.run_frame();
        self.cx.run_until_parked();
        ticked
    }

    /// `seconds` in steps of a twentieth: motions are functions of time, so few frames reach the same end.
    pub fn settle(&self, seconds: f64) {
        for _ in 0..(seconds * 20.).ceil() as usize {
            self.step(0.05);
        }
    }

    /// The last frame drawn.
    pub fn frame(&self) -> Frame {
        self.log.last.borrow().clone()
    }

    /// How many frames were presented so far.
    pub fn presented(&self) -> usize {
        self.log.presented.get()
    }

    /// The picture as it is now, and the material tier it was drawn at.
    pub fn picture(&mut self) -> anyhow::Result<(image::RgbaImage, MaterialTier)> {
        let shot = self.cx.capture_screenshot(self.window)?;
        let tier = (self.cx).update_window(self.window, |_, window, _| window.material_tier())?;
        Ok((crate::twin::rgba(shot)?, tier))
    }

    /// The widget's layout box, device px.
    pub fn body(&self) -> Rect {
        let (b, s) = (self.body.get(), self.look.scale);
        Rect {
            x: f32::from(b.origin.x) * s,
            y: f32::from(b.origin.y) * s,
            w: f32::from(b.size.width) * s,
            h: f32::from(b.size.height) * s,
        }
    }

    /// The parts the subject's element reported on its last paint.
    pub fn parts(&self) -> Vec<Part> {
        self.parts.borrow().clone()
    }

    fn point(&self, at: (f32, f32)) -> Point<Pixels> {
        let b = self.body.get();
        point(
            b.origin.x + b.size.width * at.0,
            b.origin.y + b.size.height * at.1,
        )
    }

    /// One real input, now.
    pub fn act(&self, step: Step) {
        let mut cx = VisualTestContext::from_window(self.window, &self.cx);
        let at = self.point(self.at);
        let none = Modifiers::default();
        match step {
            Step::Hover => cx.simulate_mouse_move(at, None, none),
            Step::Away => cx.simulate_mouse_move(point(px(4.), px(4.)), None, none),
            Step::Press => {
                cx.simulate_mouse_move(at, None, none);
                cx.simulate_mouse_down(at, MouseButton::Left, none);
            }
            Step::Release => cx.simulate_mouse_up(at, MouseButton::Left, none),
            Step::Click => {
                cx.simulate_mouse_move(at, None, none);
                cx.simulate_click(at, none);
            }
            Step::ClickAt(x, y) => {
                let at = self.point((x, y));
                cx.simulate_mouse_move(at, None, none);
                cx.simulate_click(at, none);
            }
            Step::Key(keys) => cx.simulate_keystrokes(keys),
            Step::RightClick => {
                cx.simulate_mouse_move(at, None, none);
                cx.simulate_mouse_down(at, MouseButton::Right, none);
                cx.simulate_mouse_up(at, MouseButton::Right, none);
            }
            Step::Focus => {
                cx.simulate_keystrokes("tab");
                let focused = cx.update(|window, cx| window.focused(cx).is_some());
                self.reached.set(focused);
                if !focused {
                    // Tab does not get there, which is a fault of its own (`focus.reach`). A press does; let go off it,
                    // so nothing is chosen, and Escape closes what it opened and makes it the keyboard's focus.
                    cx.simulate_mouse_move(at, None, none);
                    cx.simulate_mouse_down(at, MouseButton::Left, none);
                    let off = if self.drags {
                        at
                    } else {
                        point(px(4.), px(4.))
                    };
                    cx.simulate_mouse_move(off, MouseButton::Left, none);
                    cx.simulate_mouse_up(off, MouseButton::Left, none);
                    cx.simulate_mouse_move(point(px(4.), px(4.)), None, none);
                    cx.simulate_keystrokes("escape");
                }
            }
            Step::Wait(seconds) => self.settle(seconds),
            Step::Script(name) => {
                if let Err(error) = self.script(name) {
                    log::error!("{name}: {error}");
                }
            }
        }
    }

    /// The subject as it is when its script `name` has ended.
    fn script(&self, name: &str) -> anyhow::Result<()> {
        let Some(subject) = &self.subject else {
            return Ok(());
        };
        let live = self.read(|_, cx| subject.live(cx))?;
        let (start, path) = (subject.script(name, &live))
            .ok_or_else(|| anyhow::anyhow!("no script of that name"))?;
        let mut run = crate::timeline::scripted(name, start, path);
        run.cache();
        match run.cached.last() {
            Some((_, model, _)) => self.show(model),
            None => Ok(()),
        }
    }

    /// Shows the subject's `model` as it is at its own time.
    pub fn show(&self, model: &Model) -> anyhow::Result<()> {
        if let Some(subject) = &self.subject {
            self.cx.update(|cx| {
                subject.set_live(model.clone(), Clock::Virtual(model.time()), cx);
            });
            self.cx.run_until_parked();
            let mut app = self.cx.clone();
            app.update_window(self.window, |_, window, cx| window.draw(cx).clear(cx))?;
        }
        Ok(())
    }

    /// Puts `model` on the subject and lets its clock run from there, as in an app.
    pub fn run_from(&self, model: Model) {
        if let Some(subject) = &self.subject {
            self.cx.update(|cx| {
                let clock = match Clock::live(cx) {
                    Clock::Live(now) => now
                        .checked_sub(Duration::from_secs_f64(model.time()))
                        .map_or(Clock::Live(now), Clock::Live),
                    set => set,
                };
                subject.set_live(model, clock, cx);
            });
            self.cx.run_until_parked();
        }
    }

    /// Gives the running subject one input of its script.
    pub fn input(&self, input: Act) {
        if let Some(subject) = &self.subject {
            self.cx.update(|cx| {
                let clock = subject.clock(cx);
                let t = clock.now(cx);
                let mut model = subject.live(cx);
                model.advance_to(t);
                model.apply(Timed { t, input });
                subject.set_live(model, clock, cx);
            });
            self.cx.run_until_parked();
        }
    }

    /// Reads the window and the app.
    pub fn read<R>(&self, f: impl FnOnce(&mut Window, &mut App) -> R) -> anyhow::Result<R> {
        let mut app = self.cx.clone();
        app.update_window(self.window, |_, window, cx| f(window, cx))
    }

    /// The top-left the subject's element is drawn at, logical px.
    pub fn origin(&self) -> Point<Pixels> {
        self.body.get().origin
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        // An already closed window has nothing left to close.
        let _ = (self.cx).update_window(self.window, |_, window, _| window.remove_window());
        self.cx.run_until_parked();
    }
}

struct Host {
    make: Make,
    ask: Ask,
    width: Option<f32>,
    subject: Rc<RefCell<Option<Rc<dyn DynSubject>>>>,
    body: Rc<Cell<Bounds<Pixels>>>,
    parts: Rc<RefCell<Vec<Part>>>,
    paper: Paper,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let widget: AnyElement = match self.make {
            Make::Build(make) => make(self.ask, window, cx),
            Make::Subject(_) => {
                let parts = self.parts.clone();
                let subject = self.subject.borrow().clone();
                match subject {
                    Some(subject) => {
                        let element = subject.element(
                            Box::new(move |drawn, _, _| *parts.borrow_mut() = drawn.to_vec()),
                            cx,
                        );
                        let (w, h) = subject.size();
                        // The harness gives it this room; its box is what it takes of it.
                        let own = self.body.clone();
                        div()
                            .w(px(w))
                            .h(px(h))
                            .flex()
                            .flex_col()
                            .items_start()
                            .on_children_prepainted(move |boxes, _, _| {
                                if let Some(first) = boxes.first() {
                                    own.set(*first);
                                }
                            })
                            .child(element)
                            .into_any_element()
                    }
                    None => div().into_any_element(),
                }
            }
        };
        let colors = cx.theme().colors;
        let body = self.body.clone();
        let measured = matches!(self.make, Make::Subject(_));
        let room = window.viewport_size();
        div()
            .id("plate")
            .size_full()
            .bg(colors.background)
            .text_color(colors.foreground)
            .child(paper(self.paper, room, window.scale_factor()))
            .child(
                div()
                    .absolute()
                    .left(px(ORIGIN))
                    .top(px(ORIGIN))
                    .flex()
                    .items_start()
                    .when_some(self.width, |row, width| row.w(px(width)))
                    .on_children_prepainted(move |boxes, _, _| {
                        if let Some(first) = boxes.first().filter(|_| !measured) {
                            body.set(*first);
                        }
                    })
                    .child(match self.width {
                        Some(_) => div().w_full().child(widget).into_any_element(),
                        None => widget,
                    }),
            )
    }
}

use parallax::gpui::prelude::FluentBuilder as _;

fn paper(paper: Paper, room: parallax::gpui::Size<Pixels>, scale: f32) -> AnyElement {
    let grey = |level: f32| parallax::gpui::hsla(0., 0., level / 255., 1.);
    let page = div().absolute().size_full().overflow_hidden();
    match paper {
        Paper::Plain => page.into_any_element(),
        Paper::White => page.bg(grey(255.)).into_any_element(),
        Paper::Black => page.bg(grey(10.)).into_any_element(),
        Paper::RampX | Paper::RampY => {
            // One level a device px, level 128 in the middle of the pane at ORIGIN (see glass.rs).
            page.bg(grey(128.))
                .children((0..256).map(|level| {
                    let (at, one) = (
                        px(ORIGIN + (level as f32 - super::glass::RAMP_FROM) / scale),
                        px(1. / scale),
                    );
                    let stripe = div().absolute().bg(grey(level as f32));
                    match paper {
                        Paper::RampX => stripe.left(at).w(one).top_0().h_full(),
                        _ => stripe.top(at).h(one).left_0().w_full(),
                    }
                }))
                .into_any_element()
        }
        Paper::Text => page
            .bg(grey(255.))
            .text_color(grey(20.))
            .text_size(px(13.))
            .line_height(px(18.))
            .children((0..(f32::from(room.height) / 18.) as usize).map(|i| {
                div()
                    .whitespace_nowrap()
                    .child(LINES[i % LINES.len()].repeat(4))
            }))
            .into_any_element(),
    }
}

/// The page of text behind glass.
const LINES: [&str; 3] = [
    "Glass bends light because light slows down inside it. ",
    "A ray that meets the surface head on carries straight through. ",
    "Blue light slows a little more than red, so an edge splits. ",
];
