//! "Meet the presets" (site/web/presets.html): a hero in the brand's own theme, then one section per look. Scrolling
//! into a section switches the whole page to its look: the page dims into the new look's ground (parallax-motion's
//! move curve), the theme swaps, and the page strikes back on like a tube with one tear. Every section shows the same
//! gallery of real parallax-widgets, interactable, some of it driven on its own, over a moving backdrop where the
//! look has glass, so the glass has something to bend. A corner readout shows the frame time (p50/p99 over the last
//! second) and the window's material tier. With reduced motion nothing moves on its own and the switch is a fade.

use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;

use web_time::Instant;

use parallax::gpui::{
    AnyElement, App, Context, Corners, Entity, FontWeight, Hsla, Role, ScrollEvent, Subscription,
    TouchEvent, TouchPhase, Window, bounds, canvas, div, fill, hsla, point, prelude::*, px, size,
};
use parallax::motion::Curve;
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::{
    Accessory, ActiveTheme, Appearance, Button, ButtonVariant, Checkbox, CheckboxState, Dialog,
    DropdownMenu, GlassGroup, List, ListRow, ListSection, ListStyle, Material, MenuBuilder,
    MenuItem, Modals, Placement, Popover, ProgressBar, Radio, RadioGroup, SegmentItem,
    SegmentedControl, Select, SelectItem, SelectState, Slider, SliderEvent, SliderState, Switch,
    TabItem, Tabs, Theme, Toast, Toasts,
    actions::{Cancel, Confirm},
    text_field::TextField,
};
use parallax_presets::Look;

use crate::flicker::{TubeState, level_at, strike_segs, total_ms};
use crate::fx::{EASE_MOVE, Tear};
use crate::scroll::VirtualScroll;
use crate::site::skill_line;
use crate::tokens::{
    ASH, BLACK, CARBON, FONT_SANS, NAV_HEIGHT, SKILL_LINE, STEEL, WHITE, colour, colour_alpha,
};
use crate::ui::{HeadingFx, echo_heading, px_btn};

/// The looks in page order: (look, name, what it is in a few neutral words, one line more, whether it has glass).
/// No OS names or marks next to a look (owner decision).
/// To add one: a row.
const LOOKS: [(Look, &str, &str, &str, bool); 6] = [
    (
        Look::Liquid27,
        "Liquid27",
        "A glass look for 2026-era phones",
        "Glass for bars, sheets, menus, popovers, toasts and the control lens. Presses glow; popovers grow out of their trigger.",
        true,
    ),
    (
        Look::LaptopLiquid27,
        "Laptop Liquid27",
        "Glass for 2026-era laptops",
        "The desktop cut of the same glass: smaller controls, menus and sidebars on frosted material.",
        true,
    ),
    (
        Look::Doors11,
        "Doors11",
        "A layered acrylic desktop",
        "An accent colour, elevation borders and frosted flyouts over a solid window.",
        true,
    ),
    (
        Look::Matter,
        "Matter",
        "A tonal Material-style look",
        "A tonal colour scheme grown from one seed colour, with its own type ramp and shapes. All solid.",
        false,
    ),
    (
        Look::Donux,
        "Donux",
        "A flat GNOME-style desktop",
        "Flat colours, soft radii and sheets, with ease-out motion. All solid.",
        false,
    ),
    (
        Look::Neutral,
        "Neutral",
        "The widgets' own theme",
        "Where every look starts.",
        false,
    ),
];
const SECTIONS: usize = LOOKS.len() + 1;

/// A look switch: dim into the new ground, swap, strike back on. Times in ms. With reduced motion both halves fade.
const SWITCH_OUT_MS: f32 = 180.0;
const SWITCH_FADE_IN_MS: f32 = 220.0;

/// Auto motion: the slider swings, the progress fills, the segmented control and the second switch step on their own.
const SEGMENT_EVERY_MS: f32 = 1800.0;
const SWITCH_EVERY_MS: f32 = 1600.0;

/// The backdrop's colours under glass looks. To change the mood: edit the rows.
const BLOBS: [u32; 5] = [0xFF4A1C, 0x2F6BFF, 0x19C37D, 0xF5B700, 0xB04CFF];

/// A switch between looks in flight.
struct LookSwitch {
    to: usize,
    theme: Option<Theme>,
    background: Hsla,
    start_ms: f32,
    strike: Vec<(f32, f32)>,
    tear: Tear,
}

/// The "Meet the presets" page.
pub struct PresetsView {
    behaviour: Behaviour,
    /// The font families this run has (the looks' own may be missing, see `look_theme`).
    fonts: Vec<String>,
    appearance: Appearance,
    tube: u32,
    started_at: Instant,
    last_frame: Instant,
    now_ms: f32,
    /// Auto motion's own clock: it does not run with reduced motion.
    auto_ms: f32,
    frames: VecDeque<(f32, f32)>,
    vscroll: VirtualScroll,
    touch_last_y: Option<f32>,
    heights: Rc<[Cell<f32>; SECTIONS]>,
    look: usize,
    switch: Option<LookSwitch>,
    hero_tube: TubeState,

    slider: Entity<SliderState>,
    slider_auto: bool,
    field: Entity<TextField>,
    select: Entity<SelectState>,
    wifi: bool,
    check: CheckboxState,
    radio: usize,
    tab: usize,
    list_switch: bool,
    _subscriptions: Vec<Subscription>,
}

impl PresetsView {
    pub fn new(
        behaviour: Behaviour,
        tube: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _ = window;
        let reduced = cx.reduce_motion();
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(1.)
                .default_value(40.)
        });
        let field = cx.new(|cx| TextField::new("presets-field", cx).label("Name"));
        let select = cx.new(|cx| {
            let items = ["Matter", "Liquid27", "Doors11", "Donux"].map(SelectItem::new);
            SelectState::new(items.to_vec(), Some(1), cx)
        });
        // A visitor who takes the slider stops it swinging on its own.
        let subscriptions =
            vec![
                cx.subscribe(&slider, |this: &mut Self, _, _: &SliderEvent, cx| {
                    this.slider_auto = false;
                    cx.notify();
                }),
            ];
        let now = Instant::now();
        Self {
            behaviour,
            fonts: cx.text_system().all_font_names(),
            appearance: Appearance::Dark,
            tube,
            started_at: now,
            last_frame: now,
            now_ms: 0.0,
            auto_ms: 0.0,
            frames: VecDeque::with_capacity(256),
            vscroll: VirtualScroll::default(),
            touch_last_y: None,
            heights: Rc::new(std::array::from_fn(|_| Cell::new(900.0))),
            look: 0,
            switch: None,
            hero_tube: TubeState::strike("presets", 0.0, 200.0, 1.0, true, reduced),
            slider,
            slider_auto: true,
            field,
            select,
            wifi: true,
            check: CheckboxState::Checked,
            radio: 0,
            tab: 0,
            list_switch: true,
            _subscriptions: subscriptions,
        }
    }

    /// The first look's theme, set before the page first draws.
    pub fn initial_theme(behaviour: &Behaviour, cx: &App) -> Theme {
        look_theme(
            0,
            Appearance::Dark,
            behaviour,
            &cx.text_system().all_font_names(),
        )
    }

    fn tops(&self) -> [f32; SECTIONS] {
        let mut y = 0.0;
        std::array::from_fn(|i| {
            let top = y;
            y += self.heights[i].get();
            top
        })
    }

    fn scroll_to(&mut self, section: usize, reduced: bool) {
        let y = self.tops()[section];
        self.vscroll.scroll_to(y, self.now_ms, 1400.0, reduced);
    }

    /// Which look the page should wear: the section under the middle of the screen (the hero keeps the current one).
    fn wanted_look(&self, vh: f32) -> usize {
        // A section claims the page once the middle of the screen is 48 px into it, so a boundary does not flap.
        const MARGIN: f32 = 48.0;
        let mid = self.vscroll.current + vh * 0.5;
        let tops = self.tops();
        let at = (1..SECTIONS).rev().find(|&i| mid >= tops[i]);
        match at {
            Some(i) if mid >= tops[i] + MARGIN => i - 1,
            // Inside the margin: keep this section's look if it is already on, else the one above's.
            Some(i) if i >= 2 && self.look != i - 1 => i - 2,
            _ => self.look,
        }
    }

    fn start_switch(&mut self, to: usize) {
        let theme = look_theme(to, self.appearance, &self.behaviour, &self.fonts);
        let background = theme.colors.background;
        self.switch = Some(LookSwitch {
            to,
            theme: Some(theme),
            background,
            start_ms: self.now_ms,
            strike: strike_segs(&format!("look{to}"), 0.6),
            tear: Tear::new(format!("look{to}"), self.now_ms + SWITCH_OUT_MS, 3),
        });
    }

    /// How much the switch hides the page (0 shown, 1 covered) at `now`, and whether it is over.
    fn cover(&self, reduced: bool) -> (f32, bool) {
        let Some(s) = &self.switch else {
            return (0.0, true);
        };
        let t = self.now_ms - s.start_ms;
        if t < SWITCH_OUT_MS {
            return (EASE_MOVE.transform(t / SWITCH_OUT_MS), false);
        }
        let back = t - SWITCH_OUT_MS;
        match reduced {
            true => (
                1.0 - (back / SWITCH_FADE_IN_MS).clamp(0.0, 1.0),
                back >= SWITCH_FADE_IN_MS,
            ),
            false => (1.0 - level_at(&s.strike, back), back >= total_ms(&s.strike)),
        }
    }

    fn tick(&mut self, vh: f32, reduced: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dt = (now.duration_since(self.last_frame).as_secs_f32() * 1000.0).clamp(0.1, 1000.0);
        self.last_frame = now;
        self.now_ms = now.duration_since(self.started_at).as_secs_f32() * 1000.0;
        // Frame times over the last second, for the readout.
        self.frames.push_back((self.now_ms, dt));
        while self
            .frames
            .front()
            .is_some_and(|(at, _)| self.now_ms - at > 1000.0)
        {
            self.frames.pop_front();
        }
        let step = dt.min(50.0);
        if !reduced {
            self.auto_ms += step;
        }
        let total: f32 = self.heights.iter().map(Cell::get).sum();
        self.vscroll.set_bounds(total, vh);
        self.vscroll.tick(step, self.now_ms, reduced);

        // Swap the theme at the bottom of the dip; start the next switch once this one is over.
        let (_, done) = self.cover(reduced);
        if let Some(s) = &mut self.switch
            && self.now_ms - s.start_ms >= SWITCH_OUT_MS
            && let Some(theme) = s.theme.take()
        {
            self.look = s.to;
            // Outside this draw: the global theme changes between frames, then every window redraws.
            cx.defer(move |cx| {
                theme.set(cx);
                cx.refresh_windows();
            });
        }
        if done {
            self.switch = None;
            let want = self.wanted_look(vh);
            if want != self.look {
                self.start_switch(want);
            }
        }

        // Auto motion: the slider swings until a visitor takes it.
        if !reduced && self.slider_auto {
            let v = 50.0 + 40.0 * (self.auto_ms / 1400.0).sin();
            self.slider.update(cx, |s, cx| s.set_value(v.round(), cx));
        }
    }

    fn frame_stats(&self) -> (f32, f32) {
        let mut d: Vec<f32> = self.frames.iter().map(|(_, dt)| *dt).collect();
        if d.is_empty() {
            return (0.0, 0.0);
        }
        d.sort_by(f32::total_cmp);
        let at = |q: f32| d[((d.len() - 1) as f32 * q).round() as usize];
        (at(0.5), at(0.99))
    }

    fn render_hero(&self, vw: f32, vh: f32, cx: &mut Context<Self>) -> AnyElement {
        let narrow = vw < 820.0;
        let pad = (vw * 0.044).clamp(20.0, 64.0);
        let (a, tint) = self.hero_tube.eval(self.now_ms);
        let buttons = LOOKS.iter().enumerate().map(|(i, (_, name, ..))| {
            px_btn(("look-btn", i), *name, (i == 0, true, true), self.tube, 1.0).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.scroll_to(i + 1, cx.reduce_motion());
                    cx.notify();
                }),
            )
        });
        let ruled = canvas(
            |_, _, _| (),
            |b, _, window, _| {
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                let mut y = 0.0;
                while y < h {
                    window.paint_quad(fill(
                        bounds(point(b.origin.x, b.origin.y + px(y)), size(px(w), px(1.0))),
                        colour(CARBON),
                    ));
                    y += 24.0;
                }
            },
        )
        .absolute()
        .inset_0();
        div()
            .id("presets-hero")
            .relative()
            .w_full()
            .h(px(vh.max(560.0)))
            .bg(colour(BLACK))
            .overflow_hidden()
            .child(ruled)
            .child(
                div()
                    .absolute()
                    .left(px(pad))
                    .right(px(pad))
                    .top(px(NAV_HEIGHT + 24.0))
                    .bottom(px(48.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(28.0))
                    .child(
                        div()
                            .id("look-nav")
                            .role(Role::Navigation)
                            .aria_label("Looks")
                            .flex()
                            .flex_wrap()
                            .gap(px(12.0))
                            .children(buttons),
                    )
                    .child(echo_heading(
                        "presets-h1",
                        &["Meet the", "presets"],
                        if narrow { (vw * 0.13).clamp(44.0, 90.0) } else { (vw * 0.09).clamp(60.0, 140.0) },
                        1,
                        HeadingFx {
                            motion: (0.0, 0.0),
                            alpha: a,
                            tint: tint.then_some(self.tube),
                            tear: &[],
                            tube: self.tube,
                        },
                    ))
                    .child(
                        div()
                            .max_w(px(620.0))
                            .font_family(FONT_SANS)
                            .text_size(px(if narrow { 18.0 } else { 22.0 }))
                            .line_height(px(if narrow { 24.0 } else { 28.0 }))
                            .text_color(colour(ASH))
                            .child("Five looks over one set of widgets. Scroll: each section switches the whole page to the next look, and every widget on it is real."),
                    )
                    .child(skill_line(self.tube)),
            )
            .into_any_element()
    }

    fn render_look(
        &self,
        i: usize,
        vw: f32,
        reduced: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (look_name, os, blurb, glass) = (LOOKS[i].1, LOOKS[i].2, LOOKS[i].3, LOOKS[i].4);
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let narrow = vw < 820.0;
        let pad = (vw * 0.044).clamp(20.0, 64.0);
        let gap = theme.size.overlay_padding;
        let auto = self.auto_ms;
        let entity = cx.entity().downgrade();
        // A handler that writes one value into the page: `f(page, value)`.
        let set = |f: fn(&mut PresetsView, usize)| {
            let entity = entity.clone();
            move |v: usize, cx: &mut App| {
                entity
                    .update(cx, |this, cx| {
                        f(this, v);
                        cx.notify();
                    })
                    .ok();
            }
        };

        let card = |id: &'static str, title: &'static str| {
            let surface = theme.material.surface;
            let d = div()
                .id((id, i))
                .flex()
                .flex_col()
                .gap(gap)
                .p(px(20.0))
                .rounded(theme.radius.lg)
                .border_1()
                .border_color(colors.border)
                .w(parallax::gpui::relative(if narrow { 1.0 } else { 0.31 }))
                .min_w(px(280.0))
                .flex_grow(1.0);
            let d = match surface {
                Material::Backdrop(m) => d.backdrop(m),
                // A solid, or a kind a later release adds: its plainest colour.
                other => d.bg(other.fill()),
            };
            d.child(
                div()
                    .text_size(theme.text.label.size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.muted_foreground)
                    .child(title),
            )
        };

        let buttons = card("c-buttons", "Buttons").child(
            GlassGroup::new().child(
                div().flex().flex_wrap().gap(gap).children(
                    [
                        ("Primary", ButtonVariant::Primary),
                        ("Secondary", ButtonVariant::Secondary),
                        ("Outline", ButtonVariant::Outline),
                        ("Ghost", ButtonVariant::Ghost),
                        ("Danger", ButtonVariant::Danger),
                    ]
                    .map(|(label, variant)| {
                        Button::new((label, i))
                            .variant(variant)
                            .accessibility_label(label)
                            .child(label)
                    }),
                ),
            ),
        );

        let auto_on = reduced || ((auto / SWITCH_EVERY_MS) as u32).is_multiple_of(2);
        let toggles = card("c-toggles", "Toggles")
            .child(
                Switch::new(("wifi", i))
                    .accessibility_label("Wi-Fi")
                    .checked(self.wifi)
                    .child("Wi-Fi")
                    .on_change({
                        let h = set(|t, v| t.wifi = v == 1);
                        move |on, _, _, cx| h(on as usize, cx)
                    }),
            )
            .child(
                Switch::new(("auto", i))
                    .accessibility_label("Flips on its own")
                    .checked(auto_on)
                    .child("Flips on its own"),
            )
            .child(
                Checkbox::new(("check", i))
                    .accessibility_label("Remember me")
                    .state(self.check)
                    .child("Remember me")
                    .on_change({
                        let h = set(|t, v| {
                            t.check = if v == 1 {
                                CheckboxState::Checked
                            } else {
                                CheckboxState::Unchecked
                            }
                        });
                        move |state, _, _, cx| h((state == CheckboxState::Checked) as usize, cx)
                    }),
            )
            .child(
                RadioGroup::new(("radio", i))
                    .accessibility_label("Size")
                    .selected_index(Some(self.radio))
                    .radios(
                        ["Small", "Large"]
                            .map(|l| Radio::new((l, i)).accessibility_label(l).child(l)),
                    )
                    .on_change({
                        let h = set(|t, v| t.radio = v);
                        move |ix, _, _, cx| h(ix, cx)
                    }),
            );

        let progress = if reduced { 60.0 } else { (auto / 40.0) % 100.0 };
        let levels = card("c-levels", "Slider and progress")
            .child(Slider::new(&self.slider).accessibility_label("Level"))
            .child(
                ProgressBar::new(("progress", i))
                    .accessibility_label("Upload")
                    .value(Some(progress)),
            );

        let segment = if reduced {
            1
        } else {
            (auto / SEGMENT_EVERY_MS) as usize % 3
        };
        let navs = card("c-nav", "Segmented and tabs")
            .child(
                SegmentedControl::new(format!("seg{i}"))
                    .accessibility_label("View")
                    .selected(segment)
                    .segments(["Day", "Week", "Month"].map(SegmentItem::new)),
            )
            .child(
                Tabs::new(format!("tabs{i}"))
                    .accessibility_label("Sections")
                    .selected(self.tab)
                    .tabs(
                        [
                            ("Overview", "A light, fast laptop."),
                            ("Specs", "16 GB, 1 TB."),
                            ("Reviews", "4.8 of 5."),
                        ]
                        .map(|(l, p)| TabItem::new(l).panel(div().py(gap).child(p))),
                    )
                    .on_change({
                        let h = set(|t, v| t.tab = v);
                        move |ix, _, cx| h(ix, cx)
                    }),
            );

        let fields = card("c-fields", "Fields").child(self.field.clone()).child(
            Select::new(("select", i), &self.select)
                .label("Favourite look")
                .placeholder("Pick a look"),
        );

        let menus = card("c-menus", "Menus and popovers").child(
            div()
                .flex()
                .flex_wrap()
                .gap(gap)
                .child(
                    DropdownMenu::new(("menu", i))
                        .accessibility_label("Edit")
                        .trigger(
                            Button::new(("menu-btn", i))
                                .variant(ButtonVariant::Secondary)
                                .accessibility_label("Edit")
                                .child("Edit"),
                        )
                        .items([
                            MenuItem::new("Cut"),
                            MenuItem::new("Copy"),
                            MenuItem::separator(),
                            MenuItem::new("Delete").danger(),
                        ]),
                )
                .child(
                    Popover::new(("popover", i))
                        .accessibility_label("Details")
                        .trigger(
                            Button::new(("pop-btn", i))
                                .variant(ButtonVariant::Secondary)
                                .accessibility_label("Details")
                                .child("Details"),
                        )
                        .content(|_, _, _| {
                            div()
                                .p(px(4.0))
                                .child("Grown out of its trigger on glass looks.")
                        }),
                ),
        );

        let list = card("c-list", "List").child(
            List::new(("list", i))
                .accessibility_label("Settings")
                .list_style(ListStyle::InsetGrouped)
                .section(
                    ListSection::new(("sec", i))
                        .row(
                            ListRow::new(("row-a", i))
                                .title("Bluetooth")
                                .accessory(Accessory::Switch(self.list_switch))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.list_switch = !this.list_switch;
                                    cx.notify();
                                })),
                        )
                        .row(
                            ListRow::new(("row-b", i))
                                .title("Display")
                                .accessory(Accessory::Chevron),
                        )
                        .row(
                            ListRow::new(("row-c", i))
                                .title("Look")
                                .accessory(Accessory::Value(look_name.into())),
                        ),
                ),
        );

        let overlays = card("c-overlays", "Dialogs, sheets and toasts").child(
            div()
                .flex()
                .flex_wrap()
                .gap(gap)
                .child(
                    Button::new(("alert", i))
                        .variant(ButtonVariant::Danger)
                        .accessibility_label("Alert")
                        .child("Alert")
                        .on_click(|_, window, cx| {
                            let _ = Modals::open(window, cx, |dialog: Dialog, _, _| {
                                dialog
                                    .alert()
                                    .title("Delete the file?")
                                    .description("This cannot be undone.")
                                    .footer(dispatching("Cancel", Cancel))
                                    .footer(dispatching("Delete", Confirm { secondary: false }))
                            });
                        }),
                )
                .child(
                    Button::new(("sheet", i))
                        .variant(ButtonVariant::Secondary)
                        .accessibility_label("Sheet")
                        .child("Sheet")
                        .on_click(|_, window, cx| {
                            let _ = Modals::open(window, cx, |dialog: Dialog, _, _| {
                                dialog
                                    .sheet(Placement::Bottom)
                                    .title("Filters")
                                    .child("Drag the handle down, or press Done.")
                                    .footer(dispatching("Done", Confirm { secondary: false }))
                            });
                        }),
                )
                .child(
                    Button::new(("toast", i))
                        .accessibility_label("Toast")
                        .child("Toast")
                        .on_click(|_, window, cx| {
                            let _ = Toasts::show(window, cx, Toast::new("Saved"));
                        }),
                ),
        );

        // Under glass looks the cards sit over colour that keeps moving, so the glass visibly bends what is behind.
        let backdrop = glass.then(|| {
            let t = auto / 1000.0;
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                    for (k, hex) in BLOBS.iter().enumerate() {
                        let kf = k as f32;
                        let r = (w.min(h) * (0.22 + 0.05 * kf)).max(120.0);
                        let x = w * (0.1 + 0.2 * kf) + (t * (0.3 + 0.1 * kf) + kf).sin() * w * 0.12
                            - r / 2.0;
                        let y = h * (0.2 + 0.15 * (kf % 3.0))
                            + (t * (0.4 + 0.07 * kf) + kf * 2.0).cos() * h * 0.12
                            - r / 2.0;
                        let mut q = fill(
                            bounds(
                                point(b.origin.x + px(x), b.origin.y + px(y)),
                                size(px(r), px(r)),
                            ),
                            colour(*hex),
                        );
                        q.corner_radii = Corners::all(px(r / 2.0));
                        window.paint_quad(q);
                    }
                    // Stripes that scroll across, so even still glass shows motion behind it.
                    let shift = (t * 60.0) % 80.0;
                    let mut x = -80.0 + shift;
                    while x < w {
                        window.paint_quad(fill(
                            bounds(point(b.origin.x + px(x), b.origin.y), size(px(14.0), px(h))),
                            hsla(0.0, 0.0, 1.0, 0.10),
                        ));
                        x += 80.0;
                    }
                },
            )
            .absolute()
            .inset_0()
        });
        let _ = window;

        let dark = self.appearance == Appearance::Dark;
        div()
            .id(("look", i))
            .relative()
            .w_full()
            .min_h(px(f32::from(window.viewport_size().height)))
            .bg(colors.background)
            .text_color(colors.foreground)
            .children(backdrop)
            .child(
                div()
                    .relative()
                    .w_full()
                    .max_w(px(1440.0))
                    .mx_auto()
                    .px(px(pad))
                    .pt(px(NAV_HEIGHT + 56.0))
                    .pb(px(96.0))
                    .flex()
                    .flex_col()
                    .gap(px(32.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_end()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(theme.text.label.size)
                                            .text_color(colors.muted_foreground)
                                            .child(format!("{os} · Look::{}", look_variant(i))),
                                    )
                                    .child(
                                        div()
                                            .id(("look-h2", i))
                                            .role(Role::Heading)
                                            .aria_level(2)
                                            .aria_label(look_name)
                                            .text_size(theme.text.display.size)
                                            .font_weight(theme.text.display.weight)
                                            .line_height(theme.text.display.size * 1.1)
                                            .child(look_name),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(620.0))
                                            .text_size(theme.text.body.size)
                                            .text_color(colors.muted_foreground)
                                            .child(blurb),
                                    ),
                            )
                            .child(
                                Switch::new(("dark", i))
                                    .accessibility_label("Dark")
                                    .checked(dark)
                                    .child("Dark")
                                    .on_change(cx.listener_for_switch()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(20.0))
                            .child(buttons)
                            .child(toggles)
                            .child(levels)
                            .child(navs)
                            .child(fields)
                            .child(menus)
                            .child(list)
                            .child(overlays),
                    ),
            )
            .into_any_element()
    }
}

/// Look `i`'s theme in `appearance`, with a font this run has: a look whose family is not among `fonts` (a browser
/// has only the page's embedded Geist; `.SystemUIFont`, Segoe UI Variable and the like never resolve there, and the
/// text system finds no font), or none (the widgets' default), gets Geist instead.
fn look_theme(i: usize, appearance: Appearance, behaviour: &Behaviour, fonts: &[String]) -> Theme {
    let mut theme = LOOKS[i].0.theme(appearance, behaviour);
    // No family means the widgets' default, `.SystemUIFont`, which a browser never has either.
    let missing =
        |f: &parallax::gpui::SharedString| !fonts.iter().any(|n| n.as_str() == f.as_ref());
    if theme.text.font_family.as_ref().is_none_or(missing) {
        theme.text.font_family = Some(FONT_SANS.into());
    }
    theme
}

/// The `Look` variant's name, for the section's label.
fn look_variant(i: usize) -> &'static str {
    [
        "Liquid27",
        "LaptopLiquid27",
        "Doors11",
        "Matter",
        "Donux",
        "Neutral",
    ][i]
}

/// A button that dispatches `action` from inside its dialog, so the dialog's own close order runs.
fn dispatching(label: &'static str, action: impl parallax::gpui::Action + Clone) -> Button {
    Button::new(label)
        .accessibility_label(label)
        .child(label)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// The dark-mode switch's handler: flips the appearance and rebuilds the current look's theme.
trait AppearanceSwitch {
    fn listener_for_switch(
        &self,
    ) -> impl Fn(bool, &parallax::gpui::ClickEvent, &mut Window, &mut App) + 'static;
}

impl AppearanceSwitch for Context<'_, PresetsView> {
    fn listener_for_switch(
        &self,
    ) -> impl Fn(bool, &parallax::gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let entity = self.entity().downgrade();
        move |dark, _, _, cx| {
            entity
                .update(cx, |this, cx| {
                    this.appearance = if dark {
                        Appearance::Dark
                    } else {
                        Appearance::Light
                    };
                    look_theme(this.look, this.appearance, &this.behaviour, &this.fonts).set(cx);
                    cx.notify();
                })
                .ok();
        }
    }
}

impl Render for PresetsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        let vw = f32::from(vp.width).max(320.0);
        let vh = f32::from(vp.height).max(480.0);
        let reduced = cx.reduce_motion();
        self.tick(vh, reduced, cx);
        // Auto motion keeps frames coming; with reduced motion only a scroll or a switch asks for them.
        if !reduced || self.switch.is_some() || !self.vscroll.at_rest() {
            window.request_animation_frame();
        }

        let heights = self.heights.clone();
        let measured = move |i: usize, el: AnyElement| {
            let cell = heights.clone();
            div().relative().w_full().child(el).child(
                canvas(
                    move |b, window, _| {
                        let h = f32::from(b.size.height);
                        if (cell[i].get() - h).abs() > 0.5 {
                            cell[i].set(h);
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
        };
        let mut sections = vec![self.render_hero(vw, vh, cx)];
        for i in 0..LOOKS.len() {
            sections.push(self.render_look(i, vw, reduced, window, cx));
        }
        let content = div()
            .w_full()
            .mt(self.vscroll.offset_px())
            .flex()
            .flex_col()
            .children(
                sections
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| measured(i, s)),
            );

        // The switch: a cover in the new look's ground, struck away, with one tear in the tube colour.
        let (cover, _) = self.cover(reduced);
        let tube = self.tube;
        let switch_fx = self.switch.as_ref().map(|s| {
            let bands = if reduced {
                Vec::new()
            } else {
                s.tear.bands_at(self.now_ms)
            };
            let bg = s.background;
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let h = f32::from(b.size.height);
                    window.paint_quad(fill(b, bg.opacity(cover)));
                    for band in &bands {
                        let y = b.origin.y + px(band.top * h);
                        let col = if band.tube { colour(tube) } else { bg };
                        window.paint_quad(fill(
                            bounds(
                                point(b.origin.x + px(band.dx), y),
                                size(b.size.width, px((band.height * h * 0.25).max(2.0))),
                            ),
                            col,
                        ));
                    }
                },
            )
            .absolute()
            .inset_0()
        });

        let (p50, p99) = self.frame_stats();
        let tier = format!("{:?}", window.material_tier());
        let readout = div()
            .id("readout")
            .role(Role::Status)
            .aria_label(format!(
                "Frame time {p50:.1} ms median, {p99:.1} ms 99th percentile; material tier {tier}"
            ))
            .absolute()
            .right(px(12.0))
            .bottom(px(12.0))
            .px(px(12.0))
            .py(px(8.0))
            .bg(colour_alpha(BLACK, 0.82))
            .border_1()
            .border_color(colour(STEEL))
            .font_family(crate::tokens::FONT_MONO)
            .text_size(px(12.0))
            .text_color(colour(WHITE))
            .child(format!("frame {p50:.1} ms p50 · {p99:.1} ms p99"))
            .child(
                div()
                    .text_color(colour(STEEL))
                    .child(format!("material tier {tier} · {}", LOOKS[self.look].1)),
            );

        let top = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(NAV_HEIGHT))
            .px(px((vw * 0.044).clamp(20.0, 64.0)))
            .bg(colour(BLACK))
            .border_b_2()
            .border_color(colour(WHITE))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .id("home")
                    .role(Role::Link)
                    .aria_label("Parallax home")
                    .cursor_pointer()
                    .min_h(px(44.0))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .on_click(|_, _, cx| cx.open_url("./"))
                    .child(crate::brand::mark_element(30.0, 1.0, None))
                    .child(crate::brand::wordmark_element(17.0, WHITE, 1.0)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(28.0))
                    .font_family(FONT_SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(15.0))
                    .when(vw >= 820.0, |d| {
                        d.child(
                            div()
                                .text_color(colour(tube))
                                .font_family(crate::tokens::FONT_MONO)
                                .text_size(px(12.0))
                                .child(SKILL_LINE),
                        )
                    })
                    .child(
                        div()
                            .id("docs")
                            .role(Role::Link)
                            .aria_label("Docs")
                            .cursor_pointer()
                            .min_h(px(44.0))
                            .flex()
                            .items_center()
                            .text_color(colour(WHITE))
                            .hover(move |s| s.text_color(colour(tube)))
                            .on_click(|_, _, cx| cx.open_url(crate::tokens::DOCS_PAGE))
                            .child("Docs"),
                    ),
            );

        div()
            .id("presets-root")
            .relative()
            .size_full()
            .bg(cx.theme().colors.background)
            .overflow_hidden()
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                this.vscroll.on_wheel(e.delta, cx.reduce_motion());
                cx.notify();
            }))
            .on_touch(cx.listener(|this, e: &TouchEvent, _, cx| {
                let y = f32::from(e.position.y);
                match e.phase {
                    TouchPhase::Started => this.touch_last_y = Some(y),
                    TouchPhase::Moved => {
                        if let Some(prev) = this.touch_last_y {
                            this.vscroll.scroll_by(prev - y, true);
                        }
                        this.touch_last_y = Some(y);
                        cx.notify();
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => this.touch_last_y = None,
                }
            }))
            .child(div().absolute().inset_0().overflow_hidden().child(content))
            .children(switch_fx)
            .child(top)
            .child(readout)
    }
}
