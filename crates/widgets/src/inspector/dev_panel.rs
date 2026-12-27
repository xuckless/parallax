//! The inspector's parts for `cargo parallax dev` (docs/inspector.md): the last frames as bars, animations at a quarter
//! speed, the semantics tree and the theme's tokens. Debug builds only. Nothing here asks for a frame: it draws what is
//! known when the window draws anyway, so an idle window stays idle.

use gpui::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, ClipboardKind, Entity, Hsla,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, WindowId, canvas, deferred,
    div, fill, point, px, size,
};
use parallax_motion::{MotionSpeed, motion_speed, set_motion_speed};

use super::style_edit::{self, CONTEXT, FACTOR, LENGTH, Steps, Unit};
use super::{InspectorTokens, inspection};
use crate::blueprint::{RulerInk, hair, outline_outside};
use crate::dev::{FrameBar, Reads, SemanticsRow, edit_token, edited_tokens, undo_edits};
use crate::{
    Button, ColorPicker, ColorPickerEvent, ColorPickerState, ControlSize, SpinButton,
    SpinButtonEvent, SpinButtonState, THEME_TOKENS, Theme, ThemeToken, TokenValue,
};

/// What the panel shows under the frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tab {
    /// The picked element.
    #[default]
    Layout,
    /// What a screen reader is told.
    Semantics,
    /// The theme's tokens.
    Tokens,
}

/// The panel's buttons at its top: their names, which are their ids too.
const BUTTONS: [(&str, Press); 4] = [
    ("Layout", Press::Show(Tab::Layout)),
    ("Semantics", Press::Show(Tab::Semantics)),
    ("Tokens", Press::Show(Tab::Tokens)),
    ("Quarter speed", Press::ToggleSpeed),
];

#[derive(Clone, Copy)]
enum Press {
    Show(Tab),
    ToggleSpeed,
}

/// One window's panel.
#[derive(Default)]
pub(super) struct DevPanel {
    tab: Tab,
    /// The semantics row clicked last.
    row: Option<usize>,
    /// The token whose control is open.
    editing: Option<TokenEditor>,
}

/// The control of one token.
struct TokenEditor {
    token: &'static ThemeToken,
    control: Control,
    _changes: Subscription,
}

#[derive(Clone)]
enum Control {
    Number(Entity<SpinButtonState>),
    Color(Entity<ColorPickerState>),
}

const FRACTION: Steps = Steps {
    step: 0.05,
    page: 0.5,
    digits: 2,
    ..FACTOR
};
const MILLISECONDS: Steps = Steps {
    step: 50.,
    page: 500.,
    ..LENGTH
};

/// How many bars fit the panel at its widest, how wide and high they are: 3 px with a 1 px gap, 480 px at GPUI's 30 rem.
const BAR_WIDTH: f32 = 3.;
const BAR_STEP: f32 = 4.;
const BARS: usize = 112;
const BARS_HEIGHT: f32 = 48.;
/// A display that does not tell its refresh rate counts as one of 60 Hz.
const ASSUMED_BUDGET: std::time::Duration = std::time::Duration::from_nanos(16_666_667);

fn panel_mut(window: WindowId, cx: &mut App) -> Option<&mut DevPanel> {
    Some(&mut inspection(cx)?.open.get_mut(&window)?.dev)
}

fn do_press(press: Press, window: &mut Window, cx: &mut App) {
    match press {
        Press::Show(tab) => {
            if let Some(panel) = panel_mut(window.window_handle().window_id(), cx) {
                panel.tab = tab;
            }
            // The semantics tree is the last frame's, with the controls of the tab before. So once more after the next
            // frame, whose callbacks run before it is drawn.
            window.on_next_frame(|window, _| window.on_next_frame(|window, _| window.refresh()));
        }
        Press::ToggleSpeed => {
            let speed = match motion_speed(cx) {
                MotionSpeed::Full => MotionSpeed::Quarter,
                MotionSpeed::Quarter => MotionSpeed::Full,
            };
            set_motion_speed(speed, cx);
        }
    }
    cx.refresh_windows();
}

/// The panel's top: the frames, the tabs and the speed.
pub(super) fn top(
    tokens: InspectorTokens,
    ink: &RulerInk,
    window: &Window,
    cx: &mut App,
) -> AnyElement {
    let id = window.window_handle().window_id();
    let tab = panel_mut(id, cx).map(|panel| panel.tab);
    let slowed = motion_speed(cx) == MotionSpeed::Quarter;
    let buttons = BUTTONS.map(|(name, press)| {
        let on = match press {
            Press::Show(shows) => tab == Some(shows),
            Press::ToggleSpeed => slowed,
        };
        div()
            .id(name)
            .cursor_pointer()
            .px(tokens.space)
            .py(tokens.space / 2.)
            .border_1()
            .border_color(ink.tick)
            .rounded(tokens.space / 2.)
            .bg(match on {
                true => ink.text,
                false => ink.ground,
            })
            .text_color(match on {
                true => ink.ground,
                false => ink.text,
            })
            .child(name)
            .on_click(move |_, window, cx| do_press(press, window, cx))
    });
    div()
        .flex()
        .flex_col()
        .gap(tokens.space / 2.)
        .child(frames(id, tokens, ink, cx))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(tokens.space / 2.)
                .children(buttons),
        )
        .into_any_element()
}

/// What `cargo parallax dev` brings with it and this app was started without.
const NO_READS: &str = "Frames and semantics: run the app with cargo parallax dev";

fn frames(window: WindowId, tokens: InspectorTokens, ink: &RulerInk, cx: &App) -> AnyElement {
    let Some(reads) = cx.try_global::<Reads>().copied() else {
        return div()
            .text_color(ink.tick)
            .child(NO_READS)
            .into_any_element();
    };
    let (bars, budget) = (reads.frames)(window, BARS, cx);
    let budget = budget.unwrap_or(ASSUMED_BUDGET);
    let ms = |time: std::time::Duration| time.as_secs_f32() * 1000.;
    let dropped: u64 = bars.iter().map(|bar| bar.missed).sum();
    let last = bars.last().map_or(0., |bar| ms(bar.took));
    let summary = format!(
        "Last frame {last:.1} ms of {:.1}; {dropped} dropped in the last {}",
        ms(budget),
        bars.len()
    );
    let (ordinary, late, mark) = (ink.text, tokens.flag, ink.cursor);
    let chart = canvas(
        |_, _, _| {},
        move |area, _, window, _| {
            // The budget is half the height; what took twice as long fills it.
            let half = area.size.height / 2.;
            // A narrow panel shows the newest.
            let fit = (area.size.width / px(BAR_STEP)) as usize;
            let shown = &bars[bars.len().saturating_sub(fit)..];
            for (i, FrameBar { took, missed }) in shown.iter().enumerate() {
                let height = (half * (took.as_secs_f32() / budget.as_secs_f32()))
                    .clamp(px(1.), area.size.height);
                let at = point(
                    area.left() + px(i as f32 * BAR_STEP),
                    area.bottom() - height,
                );
                let color = match *missed > 0 || *took > budget {
                    true => late,
                    false => ordinary,
                };
                window.paint_quad(fill(Bounds::new(at, size(px(BAR_WIDTH), height)), color));
            }
            let line = size(area.size.width, px(1. / window.scale_factor()));
            hair(
                window,
                Bounds::new(point(area.left(), area.bottom() - half), line),
                mark,
            );
        },
    )
    .w_full()
    .h(px(BARS_HEIGHT));
    div()
        .flex()
        .flex_col()
        .gap(tokens.space / 4.)
        .child(chart)
        .child(summary)
        .into_any_element()
}

/// The open tab's content; `None` for the layout, which the panel draws itself.
pub(super) fn content(
    tokens: InspectorTokens,
    ink: &RulerInk,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let id = window.window_handle().window_id();
    match panel_mut(id, cx)?.tab {
        Tab::Layout => None,
        Tab::Semantics => Some(semantics(id, tokens, ink, window, cx)),
        Tab::Tokens => Some(theme_tokens(id, tokens, ink, window, cx)),
    }
}

/// Every node as an indented row, and its box in the window; a clicked row's box is filled.
fn semantics(
    id: WindowId,
    tokens: InspectorTokens,
    ink: &RulerInk,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rows = match cx.try_global::<Reads>().copied() {
        None => Err(NO_READS.to_owned()),
        Some(reads) => (reads.semantics)(window),
    };
    let rows = match rows {
        Ok(rows) => rows,
        Err(reason) => return div().child(reason).into_any_element(),
    };
    let chosen = panel_mut(id, cx).and_then(|panel| panel.row);
    let boxes: Vec<(Bounds<Pixels>, bool)> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| Some((row.bounds?, chosen == Some(i))))
        .collect();
    let overlay = canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            for (bounds, chosen) in &boxes {
                outline_outside(window, *bounds, tokens.bounds);
                if *chosen {
                    window.paint_quad(fill(*bounds, tokens.bounds.opacity(0.4)));
                }
            }
        },
    )
    .absolute()
    .size_0();
    let list = rows.into_iter().enumerate().map(
        |(
            i,
            SemanticsRow {
                depth,
                text,
                bounds: _,
            },
        )| {
            div()
                .id(("inspector-semantics", i))
                .cursor_pointer()
                .pl(tokens.space * depth as f32)
                .bg(match chosen == Some(i) {
                    true => ink.tick,
                    false => ink.ground,
                })
                .child(text)
                .on_click(move |_, window, cx| {
                    if let Some(panel) = panel_mut(id, cx) {
                        panel.row = (panel.row != Some(i)).then_some(i);
                    }
                    window.refresh();
                })
        },
    );
    div()
        .flex()
        .flex_col()
        .gap(tokens.space / 4.)
        .child(deferred(overlay))
        .children(list)
        .into_any_element()
}

/// `value` as code to assign to its token.
fn value_code(value: TokenValue) -> String {
    match value {
        TokenValue::Color(color) => format!("{}.into()", style_edit::color(color)),
        TokenValue::Length(length) => style_edit::number(Unit::Px, f32::from(length)),
        TokenValue::Number(number) => style_edit::number(Unit::Plain, number),
        TokenValue::Time(time) => format!("Duration::from_millis({})", time.as_millis()),
    }
}

/// The theme's tokens: each with its value, an edited one with its undo, the clicked one with its control.
fn theme_tokens(
    id: WindowId,
    tokens: InspectorTokens,
    ink: &RulerInk,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Ok(mut theme) = Theme::try_global(cx).cloned() else {
        return div().child("The app has set no theme").into_any_element();
    };
    let edits: Vec<(&'static ThemeToken, TokenValue)> = edited_tokens(cx).to_vec();
    let lines = |line: fn(&ThemeToken, TokenValue) -> String| {
        edits
            .iter()
            .map(|(token, value)| line(token, *value))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let code = lines(|token, value| format!("{} = {};", token.code(), value_code(value)));
    let file = lines(|token, value| format!("{} = {}", token.name(), value.text()));
    let actions = (!edits.is_empty()).then(|| {
        let copy = |name: &'static str, text: String| {
            Button::new(name)
                .size(ControlSize::Small)
                .label(name)
                .on_click(move |_, _, cx| {
                    cx.write_clipboard(
                        ClipboardKind::Standard,
                        ClipboardItem::new_string(text.clone()),
                    )
                })
        };
        div()
            .flex()
            .flex_col()
            .gap(tokens.space / 2.)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(tokens.space / 2.)
                    .child(copy("Copy as code", code.clone()))
                    .child(copy("Copy for theme.toml", file))
                    .child(
                        Button::new("inspector-undo-tokens")
                            .size(ControlSize::Small)
                            .label("Undo all")
                            .on_click(|_, _, cx| undo_edits(None, cx)),
                    ),
            )
            .child(
                div()
                    .p(tokens.space / 2.)
                    .border_1()
                    .border_color(ink.tick)
                    .children(code.lines().map(|line| div().child(line.to_owned()))),
            )
    });
    let rows: Vec<AnyElement> = THEME_TOKENS
        .iter()
        .enumerate()
        .map(|(i, token)| {
            let value = token.read(&mut theme);
            let edited = edits.iter().any(|(edited, _)| std::ptr::eq(*edited, token));
            token_row(id, i, token, value, edited, tokens, ink, window, cx)
        })
        .collect();
    div()
        .key_context(CONTEXT)
        .flex()
        .flex_col()
        .gap(tokens.space / 2.)
        .children(actions)
        .children(rows)
        .into_any_element()
}

// One row's place, token, state and look: all plain values of the one caller.
#[allow(clippy::too_many_arguments)]
fn token_row(
    id: WindowId,
    i: usize,
    token: &'static ThemeToken,
    value: TokenValue,
    edited: bool,
    tokens: InspectorTokens,
    ink: &RulerInk,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let swatch = |color: Hsla| {
        div()
            .size(tokens.text_size)
            .border_1()
            .border_color(ink.tick)
            .bg(color)
    };
    let control = panel_mut(id, cx)
        .and_then(|panel| panel.editing.as_ref())
        .filter(|editor| std::ptr::eq(editor.token, token))
        .map(|editor| editor.control.clone());
    let open = control.is_some();
    let control = control.map(|control| control_element(control, value, window, cx));
    div()
        .flex()
        .flex_col()
        .gap(tokens.space / 2.)
        .child(
            div()
                .flex()
                .items_center()
                .gap(tokens.space / 2.)
                .child(
                    div()
                        .id(("inspector-token", i))
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap(tokens.space / 2.)
                        .cursor_pointer()
                        .text_color(match edited {
                            true => ink.cursor,
                            false => ink.text,
                        })
                        .child(div().flex_1().child(token.name()))
                        .children(match value {
                            TokenValue::Color(color) => Some(swatch(color)),
                            TokenValue::Length(_) | TokenValue::Number(_) | TokenValue::Time(_) => {
                                None
                            }
                        })
                        .child(value.text())
                        .on_click(move |_, window, cx| {
                            let editor =
                                (!open).then(|| TokenEditor::new(token, value, window, cx));
                            if let Some(panel) = panel_mut(id, cx) {
                                panel.editing = editor;
                            }
                            window.refresh();
                        }),
                )
                .children(edited.then(|| {
                    Button::new(("inspector-undo-token", i))
                        .size(ControlSize::Small)
                        .label("Undo")
                        .on_click(move |_, _, cx| undo_edits(Some(token), cx))
                })),
        )
        .children(control)
        .into_any_element()
}

/// `value` as the spin button holds it, and its steps; `None` for a colour.
fn as_number(value: TokenValue) -> Option<(f64, Steps)> {
    match value {
        TokenValue::Color(_) => None,
        TokenValue::Length(length) => Some((f64::from(f32::from(length)), LENGTH)),
        TokenValue::Number(number) => Some((f64::from(number), FRACTION)),
        TokenValue::Time(time) => Some((time.as_millis() as f64, MILLISECONDS)),
    }
}

impl TokenEditor {
    fn new(
        token: &'static ThemeToken,
        value: TokenValue,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let name = token.name();
        let (control, changes) = match (value, as_number(value)) {
            (TokenValue::Color(color), _) => {
                let picker = cx.new(|cx| {
                    ColorPickerState::new(format!("inspector-{name}"), cx).default_value(color)
                });
                let changes = cx.subscribe(&picker, move |_, event, cx| match event {
                    ColorPickerEvent::Change(color) => {
                        edit_token(token, TokenValue::Color(*color), cx)
                    }
                    ColorPickerEvent::Release(_) => {}
                });
                (Control::Color(picker), changes)
            }
            (_, number) => {
                let (start, steps) = number.unwrap_or((0., LENGTH));
                let spin = cx.new(|cx| {
                    SpinButtonState::new(start, name, window, cx)
                        .range(steps.min, steps.max)
                        .steps(steps.step, steps.page)
                        .digits(steps.digits)
                });
                let changes = cx.subscribe(&spin, move |_, event, cx| match event {
                    SpinButtonEvent::Change(v) => {
                        let value = match value {
                            TokenValue::Color(color) => TokenValue::Color(color),
                            TokenValue::Length(_) => TokenValue::Length(px(*v as f32)),
                            TokenValue::Number(_) => TokenValue::Number(*v as f32),
                            TokenValue::Time(_) => {
                                TokenValue::Time(std::time::Duration::from_millis(*v as u64))
                            }
                        };
                        edit_token(token, value, cx)
                    }
                });
                (Control::Number(spin), changes)
            }
        };
        Self {
            token,
            control,
            _changes: changes,
        }
    }
}

/// The control, following `value` where something else changed it (an undo, the theme file).
fn control_element(
    control: Control,
    value: TokenValue,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match (control, value, as_number(value)) {
        (Control::Color(picker), TokenValue::Color(color), _) => {
            if crate::color_picker::to_rgba8(picker.read(cx).value())
                != crate::color_picker::to_rgba8(color)
            {
                picker.update(cx, |picker, cx| picker.set_value(color, cx));
            }
            ColorPicker::new(&picker).alpha(true).into_any_element()
        }
        (Control::Number(spin), _, Some((v, steps))) => {
            if (spin.read(cx).value() - v).abs() > steps.step {
                spin.update(cx, |spin, cx| spin.set_value(v, window, cx));
            }
            SpinButton::new("inspector-token-value", &spin).into_any_element()
        }
        (Control::Color(_) | Control::Number(_), _, _) => div().into_any_element(),
    }
}
