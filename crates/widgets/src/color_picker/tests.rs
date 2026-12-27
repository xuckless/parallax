//! gpui-base's colour picker tests (named after the source test), React Aria's HSB conversions, area keys and value
//! text as rows, each input through GPUI's test platform (keys, mouse, touch, screen reader), and the styling
//! contract's rows.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Context, Keystroke, Modifiers, Render, TestAppContext, TouchPhase, VisualTestContext,
    accesskit::{Action, ActionData},
    hsla, point,
};

use super::*;
use crate::{
    button::tests::{press, tap, touch},
    test_support::{init_with_theme, redraw_with_sheet},
    toggle_control::tests::{act, node},
};
use gpui::Focusable as _;

/// gpui-base's `parses_every_supported_hex_width` and `rejects_malformed_hex`: (text, channels and alpha).
#[test]
fn parses_every_supported_hex_width() {
    let rows = [
        ("#fff", Some(([255, 255, 255], 1.))),
        ("ffffff", Some(([255, 255, 255], 1.))),
        ("#ff000080", Some(([255, 0, 0], 128. / 255.))),
        ("#f008", Some(([255, 0, 0], 136. / 255.))),
        ("#3366CC", Some(([51, 102, 204], 1.))),
        ("#nope", None),
        ("#12", None),
        ("#1234567", None),
        ("", None),
        ("#+f0000", None),
        ("#-fffff", None),
        ("#ÿÿÿ", None),
        // React Aria Color.test.tsx, describe('hex'): the named test, then its colour.
        (
            "should parse a short hex color: #abc",
            Some(([170, 187, 204], 1.)),
        ),
        (
            "should parse a short hexa color: #abc9",
            Some(([170, 187, 204], 0.6)),
        ),
        (
            "should parse a long hex color: #abcdef",
            Some(([171, 205, 239], 1.)),
        ),
        (
            "should parse a long hexa color: #abcdef99",
            Some(([171, 205, 239], 0.6)),
        ),
        ("should throw on invalid hex value: #ggg", None),
    ];
    for (text, parsed) in rows {
        let hex = text.rsplit(": ").next().unwrap_or(text);
        assert_eq!(parse_hex(hex), parsed, "{text}");
    }
}

/// gpui-base's `formats_alpha_only_when_translucent`.
#[test]
fn formats_alpha_only_when_translucent() {
    assert_eq!(hex_string([255, 0, 0], 1.), "#FF0000");
    assert_eq!(hex_string([255, 0, 0], 0.5), "#FF000080");
    // React Aria Color.test.tsx `should parse a short hex color`: `toString('hex')`.
    assert_eq!(hex_string([170, 187, 204], 1.), "#AABBCC");
}

/// The one 0–1 → 8-bit rule (nearest step, clamped) that the picker and parallax-system's OS pickers share:
/// (name, colour, channels, hex).
#[test]
fn rgba8_rows() {
    let rgba = |r, g, b, a| Hsla::from(Rgba { r, g, b, a });
    let rows = [
        (
            "opaque blue",
            rgba(0.231, 0.51, 0.965, 1.),
            [59, 130, 246, 255],
            "#3B82F6",
        ),
        (
            "half alpha rounds up",
            rgba(1., 0., 0., 0.5),
            [255, 0, 0, 128],
            "#FF000080",
        ),
        (
            "out of range clamps",
            rgba(1.2, -0.1, 0., 1.),
            [255, 0, 0, 255],
            "#FF0000",
        ),
        (
            "just under opaque is opaque",
            rgba(0., 0., 0., 0.999),
            [0, 0, 0, 255],
            "#000000",
        ),
    ];
    for (name, color, channels, hex) in rows {
        assert_eq!(to_rgba8(color), channels, "{name}: channels");
        assert_eq!(to_rgba8(from_rgba8(channels)), channels, "{name}: back");
        assert_eq!(to_hex(color), hex, "{name}: hex");
        assert_eq!(
            from_hex(hex).map(to_rgba8),
            Some(channels),
            "{name}: from hex"
        );
    }
    assert_eq!(from_hex("#zz0000"), None, "not hex");
}

/// React Aria Color.test.tsx `hsb to rgb`: (hsb, rgb).
#[test]
fn hsb_to_rgb() {
    let rows = [
        ((0., 0., 0.), [0, 0, 0]),
        ((0., 1., 0.), [0, 0, 0]),
        ((0., 0., 100.), [255, 255, 255]),
    ];
    for ((hue, saturation, brightness), rgb) in rows {
        let color = Hsb {
            hue,
            saturation,
            brightness,
            alpha: 1.,
        };
        assert_eq!(color.rgb(), rgb, "hsb({hue}, {saturation}%, {brightness}%)");
    }
}

const WHITE: Hsb = Hsb {
    hue: 0.,
    saturation: 0.,
    brightness: 100.,
    alpha: 1.,
};

/// React Aria's `HSBColor.toRGB` and `RGBColor.toHSB` (Color.test.js values), plus the kept hue: (name, rgb, hsb
/// from it, given the colour before).
#[test]
fn hsb_converts_as_react_aria() {
    let hsb = |hue, saturation, brightness| Hsb {
        hue,
        saturation,
        brightness,
        alpha: 1.,
    };
    let rows = [
        ("red", [255, 0, 0], WHITE, hsb(0., 100., 100.)),
        ("#3366CC", [51, 102, 204], WHITE, hsb(220., 75., 80.)),
        ("cyan", [0, 255, 255], WHITE, hsb(180., 100., 100.)),
        ("white", [255, 255, 255], WHITE, hsb(0., 0., 100.)),
        // React Aria Color.test.tsx `rgb to hsb`.
        (
            "rgb to hsb: rgb(0, 0, 0)",
            [0, 0, 0],
            WHITE,
            hsb(0., 0., 0.),
        ),
        (
            "rgb to hsb: rgb(0, 1, 0)",
            [0, 1, 0],
            WHITE,
            hsb(120., 100., 0.39),
        ),
        (
            "rgb to hsb: rgb(20, 40, 60)",
            [20, 40, 60],
            WHITE,
            hsb(210., 66.67, 23.53),
        ),
        (
            "a grey keeps the hue it had",
            [128, 128, 128],
            hsb(220., 75., 80.),
            hsb(220., 0., 50.2),
        ),
        (
            "black keeps the hue and saturation it had",
            [0, 0, 0],
            hsb(220., 75., 80.),
            hsb(220., 75., 0.),
        ),
    ];
    for (name, rgb, before, expected) in rows {
        let found = Hsb::from_rgb(rgb, 1., before);
        assert_eq!(found, expected, "{name}: to HSB");
        assert_eq!(found.rgb(), rgb, "{name}: back to RGB");
    }
}

/// React Aria's `useColorArea` keys: (key, right to left) → channel and step.
#[test]
fn area_keys_step_like_react_aria() {
    use AreaChannel::{Brightness, Saturation};
    let rows = [
        ("right", false, Some((Saturation, 1.))),
        ("left", false, Some((Saturation, -1.))),
        ("up", false, Some((Brightness, 1.))),
        ("down", false, Some((Brightness, -1.))),
        ("shift-right", false, Some((Saturation, 10.))),
        ("shift-down", false, Some((Brightness, -10.))),
        ("pageup", false, Some((Brightness, 10.))),
        ("pagedown", false, Some((Brightness, -10.))),
        ("home", false, Some((Saturation, -10.))),
        ("end", false, Some((Saturation, 10.))),
        ("right", true, Some((Saturation, -1.))),
        ("home", true, Some((Saturation, 10.))),
        ("up", true, Some((Brightness, 1.))),
        ("ctrl-right", false, None),
        ("a", false, None),
    ];
    for (key, rtl, expected) in rows {
        let keystroke = Keystroke::parse(key).expect("a valid keystroke");
        assert_eq!(area_key(&keystroke, rtl), expected, "{key} rtl {rtl}");
    }
}

/// React Aria's `getAriaValueTextForChannel`: all three channels until a key step, then the stepped one.
#[test]
fn area_value_text_names_the_channels() {
    let color = Hsb {
        hue: 220.,
        saturation: 75.,
        brightness: 80.,
        alpha: 1.,
    };
    // React Aria ColorArea.test.tsx `sets input props hsb` (its colour name dropped): hsb(0, 100%, 100%).
    let red = Hsb {
        hue: 0.,
        saturation: 100.,
        brightness: 100.,
        alpha: 1.,
    };
    for (channel, text) in [
        (
            AreaChannel::Saturation,
            "Saturation: 100%, Brightness: 100%, Hue: 0°",
        ),
        (
            AreaChannel::Brightness,
            "Brightness: 100%, Saturation: 100%, Hue: 0°",
        ),
    ] {
        let found = area_value_text(red, channel, Spoken::All);
        assert_eq!(found.as_ref(), text, "sets input props hsb");
    }
    let rows = [
        (
            AreaChannel::Saturation,
            Spoken::All,
            "Saturation: 75%, Brightness: 80%, Hue: 220°",
        ),
        (
            AreaChannel::Brightness,
            Spoken::All,
            "Brightness: 80%, Saturation: 75%, Hue: 220°",
        ),
        (AreaChannel::Saturation, Spoken::Stepped, "Saturation: 75%"),
        (AreaChannel::Brightness, Spoken::Stepped, "Brightness: 80%"),
    ];
    for (channel, spoken, text) in rows {
        assert_eq!(
            area_value_text(color, channel, spoken).as_ref(),
            text,
            "{channel:?} {spoken:?}"
        );
    }
}

type Configure = fn(ColorPicker) -> ColorPicker;
type Events = Rc<RefCell<Vec<ColorPickerEvent>>>;

struct Harness {
    state: Entity<ColorPickerState>,
    configure: Configure,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(300.))
            .child((self.configure)(ColorPicker::new(&self.state)))
    }
}

struct Fixture {
    cx: VisualTestContext,
    state: Entity<ColorPickerState>,
    events: Events,
}

impl Fixture {
    fn draw(&mut self) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn hex(&mut self) -> SharedString {
        self.state.read_with(&self.cx, |state, _| state.hex())
    }

    fn color(&mut self) -> Hsb {
        self.state.read_with(&self.cx, |state, _| state.color)
    }

    fn field_text(&mut self) -> String {
        self.state
            .read_with(&self.cx, |state, cx| state.hex.read(cx).text().to_string())
    }

    /// The kinds of event since the last call: `c` a change, `r` a release.
    fn take(&mut self) -> String {
        std::mem::take(&mut *self.events.borrow_mut())
            .iter()
            .map(|event| match event {
                ColorPickerEvent::Change(_) => 'c',
                ColorPickerEvent::Release(_) => 'r',
            })
            .collect()
    }

    fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(selector).expect(selector)
    }

    fn focus_first(&mut self) {
        self.cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
    }
}

/// #3366CC (hue 220, saturation 75, brightness 80) with `configure` applied, a screen reader on.
fn fixture(cx: &mut TestAppContext, configure: Configure) -> Fixture {
    cx.update(init_with_theme);
    let events = Events::default();
    let (view, mut cx) = cx.add_window_view(|_, cx| Harness {
        state: cx.new(|cx| {
            ColorPickerState::new("pick", cx).default_value(hsla(220. / 360., 0.6, 0.5, 1.))
        }),
        configure,
    });
    let state = view.read_with(&cx, |view, _| view.state.clone());
    cx.update({
        let events = events.clone();
        |_, cx| {
            cx.subscribe(&state, move |_, event: &ColorPickerEvent, _| {
                events.borrow_mut().push(*event)
            })
            .detach()
        }
    });
    cx.simulate_a11y_activation();
    let mut f = Fixture { cx, state, events };
    f.draw();
    f
}

/// gpui-base's `default_value_reaches_the_hex_field_and_sliders`.
#[gpui::test]
fn default_value_reaches_the_hex_field_and_sliders(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| picker.alpha(true));
    assert_eq!(f.hex(), "#3366CC");
    assert_eq!(f.field_text(), "#3366CC");
    let (hue, alpha) = f.state.read_with(&f.cx, |state, cx| {
        (
            state.hue.read(cx).value().end(),
            state.alpha.read(cx).value().end(),
        )
    });
    assert_eq!((hue, alpha), (220., 100.));
}

/// The screen reader's view: a group per picker and area, a slider per channel with React Aria's value text, the hue
/// and alpha sliders, the field and a list box of swatches. (label, role, value text, numeric value).
#[gpui::test]
fn screen_readers_read_every_part(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| {
        picker
            .alpha(true)
            .accessibility_label("Accent")
            .swatch(hsla(0., 1., 0.5, 1.), "Red")
            .swatches([hsla(220. / 360., 0.6, 0.5, 1.)])
    });
    let rows: [(&str, Role, Option<&str>, Option<f64>); 9] = [
        ("Accent", Role::Group, None, None),
        ("Accent, Color picker", Role::Group, None, None),
        (
            "Saturation",
            Role::Slider,
            Some("Saturation: 75%, Brightness: 80%, Hue: 220°"),
            Some(75.),
        ),
        (
            "Brightness",
            Role::Slider,
            Some("Brightness: 80%, Saturation: 75%, Hue: 220°"),
            Some(80.),
        ),
        ("Hue", Role::Slider, Some("220°"), Some(220.)),
        ("Alpha", Role::Slider, Some("100%"), Some(100.)),
        ("Hex", Role::TextInput, Some("#3366CC"), None),
        ("Swatches", Role::ListBox, None, None),
        ("Red", Role::ListBoxOption, None, None),
    ];
    for (label, role, value, numeric) in rows {
        let (_, found) = node(&mut f.cx, label);
        assert_eq!(found.role(), role, "{label}");
        if value.is_some() {
            assert_eq!(found.value(), value, "{label}");
        }
        assert_eq!(found.numeric_value(), numeric, "{label}");
    }
    let (_, red) = node(&mut f.cx, "Red");
    assert_eq!(red.is_selected(), Some(false), "Red is not the value");
    let (_, current) = node(&mut f.cx, "#3366CC");
    assert_eq!(current.role(), Role::ListBoxOption, "named by its hex");
    assert_eq!(current.is_selected(), Some(true), "the value's swatch");
    f.draw();
}

/// React Aria's area keys through the window: (keys, saturation, brightness, the channel now focused, events).
#[gpui::test]
fn keys_move_the_area(cx: &mut TestAppContext) {
    let rows: [(&[&str], f32, f32, &str); 5] = [
        (&["right"], 76., 80., "Saturation"),
        (&["up", "up"], 75., 82., "Brightness"),
        (&["shift-left"], 65., 80., "Saturation"),
        (&["pagedown"], 75., 70., "Brightness"),
        (&["end", "end", "end"], 100., 80., "Saturation"),
    ];
    for (keys, saturation, brightness, focused) in rows {
        let mut f = fixture(cx, |picker| picker);
        f.focus_first();
        for key in keys {
            press(&mut f.cx, key);
        }
        let color = f.color();
        assert_eq!(
            (color.saturation, color.brightness),
            (saturation, brightness),
            "{keys:?}"
        );
        let (_, node) = node(&mut f.cx, focused);
        let stepped = node.value().unwrap_or_default().to_string();
        assert!(
            !stepped.contains(','),
            "{keys:?}: a key step reads its channel only: {stepped}"
        );
        assert!(
            f.take().starts_with("cr"),
            "{keys:?}: a change then a release"
        );
    }
}

/// React Aria ColorArea.test.tsx `clicking on the area chooses the color at that point` and `dragging the thumb
/// works` (Mouse Events): a click takes the colour under it; a drag follows the pointer; a release
/// comes when it lets go.
#[gpui::test]
fn the_pointer_takes_the_colour_under_it(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| picker);
    let area = f.bounds("color-area");
    f.cx.simulate_click(area.center(), Modifiers::none());
    f.draw();
    let color = f.color();
    assert_eq!(
        (color.saturation, color.brightness),
        (50., 50.),
        "the centre"
    );
    assert_eq!(f.take(), "cr");

    let from = area.center();
    let to = point(area.left() + area.size.width * 0.9, area.top());
    f.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    f.draw();
    // The first move starts GPUI's drag; the moves after it move the thumb.
    for at in [point(from.x + px(10.), from.y), to] {
        f.cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
    }
    f.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    f.draw();
    let color = f.color();
    assert_eq!((color.saturation, color.brightness), (90., 100.), "dragged");
    assert!(f.take().ends_with('r'), "a release at the end");
}

/// React Aria ColorArea.test.tsx `clicking on the area chooses the color at that point` and `dragging the thumb
/// works` (Touch Events): a finger down takes the colour under it, a drag moves it.
#[gpui::test]
fn touch_takes_and_drags_the_colour(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| picker);
    let area = f.bounds("color-area");
    tap(&mut f.cx, area.center());
    let color = f.color();
    assert_eq!((color.saturation, color.brightness), (50., 50.), "a tap");

    let start = area.center();
    let end = point(area.left() + area.size.width * 0.2, area.center().y);
    // Past the double-tap window, so the next touch is a new gesture.
    f.cx.advance_clock(Duration::from_secs(1));
    touch(&mut f.cx, TouchPhase::Started, start);
    f.draw();
    for step in 1..=4 {
        let x = start.x + (end.x - start.x) * (step as f32 / 4.);
        touch(&mut f.cx, TouchPhase::Moved, point(x, start.y));
        f.draw();
    }
    touch(&mut f.cx, TouchPhase::Ended, end);
    f.draw();
    assert_eq!(f.color().saturation, 20., "a finger drag");
}

/// A screen reader's Increment, Decrement and SetValue on each area channel, the hue slider and the field.
#[gpui::test]
fn screen_reader_actions_change_the_value(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| picker);
    act(&mut f.cx, "Saturation", Action::Increment, None);
    act(&mut f.cx, "Brightness", Action::Decrement, None);
    assert_eq!(
        (f.color().saturation, f.color().brightness),
        (76., 79.),
        "a step each"
    );
    act(
        &mut f.cx,
        "Saturation",
        Action::SetValue,
        Some(ActionData::NumericValue(42.4)),
    );
    assert_eq!(f.color().saturation, 42., "SetValue snaps to the step");
    act(&mut f.cx, "Hue", Action::Increment, None);
    assert_eq!(f.color().hue, 221., "the hue slider");
    act(
        &mut f.cx,
        "Hex",
        Action::SetValue,
        Some(ActionData::Value("#ff0000".into())),
    );
    assert_eq!(f.hex(), "#FF0000", "the field");
}

/// gpui-base's `first_hex_edit_after_set_value_previews` and `invalid_hex_leaves_preview_and_value_alone`, as typing:
/// a valid hex takes effect while typing, text that is not one is left as typed, and leaving the field shows the
/// value again.
#[gpui::test]
fn typing_a_hex_changes_the_value(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| picker);
    let field = f.state.read_with(&f.cx, |state, _| state.hex.clone());
    f.cx.update(|window, cx| {
        let handle = field.focus_handle(cx);
        window.focus(&handle, cx);
    });
    f.draw();
    for _ in 0..7 {
        press(&mut f.cx, "backspace");
    }
    f.cx.simulate_input("#00ff0");
    f.draw();
    // Typed a character at a time, #00f and #00ff were hex colours; #00ff0 is none, so the value stays.
    assert_eq!(f.hex(), "#0000FF", "not a hex: the last one typed stays");
    assert_eq!(f.field_text(), "#00ff0", "and the text as typed");
    f.cx.simulate_input("0");
    f.draw();
    assert_eq!(f.hex(), "#00FF00", "a hex takes effect");
    assert_eq!(f.field_text(), "#00ff00", "the text as typed while focused");
    press(&mut f.cx, "enter");
    f.draw();
    assert_eq!(f.field_text(), "#00FF00", "submitting shows the value");
    assert!(f.take().ends_with('r'), "and releases");

    f.cx.simulate_input("x");
    f.draw();
    assert_eq!(
        f.field_text(),
        "#00FF00x",
        "text that is no hex stays as typed"
    );
    press(&mut f.cx, "enter");
    f.draw();
    assert_eq!(
        (f.hex().to_string(), f.field_text()),
        ("#00FF00".to_string(), "#00FF00".to_string()),
        "invalid text leaves the value and comes back"
    );
}

/// A swatch: a click chooses it; arrows move between swatches and Enter chooses (React Aria's list box).
#[gpui::test]
fn swatches_choose_a_colour(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| {
        picker.swatches([hsla(0., 1., 0.5, 1.), hsla(1. / 3., 1., 0.5, 1.)])
    });
    let red = f.bounds("color-swatch-0");
    f.cx.simulate_click(red.center(), Modifiers::none());
    f.draw();
    assert_eq!(f.hex(), "#FF0000", "a click");
    assert_eq!(f.take(), "cr");
    press(&mut f.cx, "right");
    press(&mut f.cx, "enter");
    assert_eq!(f.hex(), "#00FF00", "an arrow then Enter");
}

/// React Aria ColorArea.test.tsx `no events when disabled` and `clicking and dragging on the track doesn't work when
/// disabled`: a disabled picker ignores keys, pointer and screen reader, and reads as disabled.
#[gpui::test]
fn a_disabled_picker_ignores_input(cx: &mut TestAppContext) {
    let mut f = fixture(cx, |picker| picker.disabled(true));
    f.focus_first();
    press(&mut f.cx, "right");
    let area = f.bounds("color-area");
    f.cx.simulate_click(area.center(), Modifiers::none());
    act(&mut f.cx, "Saturation", Action::Increment, None);
    assert_eq!(f.hex(), "#3366CC");
    assert_eq!(f.take(), "");
    let (_, saturation) = node(&mut f.cx, "Saturation");
    assert!(saturation.is_disabled(), "reads as disabled");
}

/// The styling contract: a root style, a part style, a part × state style (only in its state) and a motion
/// override each take effect. (row, configure, selector, expected height).
#[gpui::test]
fn styles_and_motion_refine_the_picker(cx: &mut TestAppContext) {
    let rows: [(&str, Configure, &str, f32); 4] = [
        (
            "root",
            |picker| picker.debug_selector(|| "root".into()).h(px(400.)),
            "root",
            400.,
        ),
        (
            "part",
            |picker| picker.part(ColorPickerPart::Area, |s| s.h(px(90.))),
            "color-area",
            90.,
        ),
        (
            "part x state, in its state",
            |picker| {
                picker
                    .part_state(ColorPickerPart::AreaThumb, State::Disabled, |s| {
                        s.size(px(30.))
                    })
                    .disabled(true)
            },
            "color-area-thumb",
            30.,
        ),
        (
            "part x state, outside it",
            |picker| {
                picker.part_state(ColorPickerPart::AreaThumb, State::Disabled, |s| {
                    s.size(px(30.))
                })
            },
            "color-area-thumb",
            20.,
        ),
    ];
    for (row, configure, selector, height) in rows {
        let mut f = fixture(cx, configure);
        assert_eq!(f.bounds(selector).size.height, px(height), "{row}");
    }

    // Motion: a 1 s linear thumb slide has gone part of the way after 200 ms where the theme's 150 ms is done.
    let mut f = fixture(cx, |picker| {
        picker.motion(|motion| {
            motion.thumb(parallax_motion::Timing::new(
                Duration::from_secs(1),
                parallax_motion::Curves::LINEAR,
            ))
        })
    });
    let area = f.bounds("color-area");
    let before = f.bounds("color-area-thumb").center().x;
    f.focus_first();
    press(&mut f.cx, "end");
    press(&mut f.cx, "end");
    press(&mut f.cx, "end");
    f.cx.advance_clock(Duration::from_millis(200));
    f.cx.run_until_parked();
    f.draw();
    let now = f.bounds("color-area-thumb").center().x;
    assert!(
        now > before && now < area.right() - px(10.),
        "part of the way: {before:?} → {now:?}"
    );
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.color_picker` takes effect, and the app's own
/// row beats it. (row, configure, the area's height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Configure, f32); 2] = [
        ("the sheet's row", |picker| picker, 90.),
        (
            "the app's row beats it",
            |picker| picker.part(ColorPickerPart::Area, |s| s.h(px(120.))),
            120.,
        ),
    ];
    for (row, configure, height) in rows {
        let mut f = fixture(cx, configure);
        redraw_with_sheet(&mut f.cx, |s| crate::ThemeStyles {
            color_picker: s.color_picker.part(ColorPickerPart::Area, |s| s.h(px(90.))),
            ..s
        });
        assert_eq!(f.bounds("color-area").size.height, px(height), "{row}");
    }
}
