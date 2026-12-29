//! Every widget the check can open, one row each: what builds it, its states, its motions and what is true of it. A
//! widget has a `themed` form (the `Theme`'s look), a `generic` one (the elastic look) or both; a plugin's widget has
//! a `plugin` form. A generic row names its harness subject too, whose scripts are its motions.
//!
//! To add a widget: a function that builds it (its state through `window.use_keyed_state`) and a row in [`PLATES`].

use parallax::gpui::{
    AnyElement, App, Context, Entity, IntoElement, SharedString, Window, WindowAppearance, div,
    prelude::*, px,
};
use parallax::widgets::jiff::civil::{Time, date};
use parallax::widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState};
use parallax::widgets::text_field::{Editing, TextField};
use parallax::widgets::{
    ActiveTheme as _, AppBar, Appearance, Avatar, AvatarGroup, AvatarSize, Badge, BadgeContent,
    Banner, BottomAppBar, Button, ButtonGroup, ButtonGroupSelection, ButtonPart, ButtonVariant,
    Calendar, CalendarState, Card, Carousel, CarouselDots, CarouselState, Checkbox, CheckboxState,
    ColorPicker, ColorPickerState, Combobox, ComboboxState, ContextMenu, ControlSize, DateField,
    DateFieldState, DatePicker, DatePickerState, Dialog, Disclosure, DropdownMenu, Expander,
    Expansion, FloatingToolbar, LevelBar, LevelMode, List, ListRow, ListSection, ListStyle,
    Material, MenuBuilder as _, MenuItem, Modals, NavigationDrawer, NavigationDrawerItem,
    Placement, Popover, ProgressBar, Radio, RadioGroup, ScrollView, SearchBar, SegmentItem,
    SegmentedControl, Select, SelectItem, SelectState, Skeleton, SkeletonShape, Slider,
    SliderState, SpinButton, SpinButtonState, Spinner, SplitButton, Status, Switch, TabBar,
    TabBarItem, TabItem, Tabs, TimeDial, TimeDialState, TimeField, TimeFieldState, Toast,
    ToastIcon, ToastTimeout, Toasts, Tooltip, VirtualList, VirtualListState, generic,
};
use parallax_charts::{BarChart, LineChart};
use parallax_command_palette::{Command, CommandGroup, CommandItem, CommandState};
use parallax_data_table::{Column, DataTable, TableDelegate, TableState};

use super::rules::Level;
use crate::subjects::{self, New};
use parallax::icons::icon;

/// What a state asks of the builder; everything else a state is comes from real input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    pub disabled: bool,
    /// Longer words than the widget's size expects.
    pub long: bool,
    /// The value is wrong (a field's error).
    pub invalid: bool,
}

#[derive(Clone, Copy)]
pub enum Make {
    Build(fn(Ask, &mut Window, &mut App) -> AnyElement),
    /// The harness subject's own element: for a generic widget that has no builder yet.
    Subject(New),
}

/// A real input on a plate. Points are fractions of the widget's box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Hover,
    Away,
    Press,
    Release,
    Click,
    ClickAt(f32, f32),
    Key(&'static str),
    RightClick,
    /// The keyboard's focus, by Tab.
    Focus,
    Wait(f64),
    /// The end of one of the subject's own scripts.
    Script(&'static str),
}

/// What is true of a widget, for the rules that need to know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trait {
    /// Its content sits in the middle of its body, across too.
    Centred,
    /// Only its edge or fill shows that it is a control: 3:1 against the page.
    Edged,
    /// It takes the keyboard focus.
    Focusable,
    /// A press on it moves its value there.
    Drags,
    /// A strip of tabs.
    Strip,
    /// A surface with a shadow of this level.
    Raised(Level),
    /// It moves for as long as it shows, or blinks a caret.
    Loops,
    /// Its height is one of the theme's control sizes.
    Control,
    /// Halves that belong together: at most this much page between them, logical px.
    Joined(f32),
    /// A surface that must differ from the page.
    Surface,
    /// It is as wide as its column: only its height is its own.
    Fills,
    /// Nothing but words, or a shape with room around it by design: its box is not its paint.
    Loose,
}

pub struct State {
    pub name: &'static str,
    pub ask: Ask,
    pub steps: &'static [Step],
}

/// A motion driven by real input: (seconds from its start, input).
pub struct Move {
    pub name: &'static str,
    pub steps: &'static [(f64, Step)],
}

pub struct Plate {
    /// `widget/form`.
    pub id: &'static str,
    pub make: Make,
    /// The column it is given, logical px; None: as wide as it wants.
    pub width: Option<f32>,
    /// The page around it, logical px.
    pub room: (f32, f32),
    /// Where on it the pointer goes.
    pub at: (f32, f32),
    pub traits: &'static [Trait],
    pub states: &'static [State],
    pub moves: &'static [Move],
    /// The harness subject whose scripts are its motions.
    pub scripts: Option<New>,
    /// Rules that do not apply here, and why: the report keeps them as notes.
    pub excused: &'static [Excuse],
}

/// (rule, words its finding holds, why it is no fault here): the finding becomes a note.
pub type Excuse = (&'static str, &'static str, &'static str);

impl Plate {
    pub fn is(&self, what: Trait) -> bool {
        self.traits.contains(&what)
    }
    pub fn widget(&self) -> &'static str {
        self.id.split('/').next().unwrap_or(self.id)
    }
    pub fn form(&self) -> &'static str {
        self.id.split('/').nth(1).unwrap_or("")
    }
    pub fn level(&self) -> Option<Level> {
        self.traits.iter().find_map(|t| match t {
            Trait::Raised(level) => Some(*level),
            _ => None,
        })
    }
}

const ASK: Ask = Ask {
    disabled: false,
    long: false,
    invalid: false,
};
const fn state(name: &'static str, steps: &'static [Step]) -> State {
    State {
        name,
        ask: ASK,
        steps,
    }
}
const REST: State = state("rest", &[]);
const HOVER: State = state("hover", &[Step::Hover]);
const PRESS: State = state("press", &[Step::Press]);
const FOCUS: State = state("focus", &[Step::Focus]);
/// The arrow keys go over what a widget holds: down its rows, across its tabs.
const DOWN: State = state("arrow", &[Step::Focus, Step::Key("down")]);
const ACROSS: State = state("arrow", &[Step::Focus, Step::Key("right")]);
const OPEN: State = state("open", &[Step::Click]);
/// A tooltip waits before it shows.
const SHOWN: State = state("open", &[Step::Hover, Step::Wait(1.)]);
const DISABLED: State = State {
    name: "disabled",
    ask: Ask {
        disabled: true,
        ..ASK
    },
    steps: &[],
};
const LONG: State = State {
    name: "long",
    ask: Ask { long: true, ..ASK },
    steps: &[],
};
const INVALID: State = State {
    name: "invalid",
    ask: Ask {
        invalid: true,
        ..ASK
    },
    steps: &[],
};

const STILL: &[State] = &[REST];
const PRESSABLE: &[State] = &[REST, HOVER, PRESS, FOCUS, DISABLED];
const CHOICE: &[State] = &[REST, HOVER, FOCUS, DISABLED, LONG];
const CHOICE_KEYS: &[State] = &[REST, HOVER, FOCUS, ACROSS, DISABLED, LONG];
const FIELD: &[State] = &[REST, FOCUS, INVALID, DISABLED];
const OPENS: &[State] = &[REST, HOVER, FOCUS, DISABLED, OPEN];
/// A press on a combobox's words places the caret; one on its arrow opens the list.
const BY_ARROW: &[State] = &[
    REST,
    HOVER,
    FOCUS,
    DISABLED,
    state("open", &[Step::ClickAt(0.92, 0.5)]),
];
const OPEN_ONLY: &[State] = &[REST, OPEN];
const SCRIPTED_OPEN: &[State] = &[REST, state("open", &[Step::Script("open")])];

const HOVERS: Move = Move {
    name: "hover",
    steps: &[(0.1, Step::Hover), (0.6, Step::Away)],
};
const PRESSES: Move = Move {
    name: "press",
    steps: &[(0.1, Step::Press), (0.5, Step::Release)],
};
const TOGGLES: Move = Move {
    name: "toggle",
    steps: &[(0.1, Step::Click), (0.9, Step::Click)],
};
/// Turned back a third of the way: it must go on from where it is.
const TURNS: Move = Move {
    name: "interrupt",
    steps: &[(0.1, Step::Click), (0.16, Step::Click)],
};
const OPENS_CLOSES: Move = Move {
    name: "open",
    steps: &[(0.1, Step::Click), (0.9, Step::Key("escape"))],
};
const OPENS_TURNS: Move = Move {
    name: "interrupt",
    steps: &[(0.1, Step::Click), (0.16, Step::Key("escape"))],
};
const ARROW: &[Move] = &[
    Move {
        name: "open",
        steps: &[(0.1, Step::ClickAt(0.92, 0.5)), (0.9, Step::Key("escape"))],
    },
    Move {
        name: "interrupt",
        steps: &[(0.1, Step::ClickAt(0.92, 0.5)), (0.16, Step::Key("escape"))],
    },
];
const PICKS: Move = Move {
    name: "pick",
    steps: &[
        (0.1, Step::ClickAt(0.85, 0.5)),
        (0.9, Step::ClickAt(0.15, 0.5)),
    ],
};
const PICKS_TURNS: Move = Move {
    name: "interrupt",
    steps: &[
        (0.1, Step::ClickAt(0.85, 0.5)),
        (0.18, Step::ClickAt(0.15, 0.5)),
    ],
};
const BAR: &[Move] = &[HOVERS, PRESSES, PICKS, PICKS_TURNS];
const TIP: Move = Move {
    name: "open",
    steps: &[(0.1, Step::Hover), (1.4, Step::Away)],
};

const BUTTON: &[Move] = &[HOVERS, PRESSES];
const TOGGLE: &[Move] = &[TOGGLES, TURNS];
const POPUP: &[Move] = &[OPENS_CLOSES, OPENS_TURNS];
const PICK: &[Move] = &[PICKS, PICKS_TURNS];

pub const BASE: Plate = Plate {
    id: "",
    make: Make::Build(|_, _, _| div().into_any_element()),
    width: None,
    room: (440., 300.),
    at: (0.5, 0.5),
    traits: &[],
    states: STILL,
    moves: &[],
    scripts: None,
    excused: &[],
};

/// Starts what the plugins need.
pub fn init(cx: &mut App) {
    parallax_data_table::init(cx);
    parallax_command_palette::init(cx);
    parallax_rich_text::init(cx);
}

/// A panel's rows show as its edge passes them, in one frame if it is that fast.
const BY_EDGE: Excuse = (
    "motion.jump",
    "opacity moves",
    "a row shows as fast as the panel's edge passes it",
);
const ROWS: &[Excuse] = &[BY_EDGE];
const MENU_ROWS: &[Excuse] = &[
    BY_EDGE,
    (
        "motion.pops",
        "goes at",
        "the highlight leaves a row at once and lights the next one up",
    ),
];

const FRUIT: [&str; 4] = ["Apple", "Banana", "Cherry", "Grape"];

/// Every plate, in the order they are listed and run.
pub const PLATES: &[Plate] = &[
    Plate {
        id: "button/themed",
        make: Make::Build(|a, _, _| themed_button(a, ButtonVariant::Primary)),
        traits: &[Trait::Control, Trait::Centred, Trait::Focusable],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "button-secondary/themed",
        make: Make::Build(|a, _, _| themed_button(a, ButtonVariant::Secondary)),
        traits: &[Trait::Control, Trait::Centred, Trait::Focusable],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "button-outline/themed",
        make: Make::Build(|a, _, _| themed_button(a, ButtonVariant::Outline)),
        traits: &[Trait::Control, Trait::Centred, Trait::Focusable],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "button-ghost/themed",
        make: Make::Build(|a, _, _| themed_button(a, ButtonVariant::Ghost)),
        traits: &[Trait::Centred, Trait::Focusable, Trait::Loose],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "button-glass/themed",
        make: Make::Build(|a, _, cx| {
            let glass = super::glass::KINDS[1].1(match cx.theme().appearance {
                Appearance::Light => WindowAppearance::Light,
                Appearance::Dark => WindowAppearance::Dark,
            });
            Button::new("b")
                .variant(ButtonVariant::Ghost)
                .disabled(a.disabled)
                .part(ButtonPart::Surface, move |s| s.backdrop(glass))
                .child("Save")
                .into_any_element()
        }),
        traits: &[Trait::Centred, Trait::Focusable, Trait::Loose],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "button-elevated/themed",
        make: Make::Build(|a, _, _| themed_button(a, ButtonVariant::Elevated)),
        traits: &[
            Trait::Centred,
            Trait::Focusable,
            Trait::Raised(Level::Small),
        ],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "button-danger/themed",
        make: Make::Build(|a, _, _| themed_button(a, ButtonVariant::Danger)),
        traits: &[Trait::Control, Trait::Centred, Trait::Focusable],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "button/generic",
        make: Make::Build(|a, _, _| {
            generic::Button::new("b", "Save")
                .disabled(a.disabled)
                .into_any_element()
        }),
        traits: &[Trait::Control, Trait::Centred, Trait::Focusable],
        states: PRESSABLE,
        moves: BUTTON,
        scripts: Some(subjects::button::new),
        ..BASE
    },
    Plate {
        id: "row/themed",
        make: Make::Build(control_row),
        room: (900., 200.),
        traits: &[Trait::Loose],
        ..BASE
    },
    Plate {
        id: "signs/themed",
        make: Make::Build(|_, _, cx| signs(cx).into_any_element()),
        room: (640., 480.),
        traits: &[Trait::Loose],
        ..BASE
    },
    Plate {
        id: "button-group/themed",
        excused: &[(
            "motion.overshoot",
            "",
            "the middle button makes room for one neighbour, then for the other",
        )],
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            ButtonGroup::new("bg")
                .selection(ButtonGroupSelection::Single(Some(*on.read(cx))))
                .items(words(a).map(|name| SegmentItem::new(name).disabled(a.disabled)))
                .on_select(keep(&on))
                .into_any_element()
        }),
        traits: &[Trait::Focusable],
        states: CHOICE,
        moves: PICK,
        ..BASE
    },
    Plate {
        id: "button-group/generic",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 1u8);
            generic::ButtonGroup::new(
                "bg",
                parallax::widgets::button_group::elastic::Mode::Single,
                *on.read(cx),
                words(a),
            )
            .disabled(a.disabled)
            .on_change(keep_ref(&on))
            .into_any_element()
        }),
        traits: &[Trait::Focusable],
        states: CHOICE,
        moves: PICK,
        scripts: Some(subjects::button_group::new),
        ..BASE
    },
    Plate {
        id: "split-button/themed",
        make: Make::Build(|a, _, _| {
            SplitButton::new("sb")
                .label("Save")
                .variant(ButtonVariant::Primary)
                .disabled(a.disabled)
                .items(["Save as", "Save a copy", "Export"].map(MenuItem::new))
                .into_any_element()
        }),
        at: (0.25, 0.5),
        traits: &[Trait::Control, Trait::Joined(1.), Trait::Focusable],
        states: PRESSABLE,
        moves: &[
            HOVERS,
            PRESSES,
            Move {
                name: "open",
                steps: &[(0.1, Step::ClickAt(0.85, 0.5)), (0.9, Step::Key("escape"))],
            },
        ],
        ..BASE
    },
    Plate {
        id: "split-button/generic",
        make: Make::Subject(subjects::split_button::new),
        traits: &[Trait::Focusable],
        states: PRESSABLE,
        moves: &[],
        scripts: Some(subjects::split_button::new),
        ..BASE
    },
    Plate {
        id: "spin-button/themed",
        make: Make::Build(|_, window, cx| {
            let spin = window.use_keyed_state("spin", cx, |window, cx| {
                SpinButtonState::new(42., "Spin", window, cx).range(0., 100.)
            });
            SpinButton::new("sp", &spin)
                .accessibility_label("Amount")
                .into_any_element()
        }),
        at: (0.92, 0.25),
        traits: &[Trait::Control, Trait::Focusable, Trait::Edged],
        states: &[REST, HOVER, FOCUS],
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "spin-button/generic",
        make: Make::Build(|a, window, cx| {
            let n = kept(window, cx, 4i32);
            generic::SpinButton::new("sp", *n.read(cx), "Guests")
                .range(0, 10, 1)
                .disabled(a.disabled)
                .on_change(keep_ref(&n))
                .into_any_element()
        }),
        at: (0.92, 0.5),
        traits: &[Trait::Control, Trait::Focusable],
        states: PRESSABLE,
        moves: BUTTON,
        scripts: Some(subjects::spin_button::new),
        ..BASE
    },
    Plate {
        id: "checkbox/themed",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, CheckboxState::Unchecked);
            Checkbox::new("cb")
                .state(*on.read(cx))
                .disabled(a.disabled)
                .child("Remember me")
                .on_change(keep_click(&on))
                .into_any_element()
        }),
        at: (0.1, 0.5),
        traits: &[Trait::Focusable, Trait::Edged, Trait::Loose],
        states: PRESSABLE,
        moves: TOGGLE,
        ..BASE
    },
    Plate {
        id: "checkbox/generic",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, false);
            generic::Checkbox::new("cb", *on.read(cx))
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        traits: &[Trait::Focusable, Trait::Edged],
        states: PRESSABLE,
        moves: TOGGLE,
        scripts: Some(subjects::checkbox::new),
        ..BASE
    },
    Plate {
        id: "radio/themed",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            RadioGroup::new("rg")
                .accessibility_label("Size")
                .selected_index(Some(*on.read(cx)))
                .on_change(keep_click(&on))
                .radios(
                    FRUIT
                        .iter()
                        .take(3)
                        .enumerate()
                        .map(|(i, name)| Radio::new(("r", i)).disabled(a.disabled).child(*name)),
                )
                .into_any_element()
        }),
        at: (0.2, 0.5),
        traits: &[Trait::Focusable, Trait::Edged, Trait::Loose],
        states: PRESSABLE,
        moves: &[TOGGLES],
        ..BASE
    },
    Plate {
        id: "radio/generic",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, Some(0usize));
            generic::RadioGroup::new("rg", *on.read(cx), FRUIT.into_iter().take(3))
                .disabled(a.disabled)
                .width(200.)
                .on_change({
                    let on = on.clone();
                    move |ix: &usize, window, cx| set(&on, Some(*ix), window, cx)
                })
                .into_any_element()
        }),
        at: (0.2, 0.5),
        traits: &[Trait::Focusable, Trait::Edged, Trait::Loose],
        states: PRESSABLE,
        moves: &[TOGGLES],
        scripts: Some(subjects::radio::new),
        ..BASE
    },
    Plate {
        id: "switch/themed",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, false);
            Switch::new("sw")
                .accessibility_label("Wi-Fi")
                .checked(*on.read(cx))
                .disabled(a.disabled)
                .on_change(keep_click(&on))
                .into_any_element()
        }),
        traits: &[Trait::Focusable, Trait::Edged],
        states: PRESSABLE,
        moves: TOGGLE,
        ..BASE
    },
    Plate {
        id: "switch/generic",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, false);
            generic::Switch::new("sw", *on.read(cx))
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        traits: &[Trait::Focusable, Trait::Edged],
        states: PRESSABLE,
        moves: TOGGLE,
        scripts: Some(subjects::switch::new),
        ..BASE
    },
    Plate {
        id: "slider/themed",
        make: Make::Build(|a, window, cx| {
            let value = window.use_keyed_state("slider", cx, |_, _| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(40.)
            });
            Slider::new(&value)
                .accessibility_label("Volume")
                .disabled(a.disabled)
                .into_any_element()
        }),
        width: Some(240.),
        at: (0.4, 0.5),
        traits: &[
            Trait::Drags,
            Trait::Focusable,
            Trait::Edged,
            Trait::Fills,
            Trait::Loose,
        ],
        states: PRESSABLE,
        moves: PICK,
        ..BASE
    },
    Plate {
        id: "slider-disabled/themed",
        make: Make::Build(|_, window, cx| {
            let value = window.use_keyed_state("slider", cx, |_, _| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(40.)
            });
            Slider::new(&value)
                .accessibility_label("Volume")
                .disabled(true)
                .into_any_element()
        }),
        width: Some(240.),
        at: (0.4, 0.5),
        traits: &[
            Trait::Drags,
            Trait::Focusable,
            Trait::Edged,
            Trait::Fills,
            Trait::Loose,
        ],
        states: &[REST],
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "slider/generic",
        make: Make::Build(|a, window, cx| {
            let value = kept(window, cx, 40f32);
            let slider = generic::Slider::new("sl", *value.read(cx))
                .width(240.)
                .disabled(a.disabled)
                .on_change(keep_ref(&value));
            slider.into_any_element()
        }),
        at: (0.4067, 0.75),
        traits: &[Trait::Drags, Trait::Focusable, Trait::Edged],
        states: PRESSABLE,
        moves: &[Move {
            name: "pick",
            steps: &[
                (0.1, Step::ClickAt(0.85, 0.75)),
                (0.9, Step::ClickAt(0.15, 0.75)),
            ],
        }],
        scripts: Some(subjects::slider::new),
        ..BASE
    },
    Plate {
        id: "slider-disabled/generic",
        make: Make::Build(|_, window, cx| {
            let value = kept(window, cx, 40f32);
            let slider = generic::Slider::new("sl", *value.read(cx))
                .width(240.)
                .disabled(true)
                .on_change(keep_ref(&value));
            slider.into_any_element()
        }),
        at: (0.4067, 0.75),
        traits: &[Trait::Drags, Trait::Focusable, Trait::Edged],
        states: &[REST],
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "segmented/themed",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            SegmentedControl::new("sg")
                .accessibility_label("Period")
                .selected(*on.read(cx))
                .disabled(a.disabled)
                .segments(words(a).map(SegmentItem::new))
                .on_change(keep(&on))
                .into_any_element()
        }),
        traits: &[Trait::Control, Trait::Focusable],
        states: CHOICE_KEYS,
        moves: PICK,
        ..BASE
    },
    Plate {
        id: "segmented/generic",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            generic::Segmented::new("sg", *on.read(cx), words(a))
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        traits: &[Trait::Control, Trait::Focusable],
        states: CHOICE,
        moves: PICK,
        scripts: Some(subjects::segmented::new),
        ..BASE
    },
    Plate {
        id: "text-field/themed",
        make: Make::Build(|a, window, cx| {
            let field = window.use_keyed_state("field", cx, |window, cx| {
                let mut field = TextField::new("f", cx).label("Email");
                field.set_text("Hello", window, cx);
                if a.invalid {
                    field = field.invalid("Not an address");
                }
                if a.disabled {
                    field = field.editing(Editing::Disabled);
                }
                field
            });
            field.into_any_element()
        }),
        width: Some(240.),
        traits: &[
            Trait::Focusable,
            Trait::Edged,
            Trait::Loops,
            Trait::Fills,
            Trait::Loose,
        ],
        states: FIELD,
        ..BASE
    },
    Plate {
        id: "text-field/generic",
        make: Make::Build(|a, _, _| {
            generic::TextField::new("f", "Hello")
                .label("Email")
                .width(240.)
                .disabled(a.disabled)
                .invalid(a.invalid)
                .into_any_element()
        }),
        traits: &[Trait::Focusable, Trait::Edged, Trait::Loops, Trait::Fills],
        states: FIELD,
        scripts: Some(subjects::text_field::new),
        ..BASE
    },
    Plate {
        id: "select/themed",
        excused: ROWS,
        make: Make::Build(|a, window, cx| {
            let state = window.use_keyed_state("select", cx, |_, cx| {
                SelectState::new(FRUIT.map(SelectItem::new).to_vec(), Some(1), cx)
            });
            Select::new("se", &state)
                .label("Fruit")
                .disabled(a.disabled)
                .into_any_element()
        }),
        width: Some(240.),
        room: (440., 360.),
        at: (0.5, 0.75),
        traits: &[
            Trait::Focusable,
            Trait::Edged,
            Trait::Fills,
            Trait::Loose,
            Trait::Raised(Level::Medium),
        ],
        states: OPENS,
        moves: POPUP,
        ..BASE
    },
    Plate {
        id: "select-described/themed",
        excused: ROWS,
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("select", cx, |_, cx| {
                let items = ["Typography", "Paragraph", "Legibility"]
                    .map(|name| SelectItem::new(name).description("Ragged, justly gripping"));
                SelectState::new(items.to_vec(), Some(1), cx)
            });
            Select::new("se", &state).label("Text").into_any_element()
        }),
        width: Some(240.),
        room: (440., 420.),
        at: (0.5, 0.75),
        traits: &[
            Trait::Edged,
            Trait::Fills,
            Trait::Loose,
            Trait::Raised(Level::Medium),
        ],
        states: OPEN_ONLY,
        ..BASE
    },
    Plate {
        id: "select/generic",
        excused: &[
            BY_EDGE,
            (
                "geometry.table",
                "indicator flush",
                "the closed field's row: open, the line rides the list's lower edge",
            ),
        ],
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, Some(1usize));
            generic::Select::new("se", *on.read(cx), FRUIT)
                .label("Fruit")
                .width(240.)
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        room: (440., 360.),
        at: (0.5, 0.4),
        traits: &[
            Trait::Focusable,
            Trait::Edged,
            Trait::Fills,
            Trait::Raised(Level::Medium),
        ],
        states: OPENS,
        moves: POPUP,
        scripts: Some(subjects::select::new),
        ..BASE
    },
    Plate {
        id: "select-list/generic",
        make: Make::Subject(subjects::select_list::new),
        room: (440., 420.),
        traits: &[Trait::Raised(Level::Medium)],
        scripts: Some(subjects::select_list::new),
        ..BASE
    },
    Plate {
        id: "combobox/themed",
        excused: ROWS,
        make: Make::Build(|a, window, cx| {
            let state = window.use_keyed_state("combo", cx, |window, cx| {
                ComboboxState::new(
                    FRUIT.map(SelectItem::new).to_vec(),
                    Some(1),
                    |cx| TextField::new("combo-field", cx),
                    window,
                    cx,
                )
            });
            Combobox::new("co", &state)
                .label("Fruit")
                .disabled(a.disabled)
                .into_any_element()
        }),
        width: Some(240.),
        room: (440., 360.),
        at: (0.5, 0.75),
        traits: &[
            Trait::Focusable,
            Trait::Edged,
            Trait::Loops,
            Trait::Fills,
            Trait::Loose,
            Trait::Raised(Level::Medium),
        ],
        states: BY_ARROW,
        moves: ARROW,
        ..BASE
    },
    Plate {
        id: "combobox/generic",
        excused: ROWS,
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, Some(1usize));
            generic::Combobox::new("co", *on.read(cx), FRUIT)
                .label("Fruit")
                .width(240.)
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        room: (440., 360.),
        at: (0.5, 0.4),
        traits: &[
            Trait::Focusable,
            Trait::Edged,
            Trait::Loops,
            Trait::Fills,
            Trait::Raised(Level::Medium),
        ],
        states: BY_ARROW,
        moves: ARROW,
        scripts: Some(subjects::combobox::new),
        ..BASE
    },
    Plate {
        id: "menu/themed",
        excused: ROWS,
        make: Make::Build(|a, _, _| {
            DropdownMenu::new("me")
                .accessibility_label("Edit")
                .trigger(
                    Button::new("me-b")
                        .variant(ButtonVariant::Secondary)
                        .disabled(a.disabled)
                        .child("Edit"),
                )
                .items([
                    MenuItem::new("Cut").shortcut("Ctrl+X"),
                    MenuItem::new("Copy").shortcut("Ctrl+C"),
                    MenuItem::separator(),
                    MenuItem::checkbox("Word wrap", true),
                    MenuItem::new("Delete").danger(),
                ])
                .into_any_element()
        }),
        room: (440., 380.),
        traits: &[
            Trait::Centred,
            Trait::Focusable,
            Trait::Raised(Level::Medium),
        ],
        states: OPENS,
        moves: POPUP,
        ..BASE
    },
    Plate {
        id: "submenu/themed",
        excused: MENU_ROWS,
        make: Make::Build(|_, _, _| {
            DropdownMenu::new("me")
                .accessibility_label("Edit")
                .trigger(
                    Button::new("me-b")
                        .variant(ButtonVariant::Secondary)
                        .child("Edit"),
                )
                .items([
                    MenuItem::new("Cut"),
                    MenuItem::submenu(
                        "Paste as",
                        ["Plain text", "Quotation", "Link"].map(MenuItem::new),
                    ),
                    MenuItem::new("Delete").danger(),
                ])
                .into_any_element()
        }),
        room: (440., 380.),
        at: (0.3, 0.4),
        traits: &[Trait::Centred, Trait::Raised(Level::Medium)],
        states: &[state(
            "open",
            &[
                Step::Click,
                Step::Key("down"),
                Step::Key("down"),
                Step::Key("right"),
            ],
        )],
        moves: &[Move {
            name: "open",
            steps: &[
                (0.1, Step::Click),
                (0.4, Step::Key("down")),
                (0.45, Step::Key("down")),
                (0.6, Step::Key("right")),
                (1.1, Step::Key("enter")),
            ],
        }],
        ..BASE
    },
    Plate {
        id: "submenu-next/themed",
        excused: MENU_ROWS,
        make: Make::Build(|_, _, _| {
            DropdownMenu::new("me")
                .accessibility_label("Edit")
                .trigger(
                    Button::new("me-b")
                        .variant(ButtonVariant::Secondary)
                        .child("Edit"),
                )
                .items([
                    MenuItem::submenu(
                        "Paste as",
                        ["Plain text", "Quotation", "Link"].map(MenuItem::new),
                    ),
                    MenuItem::submenu(
                        "Move to",
                        ["Inbox", "Archive", "Drafts", "A new folder"].map(MenuItem::new),
                    ),
                    MenuItem::new("Delete").danger(),
                ])
                .into_any_element()
        }),
        room: (440., 380.),
        at: (0.3, 0.4),
        traits: &[Trait::Centred, Trait::Raised(Level::Medium)],
        moves: &[Move {
            name: "next",
            steps: &[
                (0.1, Step::Click),
                (0.6, Step::ClickAt(0.5, 1.8)),
                (1.2, Step::ClickAt(0.5, 2.9)),
                (1.8, Step::ClickAt(0.5, 1.8)),
            ],
        }],
        ..BASE
    },
    Plate {
        id: "menu/generic",
        excused: ROWS,
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            generic::Menu::new("me", *on.read(cx), FRUIT)
                .title("Fruit")
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        room: (440., 380.),
        at: (0.12, 0.08),
        traits: &[Trait::Focusable, Trait::Raised(Level::Medium)],
        states: OPENS,
        moves: POPUP,
        scripts: Some(subjects::menu::new),
        ..BASE
    },
    Plate {
        id: "context-menu/themed",
        make: Make::Build(|_, _, _| {
            ContextMenu::new("cm")
                .accessibility_label("Row")
                .items(["Open", "Rename", "Delete"].map(MenuItem::new))
                .child(div().w(px(160.)).h(px(40.)).child("Right-click here"))
                .into_any_element()
        }),
        room: (440., 380.),
        traits: &[Trait::Loose, Trait::Raised(Level::Medium)],
        states: &[REST, state("open", &[Step::Hover, Step::RightClick])],
        ..BASE
    },
    Plate {
        id: "popover/themed",
        excused: &[
            TRIGGER[0],
            (
                "motion.exit",
                "",
                "its box is there early, for its words, which come in one piece",
            ),
        ],
        make: Make::Build(|a, _, _| {
            Popover::new("po")
                .accessibility_label("Details")
                .trigger(
                    Button::new("po-b")
                        .variant(ButtonVariant::Secondary)
                        .disabled(a.disabled)
                        .child("Details"),
                )
                .content(|_, _, _| div().w(px(180.)).child("Saved files stay on this device."))
                .into_any_element()
        }),
        traits: &[
            Trait::Centred,
            Trait::Focusable,
            Trait::Raised(Level::Medium),
        ],
        states: OPENS,
        moves: POPUP,
        ..BASE
    },
    Plate {
        id: "popover/generic",
        excused: ROWS,
        make: Make::Build(|a, w, cx| overlay(OverlayKind::Popover, a, w, cx)),
        traits: &[Trait::Raised(Level::Medium), Trait::Focusable],
        states: OPENS,
        moves: POPUP,
        scripts: Some(subjects::popover::new),
        ..BASE
    },
    Plate {
        id: "tooltip/themed",
        excused: TRIGGER,
        make: Make::Build(|_, _, _| {
            Tooltip::new("ti", "Bold text")
                .trigger(Button::new("ti-b").child("Bold"))
                .into_any_element()
        }),
        traits: &[
            Trait::Centred,
            Trait::Focusable,
            Trait::Raised(Level::Small),
        ],
        states: &[REST, SHOWN],
        moves: &[TIP],
        ..BASE
    },
    Plate {
        id: "tooltip/generic",
        make: Make::Subject(subjects::tooltip::new),
        at: (0.5, 0.8),
        states: &[REST, SHOWN],
        scripts: Some(subjects::tooltip::new),
        ..BASE
    },
    Plate {
        id: "dialog/themed",
        excused: TRIGGER,
        make: Make::Build(|_, _, _| opener("Delete", open_dialog)),
        room: (720., 460.),
        traits: &[Trait::Focusable, Trait::Raised(Level::Large)],
        states: OPEN_ONLY,
        // By a key it comes up where it stands, whatever the pointer rests on.
        moves: &[
            OPENS_CLOSES,
            OPENS_TURNS,
            Move {
                name: "key",
                steps: &[
                    (0.1, Step::Focus),
                    (0.2, Step::Hover),
                    (0.4, Step::Key("enter")),
                ],
            },
        ],
        ..BASE
    },
    Plate {
        id: "sheet/themed",
        excused: TRIGGER,
        make: Make::Build(|_, _, _| opener("Filters", open_sheet)),
        room: (720., 460.),
        traits: &[Trait::Focusable, Trait::Raised(Level::Large)],
        states: OPEN_ONLY,
        moves: POPUP,
        ..BASE
    },
    Plate {
        id: "dialog/generic",
        states: OPENS,
        moves: POPUP,
        make: Make::Build(|a, w, cx| overlay(OverlayKind::Dialog, a, w, cx)),
        room: (560., 460.),
        traits: &[Trait::Raised(Level::Large), Trait::Focusable],
        scripts: Some(subjects::dialog::new),
        ..BASE
    },
    Plate {
        id: "toast/themed",
        excused: TRIGGER,
        make: Make::Build(|_, _, _| opener("Save", open_toast)),
        room: (520., 400.),
        traits: &[Trait::Raised(Level::Large)],
        states: OPEN_ONLY,
        moves: &[Move {
            name: "open",
            steps: &[(0.1, Step::Click)],
        }],
        ..BASE
    },
    Plate {
        id: "toast-danger/themed",
        excused: TRIGGER,
        make: Make::Build(|_, _, _| {
            opener("Save", |window, cx| {
                let toast = Toast::new("Upload failed")
                    .id("t")
                    .description("Check the connection.")
                    .status(Status::Danger)
                    .action("Retry", |_, _| ())
                    .timeout(ToastTimeout::Never);
                shown(Toasts::show(window, cx, toast));
            })
        }),
        room: (520., 400.),
        traits: &[Trait::Raised(Level::Large)],
        states: OPEN_ONLY,
        ..BASE
    },
    Plate {
        id: "toast-change/themed",
        excused: TRIGGER,
        make: Make::Build(|_, window, cx| {
            let step = kept(window, cx, 0usize);
            let at = *step.read(cx);
            Button::new("op")
                .variant(ButtonVariant::Secondary)
                .child("Save")
                .on_click(move |_, window, cx| {
                    let toast = match at {
                        0 => Toast::new("Uploading").icon(ToastIcon::Spinner),
                        1 => Toast::new("Uploaded")
                            .description("Three photos are on the server now.")
                            .status(Status::Success),
                        _ => Toast::new("A second one"),
                    };
                    let id = if at < 2 { "up" } else { "two" };
                    let toast = toast.id(id).timeout(ToastTimeout::Never);
                    shown(Toasts::show(window, cx, toast));
                    set(&step, at + 1, window, cx);
                })
                .into_any_element()
        }),
        room: (520., 400.),
        traits: &[Trait::Raised(Level::Large)],
        states: OPEN_ONLY,
        moves: &[Move {
            name: "change",
            steps: &[(0.1, Step::Click), (0.7, Step::Click), (1.3, Step::Click)],
        }],
        ..BASE
    },
    Plate {
        id: "toast/generic",
        make: Make::Subject(subjects::toast::new),
        scripts: Some(subjects::toast::new),
        room: (560., 300.),
        ..BASE
    },
    Plate {
        id: "tabs/themed",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            Tabs::new("ta")
                .accessibility_label("Sections")
                .selected(*on.read(cx))
                .tabs(words(a).map(TabItem::new))
                .on_change(keep(&on))
                .into_any_element()
        }),
        traits: &[Trait::Strip, Trait::Focusable, Trait::Loose],
        states: &[REST, HOVER, FOCUS, ACROSS, LONG],
        moves: PICK,
        ..BASE
    },
    Plate {
        id: "tabs/generic",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            generic::Tabs::new("ta", *on.read(cx), words(a))
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        at: (0.5, 0.12),
        traits: &[Trait::Strip, Trait::Focusable],
        states: CHOICE,
        moves: &[Move {
            name: "pick",
            steps: &[
                (0.1, Step::ClickAt(0.85, 0.12)),
                (0.9, Step::ClickAt(0.15, 0.12)),
            ],
        }],
        scripts: Some(subjects::tabs::new),
        ..BASE
    },
    Plate {
        id: "tab-bar/themed",
        excused: &[
            (
                "motion.jump",
                "path 15x15",
                "an icon's middle is taken away once its fill has closed over it: nothing seen changes",
            ),
            (
                "box.margin",
                "",
                "a floating bar keeps its distance from the window's edge",
            ),
            (
                "focus.outline",
                "",
                "the name's tooltip on keyboard focus; no outline is drawn",
            ),
        ],
        make: Make::Build(|_, window, cx| {
            let on = kept(window, cx, 0usize);
            TabBar::new("tb")
                .accessibility_label("Tabs")
                .safe_area(false)
                .selected(*on.read(cx))
                .item(TabBarItem::new("Feed").icon(square()))
                .item(TabBarItem::new("Inbox").icon(square()).badge("12"))
                .item(TabBarItem::new("Profile").icon(square()))
                .on_select(keep(&on))
                .into_any_element()
        }),
        width: Some(320.),
        room: (480., 300.),
        traits: &[Trait::Focusable, Trait::Fills],
        states: &[REST, FOCUS, ACROSS],
        moves: BAR,
        ..BASE
    },
    Plate {
        id: "tab-bar-solid/themed",
        excused: &[
            (
                "box.margin",
                "",
                "a floating bar keeps its distance from the window's edge",
            ),
            (
                "focus.outline",
                "",
                "the name's tooltip on keyboard focus; no outline is drawn",
            ),
        ],
        make: Make::Build(|_, window, cx| {
            let solid = Material::Solid(cx.theme().colors.surface);
            let on = kept(window, cx, 0usize);
            TabBar::new("tb")
                .accessibility_label("Tabs")
                .safe_area(false)
                .material(solid)
                .selected(*on.read(cx))
                .item(TabBarItem::new("Feed").icon(square()))
                .item(TabBarItem::new("Inbox").icon(square()).badge("12"))
                .item(TabBarItem::new("Profile").icon(square()))
                .on_select(keep(&on))
                .into_any_element()
        }),
        width: Some(320.),
        room: (480., 300.),
        traits: &[Trait::Focusable, Trait::Fills],
        states: &[REST, FOCUS, ACROSS],
        moves: BAR,
        ..BASE
    },
    Plate {
        id: "tab-bar/generic",
        make: Make::Build(|a, window, cx| {
            let on = kept(window, cx, 0usize);
            generic::TabBar::new("tb", *on.read(cx), words(a))
                .disabled(a.disabled)
                .on_change(keep_ref(&on))
                .into_any_element()
        }),
        width: Some(320.),
        room: (480., 300.),
        traits: &[Trait::Focusable, Trait::Fills],
        states: CHOICE,
        moves: PICK,
        scripts: Some(subjects::tab_bar::new),
        ..BASE
    },
    Plate {
        id: "app-bar/themed",
        make: Make::Build(|_, _, _| {
            AppBar::new("ab")
                .title("Header")
                .safe_area(false)
                .into_any_element()
        }),
        width: Some(320.),
        room: (480., 300.),
        traits: &[Trait::Fills],
        ..BASE
    },
    Plate {
        id: "app-bar/generic",
        make: Make::Build(|a, w, cx| overlay(OverlayKind::AppBar, a, w, cx)),
        width: Some(320.),
        // In light its surface is the page's white: only its words and icons show.
        traits: &[Trait::Fills, Trait::Loose],
        scripts: Some(subjects::app_bar::new),
        room: (560., 460.),
        ..BASE
    },
    Plate {
        id: "bottom-app-bar/themed",
        make: Make::Build(|_, _, _| {
            BottomAppBar::new("bb")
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
                )
                .into_any_element()
        }),
        width: Some(320.),
        room: (480., 300.),
        traits: &[Trait::Surface, Trait::Fills],
        ..BASE
    },
    Plate {
        id: "bottom-app-bar/generic",
        make: Make::Build(|a, w, cx| overlay(OverlayKind::BottomAppBar, a, w, cx)),
        width: Some(320.),
        traits: &[Trait::Surface, Trait::Fills],
        scripts: Some(subjects::bottom_app_bar::new),
        room: (560., 460.),
        ..BASE
    },
    Plate {
        id: "floating-toolbar/themed",
        make: Make::Build(|_, _, _| {
            FloatingToolbar::new("ft")
                .accessibility_label("Format")
                .buttons(
                    ["Bold", "Italic"]
                        .map(|name| Button::new(name).variant(ButtonVariant::Ghost).child(name)),
                )
                .into_any_element()
        }),
        traits: &[Trait::Raised(Level::Medium), Trait::Focusable],
        states: &[REST, FOCUS],
        ..BASE
    },
    Plate {
        id: "floating-toolbar-fab/themed",
        make: Make::Build(|_, window, cx| {
            let open = kept(window, cx, true);
            let shown = *open.read(cx);
            FloatingToolbar::new("ft")
                .accessibility_label("Format")
                .expansion(match shown {
                    true => Expansion::Expanded,
                    false => Expansion::Collapsed,
                })
                .buttons(
                    ["Bold", "Italic"]
                        .map(|name| Button::new(name).variant(ButtonVariant::Ghost).child(name)),
                )
                .fab(
                    Button::new("fab")
                        .variant(ButtonVariant::Fab)
                        .accessibility_label("Tools")
                        .icon(icon("plus"))
                        .on_click(move |_, window, cx| set(&open, !shown, window, cx)),
                )
                .into_any_element()
        }),
        at: (0.88, 0.5),
        traits: &[Trait::Raised(Level::Medium), Trait::Loose],
        states: &[REST],
        moves: &[Move {
            name: "fold",
            steps: &[(0.1, Step::Click), (0.9, Step::Key("enter"))],
        }],
        ..BASE
    },
    Plate {
        id: "floating-toolbar/generic",
        make: Make::Build(|a, w, cx| overlay(OverlayKind::FloatingToolbar, a, w, cx)),
        scripts: Some(subjects::floating_toolbar::new),
        states: OPENS,
        moves: POPUP,
        traits: &[Trait::Raised(Level::Medium), Trait::Focusable],
        room: (560., 460.),
        ..BASE
    },
    Plate {
        id: "search-bar/themed",
        make: Make::Build(|_, window, cx| {
            let field = window.use_keyed_state("search", cx, |_, cx| {
                TextField::new("search-field", cx).placeholder("Search")
            });
            SearchBar::new("sr", &field).into_any_element()
        }),
        width: Some(280.),
        traits: &[Trait::Focusable, Trait::Edged, Trait::Loops, Trait::Fills],
        states: &[REST, FOCUS],
        ..BASE
    },
    Plate {
        id: "search-bar/generic",
        make: Make::Subject(subjects::search_bar::new),
        traits: &[Trait::Edged, Trait::Loops],
        scripts: Some(subjects::search_bar::new),
        ..BASE
    },
    Plate {
        id: "navigation-drawer/themed",
        make: Make::Build(|_, _, _| {
            NavigationDrawer::new("nd")
                .accessibility_label("Folders")
                .headline("Mail")
                .item(NavigationDrawerItem::new("Inbox").icon(square()))
                .item(NavigationDrawerItem::new("Sent").icon(square()))
                .divider()
                .item(NavigationDrawerItem::new("Settings").icon(square()))
                .selected(0)
                .into_any_element()
        }),
        room: (560., 460.),
        traits: &[Trait::Loose, Trait::Focusable],
        states: &[REST, FOCUS],
        ..BASE
    },
    Plate {
        id: "navigation-drawer/generic",
        excused: &[
            (
                "motion.pops",
                "quad 256x460",
                "it slides in from beyond the window's edge, whole",
            ),
            ("motion.jump", "path 15x2", "the menu icon under the scrim"),
        ],
        states: OPENS,
        moves: POPUP,
        // Its trigger is an icon in a target.
        traits: &[Trait::Loose, Trait::Raised(Level::Large)],
        make: Make::Build(|a, w, cx| overlay(OverlayKind::Drawer, a, w, cx)),
        scripts: Some(subjects::navigation_drawer::new),
        room: (560., 460.),
        ..BASE
    },
    Plate {
        id: "card/themed",
        make: Make::Build(|a, _, _| {
            Card::new("ca")
                .header("Lisbon")
                .disabled(a.disabled)
                .child("Three days by the sea")
                .on_click(|_, _, _| ())
                .into_any_element()
        }),
        width: Some(240.),
        traits: &[Trait::Focusable, Trait::Fills, Trait::Raised(Level::Small)],
        states: PRESSABLE,
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "card/generic",
        make: Make::Subject(subjects::card::new),
        room: (560., 400.),
        traits: &[Trait::Raised(Level::Small)],
        scripts: Some(subjects::card::new),
        ..BASE
    },
    Plate {
        id: "list/themed",
        make: Make::Build(|a, _, _| {
            List::new("li")
                .accessibility_label("Settings")
                .list_style(ListStyle::InsetGrouped)
                .section(
                    ListSection::new("li-s")
                        .header("Group")
                        .row(
                            ListRow::new("li-1")
                                .title("Action row")
                                .subtitle("Subtitle")
                                .disabled(a.disabled)
                                .on_click(|_, _, _| ()),
                        )
                        .row(
                            ListRow::new("li-2")
                                .title("Switch row")
                                .accessory(parallax::widgets::Accessory::Switch(true)),
                        ),
                )
                .into_any_element()
        }),
        width: Some(300.),
        room: (480., 340.),
        traits: &[Trait::Focusable, Trait::Fills, Trait::Loose],
        states: &[REST, HOVER, PRESS, FOCUS, DOWN, DISABLED],
        moves: BUTTON,
        ..BASE
    },
    Plate {
        id: "list/generic",
        traits: &[Trait::Surface],
        make: Make::Subject(subjects::list::new),
        room: (560., 460.),
        scripts: Some(subjects::list::new),
        ..BASE
    },
    Plate {
        id: "expander/themed",
        make: Make::Build(|_, window, cx| {
            let on = kept(window, cx, Disclosure::Collapsed);
            Expander::new("ex")
                .title("Advanced")
                .subtitle("Rarely needed")
                .state(*on.read(cx))
                .on_change(keep(&on))
                .child("Hidden until asked for.")
                .into_any_element()
        }),
        width: Some(300.),
        room: (480., 340.),
        at: (0.5, 0.2),
        traits: &[Trait::Focusable, Trait::Fills],
        states: OPENS_FOCUS,
        moves: &[TOGGLES, TURNS],
        ..BASE
    },
    Plate {
        id: "expander/generic",
        states: SCRIPTED_OPEN,
        traits: &[Trait::Surface],
        make: Make::Subject(subjects::expander::new),
        room: (560., 460.),
        scripts: Some(subjects::expander::new),
        ..BASE
    },
    Plate {
        id: "avatar/themed",
        make: Make::Build(|_, _, _| {
            Avatar::new()
                .name("Ada Lovelace")
                .size(AvatarSize::Medium)
                .into_any_element()
        }),
        traits: &[Trait::Centred],
        ..BASE
    },
    Plate {
        id: "avatar-group/themed",
        make: Make::Build(|_, _, _| {
            AvatarGroup::new("ag")
                .accessibility_label("Team")
                .children(["Ada Lovelace", "Bob Kahn", "Cy Twombly"].map(|n| Avatar::new().name(n)))
                .into_any_element()
        }),
        ..BASE
    },
    Plate {
        id: "avatar/generic",
        make: Make::Subject(subjects::avatar::new),
        scripts: Some(subjects::avatar::new),
        ..BASE
    },
    Plate {
        id: "badge/themed",
        make: Make::Build(|_, _, _| {
            Badge::new(
                "ba",
                BadgeContent::Count(12),
                Button::new("ba-b").child("Inbox"),
            )
            .into_any_element()
        }),
        traits: &[Trait::Loose],
        ..BASE
    },
    Plate {
        id: "badge-count/themed",
        make: Make::Build(|_, window, cx| {
            let count = kept(window, cx, 8usize);
            let shown = *count.read(cx);
            Badge::new(
                "ba",
                BadgeContent::Count(shown),
                Button::new("ba-b")
                    .child("Inbox")
                    .on_click(move |_, window, cx| set(&count, shown + 1, window, cx)),
            )
            .into_any_element()
        }),
        traits: &[Trait::Loose],
        moves: &[Move {
            name: "count",
            steps: &[(0.1, Step::Click), (0.6, Step::Click), (1.1, Step::Click)],
        }],
        ..BASE
    },
    Plate {
        id: "badge/generic",
        make: Make::Subject(subjects::badge::new),
        traits: &[Trait::Loose],
        scripts: Some(subjects::badge::new),
        ..BASE
    },
    Plate {
        id: "banner/themed",
        make: Make::Build(|_, _, _| {
            Banner::new("bn")
                .title("Metered network")
                .button_label("Settings")
                .revealed(true)
                .into_any_element()
        }),
        width: Some(360.),
        room: (520., 300.),
        traits: &[Trait::Fills],
        ..BASE
    },
    Plate {
        id: "banner/generic",
        excused: &[("motion.pops", "slot ", "the room it will take, never drawn")],
        make: Make::Subject(subjects::banner::new),
        room: (560., 300.),
        scripts: Some(subjects::banner::new),
        ..BASE
    },
    Plate {
        id: "progress/themed",
        make: Make::Build(|_, _, _| {
            ProgressBar::new("pr")
                .accessibility_label("Upload")
                .value(Some(60.))
                .into_any_element()
        }),
        width: Some(240.),
        traits: &[Trait::Fills],
        ..BASE
    },
    Plate {
        id: "progress/generic",
        make: Make::Subject(subjects::progress::new),
        traits: &[Trait::Loops],
        scripts: Some(subjects::progress::new),
        ..BASE
    },
    Plate {
        id: "progress-ring/generic",
        make: Make::Subject(subjects::progress_ring::new),
        traits: &[Trait::Loops, Trait::Loose],
        scripts: Some(subjects::progress_ring::new),
        ..BASE
    },
    Plate {
        id: "level-bar/themed",
        make: Make::Build(|_, _, _| {
            LevelBar::new("lb")
                .accessibility_label("Battery")
                .range(0., 5.)
                .mode(LevelMode::Discrete)
                .value(3.)
                .into_any_element()
        }),
        width: Some(240.),
        traits: &[Trait::Fills],
        ..BASE
    },
    Plate {
        id: "level-bar/generic",
        make: Make::Subject(subjects::level_bar::new),
        scripts: Some(subjects::level_bar::new),
        ..BASE
    },
    Plate {
        id: "spinner/themed",
        make: Make::Build(|_, _, _| {
            Spinner::new("sn")
                .accessibility_label("Loading")
                .into_any_element()
        }),
        traits: &[Trait::Loops, Trait::Loose],
        ..BASE
    },
    Plate {
        id: "spinner/generic",
        make: Make::Subject(subjects::spinner::new),
        traits: &[Trait::Loops, Trait::Loose],
        scripts: Some(subjects::spinner::new),
        ..BASE
    },
    Plate {
        id: "skeleton/themed",
        make: Make::Build(|_, _, _| {
            Skeleton::new("sk")
                .shape(SkeletonShape::Text { lines: 2 })
                .into_any_element()
        }),
        width: Some(240.),
        traits: &[Trait::Loops, Trait::Fills],
        ..BASE
    },
    Plate {
        id: "skeleton/generic",
        make: Make::Subject(subjects::skeleton::new),
        traits: &[Trait::Loops],
        scripts: Some(subjects::skeleton::new),
        ..BASE
    },
    Plate {
        id: "carousel/themed",
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("carousel", cx, |_, cx| CarouselState::new(cx));
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    Carousel::new("cr", &state)
                        .accessibility_label("Pages")
                        .children((1..=3).map(|i| {
                            Card::new(("cr-page", i as usize)).child(format!("Page {i}"))
                        })),
                )
                .child(CarouselDots::new(&state))
                .into_any_element()
        }),
        width: Some(260.),
        traits: &[Trait::Fills, Trait::Loose, Trait::Raised(Level::Small)],
        ..BASE
    },
    Plate {
        id: "carousel/generic",
        make: Make::Subject(subjects::carousel::new),
        room: (560., 400.),
        scripts: Some(subjects::carousel::new),
        ..BASE
    },
    Plate {
        id: "calendar/themed",
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("calendar", cx, |window, cx| {
                let mut calendar = CalendarState::new(window, cx);
                calendar.apply_date(date(2026, 9, 7).into());
                calendar
            });
            Calendar::new("cal", &state).into_any_element()
        }),
        room: (520., 460.),
        traits: &[Trait::Focusable, Trait::Loose],
        states: &[REST, HOVER, FOCUS, DOWN],
        moves: &[Move {
            name: "page",
            steps: &[
                (0.1, Step::Focus),
                (0.2, Step::Key("pagedown")),
                (0.8, Step::Key("pageup")),
                (1.4, Step::Key("shift-pagedown")),
            ],
        }],
        ..BASE
    },
    Plate {
        id: "calendar/generic",
        excused: &[(
            "motion.overshoot",
            "indicator",
            "it leaves and comes back with the page of years",
        )],
        make: Make::Subject(subjects::calendar::new),
        room: (560., 520.),
        scripts: Some(subjects::calendar::new),
        ..BASE
    },
    Plate {
        id: "date-picker/themed",
        excused: ROWS,
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("picker", cx, |window, cx| {
                let mut picker = DatePickerState::new(window, cx);
                picker.set_date(date(2026, 9, 7), window, cx);
                picker
            });
            DatePicker::new("dp", &state)
                .label("Due date")
                .into_any_element()
        }),
        room: (520., 520.),
        at: (0.5, 0.75),
        traits: &[
            Trait::Focusable,
            Trait::Edged,
            Trait::Loose,
            Trait::Raised(Level::Medium),
        ],
        states: &[REST, HOVER, FOCUS, OPEN],
        moves: POPUP,
        ..BASE
    },
    Plate {
        id: "date-picker-weeks/themed",
        excused: ROWS,
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("picker", cx, |window, cx| {
                let mut picker = DatePickerState::new(window, cx);
                picker.set_date(date(2026, 9, 7), window, cx);
                picker
            });
            DatePicker::new("dp", &state)
                .label("Due date")
                .into_any_element()
        }),
        room: (520., 520.),
        at: (0.5, 0.75),
        traits: &[
            Trait::Focusable,
            Trait::Edged,
            Trait::Loose,
            Trait::Raised(Level::Medium),
        ],
        states: &[REST, HOVER, FOCUS, OPEN],
        moves: &[Move {
            name: "weeks",
            steps: &[
                (0.1, Step::Click),
                (0.6, Step::Key("pageup")),
                (1.2, Step::Key("pagedown")),
            ],
        }],
        ..BASE
    },
    Plate {
        id: "date-picker/generic",
        excused: &[
            BY_EDGE,
            (
                "geometry.table",
                "indicator diameter",
                "the row is a day's; over months and years the mark is a pill",
            ),
        ],
        states: SCRIPTED_OPEN,
        make: Make::Subject(subjects::date_picker::new),
        room: (560., 560.),
        scripts: Some(subjects::date_picker::new),
        ..BASE
    },
    Plate {
        id: "date-field/themed",
        excused: &[(
            "centre.y",
            "+2.5",
            "the tails of yyyy hang below the line, and it has no capital to read",
        )],
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("date", cx, DateFieldState::new);
            DateField::new("df", &state)
                .label("Born")
                .into_any_element()
        }),
        width: Some(240.),
        traits: &[Trait::Focusable, Trait::Edged, Trait::Fills, Trait::Loose],
        states: &[REST, FOCUS],
        ..BASE
    },
    Plate {
        id: "date-field/generic",
        excused: &[(
            "box.margin",
            "right",
            "the app gives the room; the field is as wide as its segments",
        )],
        make: Make::Subject(subjects::date_field::new),
        scripts: Some(subjects::date_field::new),
        ..BASE
    },
    Plate {
        id: "time-field/themed",
        make: Make::Build(|a, window, cx| {
            let state = window.use_keyed_state("time", cx, |window, cx| {
                let mut field = TimeFieldState::new(window, cx);
                field.set_time(Time::constant(9, 30, 0, 0), window, cx);
                field
            });
            TimeField::new("tf", &state)
                .label("Start")
                .disabled(a.disabled)
                .into_any_element()
        }),
        width: Some(200.),
        traits: &[Trait::Focusable, Trait::Edged, Trait::Fills, Trait::Loose],
        states: &[REST, FOCUS, DISABLED],
        ..BASE
    },
    Plate {
        id: "time-field/generic",
        make: Make::Subject(subjects::time_field::new),
        scripts: Some(subjects::time_field::new),
        ..BASE
    },
    Plate {
        id: "time-dial/themed",
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("dial", cx, |_, cx| {
                TimeDialState::new(Time::constant(9, 30, 0, 0), cx)
            });
            TimeDial::new("td", &state).into_any_element()
        }),
        room: (520., 520.),
        traits: &[Trait::Loose],
        ..BASE
    },
    Plate {
        id: "time-dial/generic",
        make: Make::Subject(subjects::time_dial::new),
        room: (560., 560.),
        scripts: Some(subjects::time_dial::new),
        ..BASE
    },
    Plate {
        id: "color-picker/themed",
        excused: &[(
            "shadow.border",
            "quad",
            "the thumb's white rim; the shadow's ring sets it off from the area's white corner",
        )],
        make: Make::Build(|_, window, cx| {
            let state =
                window.use_keyed_state("colour", cx, |_, cx| ColorPickerState::new("cp", cx));
            ColorPicker::new(&state).into_any_element()
        }),
        width: Some(280.),
        room: (480., 520.),
        traits: &[Trait::Fills, Trait::Loose],
        ..BASE
    },
    Plate {
        id: "color-picker/generic",
        make: Make::Subject(subjects::colour_picker::new),
        room: (560., 560.),
        scripts: Some(subjects::colour_picker::new),
        ..BASE
    },
    Plate {
        id: "scroll-view/themed",
        make: Make::Build(|_, _, _| {
            ScrollView::new("sv")
                .accessibility_label("Rows")
                .h(px(120.))
                .child(
                    div()
                        .p(px(12.))
                        .children((1..=12).map(|i| div().child(format!("Row {i}")))),
                )
                .into_any_element()
        }),
        width: Some(240.),
        traits: &[Trait::Fills, Trait::Loose, Trait::Raised(Level::Small)],
        ..BASE
    },
    Plate {
        id: "virtual-list/themed",
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("rows", cx, |_, cx| VirtualListState::new([20], cx));
            VirtualList::new("vl", &state)
                .accessibility_label("Rows")
                .h(px(160.))
                .row(|ix, _, _| {
                    ListRow::new(("vl-row", ix.row)).title(format!("Row {}", ix.row + 1))
                })
                .into_any_element()
        }),
        width: Some(260.),
        traits: &[Trait::Fills, Trait::Loose],
        ..BASE
    },
    Plate {
        id: "scroll/generic",
        make: Make::Subject(subjects::scroll::new),
        room: (560., 460.),
        scripts: Some(subjects::scroll::new),
        ..BASE
    },
    Plate {
        id: "swipe/generic",
        traits: &[Trait::Surface],
        make: Make::Subject(subjects::swipe::new),
        room: (560., 400.),
        scripts: Some(subjects::swipe::new),
        ..BASE
    },
    Plate {
        id: "refresh/generic",
        make: Make::Subject(subjects::refresh::new),
        room: (560., 460.),
        traits: &[Trait::Loops],
        scripts: Some(subjects::refresh::new),
        ..BASE
    },
    Plate {
        id: "line-chart/plugin",
        make: Make::Build(|_, _, _| {
            div()
                .h(px(180.))
                .child(
                    LineChart::new(SERIES)
                        .id("lc")
                        .accessibility_label("Sales")
                        .appear(false)
                        .x(|d: &(&str, f64)| SharedString::from(d.0))
                        .y(|d| d.1),
                )
                .into_any_element()
        }),
        width: Some(300.),
        room: (480., 360.),
        traits: &[Trait::Fills, Trait::Loose],
        ..BASE
    },
    Plate {
        id: "bar-chart/plugin",
        make: Make::Build(|_, _, _| {
            div()
                .h(px(180.))
                .child(
                    BarChart::new(SERIES)
                        .id("bc")
                        .accessibility_label("Sales")
                        .appear(false)
                        .band(|d: &(&str, f64)| SharedString::from(d.0))
                        .value(|d| d.1),
                )
                .into_any_element()
        }),
        width: Some(300.),
        room: (480., 360.),
        traits: &[Trait::Fills, Trait::Loose],
        ..BASE
    },
    Plate {
        id: "data-table/plugin",
        excused: &[(
            "centre.y",
            "",
            "a row's line is its last px: the words are in the middle of what is over it",
        )],
        make: Make::Build(|_, window, cx| {
            let state =
                window.use_keyed_state("table", cx, |window, cx| TableState::new(Rows, window, cx));
            div()
                .h(px(180.))
                .child(DataTable::new(&state).accessibility_label("Fruit"))
                .into_any_element()
        }),
        width: Some(320.),
        room: (500., 360.),
        traits: &[Trait::Fills, Trait::Loose],
        states: &[REST, HOVER, DOWN],
        ..BASE
    },
    Plate {
        id: "command-palette/plugin",
        make: Make::Build(|_, window, cx| {
            let state = window.use_keyed_state("command", cx, CommandState::new);
            Command::new(&state)
                .group(CommandGroup::new().label("File").items(
                    ["New window", "Open", "Settings"].map(|name| CommandItem::new().label(name)),
                ))
                .placeholder("Type a command")
                .into_any_element()
        }),
        width: Some(320.),
        room: (500., 400.),
        traits: &[Trait::Fills, Trait::Loops],
        ..BASE
    },
    Plate {
        id: "rich-text/plugin",
        make: Make::Build(|_, _, _| {
            parallax_rich_text::text::TextView::markdown(
                "rt",
                "# Heading\n\nA paragraph with `code` in it.\n\n```\nlet a = 1;\n```\n",
            )
            .into_any_element()
        }),
        width: Some(300.),
        room: (480., 360.),
        traits: &[Trait::Fills, Trait::Loose],
        ..BASE
    },
    Plate {
        excused: &[("glass.edge", "", "a probe for the bend, not a finish")],
        ..glass("glass-probe/material", |a, w, cx| {
            super::glass::make(0, a, w, cx)
        })
    },
    glass("glass-clear/material", |a, w, cx| {
        super::glass::make(1, a, w, cx)
    }),
    glass("glass-stained/material", |a, w, cx| {
        super::glass::make(2, a, w, cx)
    }),
    glass("glass-frosted/material", |a, w, cx| {
        super::glass::make(3, a, w, cx)
    }),
    glass("glass-frosted-stained/material", |a, w, cx| {
        super::glass::make(4, a, w, cx)
    }),
    glass("glass-clear-busy/material", |a, w, cx| {
        super::glass::make(5, a, w, cx)
    }),
    glass("glass-stained-busy/material", |a, w, cx| {
        super::glass::make(6, a, w, cx)
    }),
    glass("glass-lens/material", |a, w, cx| {
        super::glass::make(7, a, w, cx)
    }),
];

/// An app's generic overlay of `kind`, with its default words.
fn overlay(kind: OverlayKind, a: Ask, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("overlay", cx, |_, cx| OverlayState::new(kind, cx));
    state.update(cx, |s, _| s.disabled = a.disabled);
    ElasticOverlay::new(&state).into_any_element()
}

/// What opens it is a themed button, judged as `button/themed`.
const TRIGGER: &[Excuse] = &[("box.margin", "", "its trigger: see button/themed")];

/// A pane of one kind of glass (`glass::KINDS`).
const fn glass(id: &'static str, make: fn(Ask, &mut Window, &mut App) -> AnyElement) -> Plate {
    Plate {
        id,
        make: Make::Build(make),
        ..BASE
    }
}

const OPENS_FOCUS: &[State] = &[REST, HOVER, FOCUS, OPEN];

const SERIES: [(&str, f64); 5] = [
    ("Mon", 12.),
    ("Tue", 19.),
    ("Wed", 8.),
    ("Thu", 22.),
    ("Fri", 16.),
];

struct Rows;

impl TableDelegate for Rows {
    fn columns_count(&self, _: &App) -> usize {
        2
    }
    fn rows_count(&self, _: &App) -> usize {
        FRUIT.len()
    }
    fn column(&self, col_ix: usize, _: &App) -> Column {
        [
            Column::new("name", "Name").sortable(),
            Column::new("left", "Left"),
        ][col_ix]
            .clone()
    }
    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        match col_ix {
            0 => FRUIT[row_ix].to_string(),
            _ => format!("{}", 4 + row_ix * 3),
        }
    }
}

fn words(a: Ask) -> [&'static str; 3] {
    if a.long {
        ["Notifications", "Conversations", "Subscriptions"]
    } else {
        ["Day", "Week", "Month"]
    }
}

/// Controls with words side by side: their words share one line (`line.shared`).
fn control_row(_: Ask, window: &mut Window, cx: &mut App) -> AnyElement {
    let field = window.use_keyed_state("row-field", cx, |window, cx| {
        let mut field = TextField::new("row-f", cx);
        field.set_text("Hello", window, cx);
        field
    });
    let fruit = window.use_keyed_state("row-fruit", cx, |_, cx| {
        SelectState::new(FRUIT.map(SelectItem::new).to_vec(), Some(1), cx)
    });
    let spin = window.use_keyed_state("row-spin", cx, |window, cx| {
        SpinButtonState::new(42., "Spin", window, cx).range(0., 100.)
    });
    let marked = icon("search").size(cx.theme().size.control(ControlSize::Medium).icon_size);
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child("Height")
        .child(div().w(px(120.)).child(field))
        .child(div().w(px(120.)).child(Select::new("row-s", &fruit)))
        .child(SpinButton::new("row-n", &spin).accessibility_label("Amount"))
        .child(Button::new("row-b").icon(marked).label("Hide"))
        .child(
            Button::new("row-o")
                .variant(ButtonVariant::Outline)
                .child("Hide"),
        )
        .into_any_element()
}

/// What holds one sign, side by side: icon buttons in the three sizes, letters, counts and marks (`centre.ink`).
fn signs(cx: &App) -> impl IntoElement {
    const ICONS: [&str; 12] = [
        "plus",
        "minus",
        "x",
        "check",
        "chevron-left",
        "chevron-right",
        "chevron-up",
        "chevron-down",
        "play",
        "send",
        "search",
        "ellipsis",
    ];
    let row = || div().flex().items_center().gap(px(8.));
    let sizes = [ControlSize::Small, ControlSize::Medium, ControlSize::Large];
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(sizes.into_iter().enumerate().map(|(s, size)| {
            row().children(ICONS.iter().enumerate().map(|(i, name)| {
                Button::new(("sign", s * ICONS.len() + i))
                    .size(size)
                    .variant(ButtonVariant::Primary)
                    .accessibility_label(*name)
                    .icon(icon(*name).size(cx.theme().size.control(size).icon_size))
            }))
        }))
        .child(
            row().children(
                ["Ada Lovelace", "Mary Jackson", "Wu", "Ivo"]
                    .map(|name| Avatar::new().name(name).size(AvatarSize::Medium)),
            ),
        )
        .child(row().gap(px(24.)).children([1, 8, 12, 123].map(|count| {
            Badge::new(
                ("count", count),
                BadgeContent::Count(count),
                div().id(("under", count)).size(px(24.)),
            )
        })))
        .child(
            row()
                .child(Checkbox::new("on").state(CheckboxState::Checked))
                .child(Checkbox::new("some").state(CheckboxState::Indeterminate))
                .child(Radio::new("dot").checked(true)),
        )
}

fn themed_button(a: Ask, variant: ButtonVariant) -> AnyElement {
    Button::new("b")
        .variant(variant)
        .disabled(a.disabled)
        .child("Save")
        .into_any_element()
}

/// A plain outlined icon, the same size and weight in every slot.
fn square() -> impl IntoElement {
    icon("square")
}

/// A button that opens something in the window's root.
fn opener(label: &'static str, open: fn(&mut Window, &mut App)) -> AnyElement {
    Button::new("opener")
        .variant(ButtonVariant::Secondary)
        .child(label)
        .on_click(move |_, window, cx| open(window, cx))
        .into_any_element()
}

pub fn shown<T>(result: Result<T, parallax::widgets::Error>) {
    if let Err(error) = result {
        log::error!("check: the overlay did not open: {error}");
    }
}

fn open_dialog(window: &mut Window, cx: &mut App) {
    shown(Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .alert()
            .title("Delete the file?")
            .description("This cannot be undone.")
            .footer(Button::new("d-cancel").child("Cancel"))
            .footer(
                Button::new("d-delete")
                    .variant(ButtonVariant::Danger)
                    .child("Delete"),
            )
    }));
}

pub fn open_toast(window: &mut Window, cx: &mut App) {
    let toast = Toast::new("Saved")
        .id("t")
        .description("The file is on this device.")
        .timeout(ToastTimeout::Never);
    shown(Toasts::show(window, cx, toast));
}

fn open_sheet(window: &mut Window, cx: &mut App) {
    shown(Modals::open(window, cx, |dialog: Dialog, _, _| {
        dialog
            .sheet(Placement::Bottom)
            .title("Filters")
            .child("Drag the handle down, or press Done.")
    }));
}

/// The value a controlled widget shows, kept by the window.
fn kept<T: 'static>(window: &mut Window, cx: &mut App, value: T) -> Entity<T> {
    window.use_keyed_state("kept", cx, |_, _| value)
}

fn set<T: 'static>(to: &Entity<T>, value: T, window: &mut Window, cx: &mut App) {
    to.update(cx, |kept, cx| {
        *kept = value;
        cx.notify();
    });
    window.refresh();
}

/// The three shapes the widgets' change handlers have.
pub fn keep<T: 'static>(to: &Entity<T>) -> impl Fn(T, &mut Window, &mut App) + 'static {
    let to = to.clone();
    move |value, window, cx| set(&to, value, window, cx)
}
fn keep_ref<T: Clone + 'static>(to: &Entity<T>) -> impl Fn(&T, &mut Window, &mut App) + 'static {
    let to = to.clone();
    move |value, window, cx| set(&to, value.clone(), window, cx)
}
pub fn keep_click<T: 'static>(
    to: &Entity<T>,
) -> impl Fn(T, &parallax::gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let to = to.clone();
    move |value, _, window, cx| set(&to, value, window, cx)
}
