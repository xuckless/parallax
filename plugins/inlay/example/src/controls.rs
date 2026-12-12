//! The controls page: one of each control kind, its value shown beside it. The switch at the top draws every one as
//! its Parallax fallback (the widgets), where the target has an OS view for it too, to compare the two.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, hsla, px,
};
use parallax::widgets;
use parallax::widgets::jiff::{Timestamp, tz::TimeZone};
use parallax_inlay::{Inlay, Kind};
use parallax_inlay_controls as c;

use crate::Demo;

/// The controls' values: what the app holds, and what the next frame shows.
pub struct State {
    forced: bool,
    on: bool,
    slider: f64,
    stepper: f64,
    segment: i32,
    presses: u32,
    chosen: SharedString,
    date: f64,
    color: Hsla,
}

impl Default for State {
    fn default() -> Self {
        let now = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_or(0., |since| since.as_secs_f64());
        Self {
            forced: false,
            on: true,
            slider: 0.4,
            stepper: 3.,
            segment: 1,
            presses: 0,
            chosen: "none".into(),
            date: now,
            color: hsla(0.6, 0.7, 0.5, 1.),
        }
    }
}

/// The date as the person's calendar writes it, for the read-out.
fn local(seconds: f64) -> String {
    Timestamp::from_second(seconds as i64)
        .map(|at| TimeZone::system().to_datetime(at).to_string())
        .unwrap_or_default()
}

/// An OS view of `props`, or its Parallax fallback when `forced`. `on` hears the kind's events either way.
fn show<K: Kind>(
    id: &'static str,
    props: K,
    forced: bool,
    on: impl Fn(&K::Event, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if !forced {
        return Inlay::new(id, props).on_event(on).into_any_element();
    }
    // The fallback has no id of its own: the inlay's is what keeps two of them apart, so the forced one gets it here.
    window.with_id(id, |window| {
        props.fallback(
            Rc::new(move |event, window, cx| on(&event, window, cx)),
            window,
            cx,
        )
    })
}

/// A label, the control, and its live value.
fn line(label: &'static str, control: AnyElement, value: String) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(16.))
        .py(px(8.))
        .child(div().w(px(84.)).child(label))
        .child(div().flex_none().w(px(170.)).child(control))
        .child(div().flex_1().text_sm().child(value))
}

pub fn draw(demo: &mut Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let forced = demo.controls.forced;
    let me = cx.entity();
    // One handler per kind: `$apply` takes the event into the state, and the page asks for a new frame.
    macro_rules! hear {
        ($state:ident, $event:ident { $($arm:tt)* }) => {{
            let me = me.clone();
            move |$event: &_, _: &mut Window, cx: &mut App| {
                me.update(cx, |demo, cx| {
                    let $state = &mut demo.controls;
                    match $event {
                        $($arm)*
                        _ => {}
                    }
                    cx.notify();
                })
            }
        }};
    }
    let state = &demo.controls;
    let mode = c::DateMode::DateAndTime;

    let switch = show(
        "switch",
        c::Switch::new(state.on),
        forced,
        hear!(state, event {
            c::SwitchEvent::Changed(on) => state.on = *on,
        }),
        window,
        cx,
    );
    let slider = show(
        "slider",
        c::Slider::new(state.slider),
        forced,
        hear!(state, event {
            c::SliderEvent::Changed(value) | c::SliderEvent::Released(value) => state.slider = *value,
        }),
        window,
        cx,
    );
    let stepper = show(
        "stepper",
        c::Stepper::new(state.stepper).min(0.).max(10.),
        forced,
        hear!(state, event {
            c::StepperEvent::Changed(value) => state.stepper = *value,
        }),
        window,
        cx,
    );
    let segmented = show(
        "segmented",
        c::Segmented::new(
            vec!["Day".into(), "Week".into(), "Month".into()],
            state.segment,
        ),
        forced,
        hear!(state, event {
            c::SegmentedEvent::Changed(index) => state.segment = *index,
        }),
        window,
        cx,
    );
    let button = show(
        "button",
        c::Button::new("Press".into()),
        forced,
        hear!(state, event {
            c::ButtonEvent::Pressed => state.presses += 1,
        }),
        window,
        cx,
    );
    let items = ["Open", "Share", "Delete"].map(|title| c::MenuItem {
        id: title.into(),
        title: title.into(),
        icon: None,
        checked: state.chosen == title,
        destructive: title == "Delete",
        enabled: true,
    });
    let menu = show(
        "menu",
        c::MenuButton::new("Menu".into(), items.to_vec()),
        forced,
        hear!(state, event {
            c::MenuButtonEvent::Chosen(id) => state.chosen = id.clone().into(),
        }),
        window,
        cx,
    );
    let date = show(
        "date",
        c::DatePicker::new(state.date).mode(mode),
        forced,
        hear!(state, event {
            c::DatePickerEvent::Changed(seconds) => state.date = *seconds,
        }),
        window,
        cx,
    );
    let color = show(
        "color",
        c::ColorWell::new(state.color),
        forced,
        hear!(state, event {
            c::ColorWellEvent::Changed(color) => state.color = *color,
        }),
        window,
        cx,
    );

    let state = &demo.controls;
    let toggle = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .py(px(4.))
        .child(
            widgets::Switch::new("forced")
                .checked(state.forced)
                .on_change(move |on, _, _, cx| {
                    me.update(cx, |demo, cx| {
                        demo.controls.forced = on;
                        cx.notify();
                    });
                }),
        )
        .child("Parallax look (the fallbacks, even where the OS has the view)");
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(toggle)
        .child(
            div()
                .id("controls")
                .flex_1()
                .overflow_y_scroll()
                .child(line("Switch", switch, format!("{}", state.on)))
                .child(line("Slider", slider, format!("{:.2}", state.slider)))
                .child(line("Stepper", stepper, format!("{}", state.stepper)))
                .child(line("Segmented", segmented, format!("{}", state.segment)))
                .child(line("Button", button, format!("pressed {}", state.presses)))
                .child(line("Menu", menu, format!("chose {}", state.chosen)))
                .child(line("Date", date, local(state.date)))
                .child(line("Colour", color, format!("{:?}", state.color.to_rgb()))),
        )
        .into_any_element()
}
