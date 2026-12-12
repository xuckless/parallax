//! `src/generated.rs`: the props structs, their wire codec (`impl Kind`) and the events' `on_…` methods. The result
//! goes through rustfmt, so only the line breaks that matter are here.

use crate::names::{member, upper_camel};
use crate::spec::{
    Axis, Enum, Event, Field, Host, Input, Kind, Layer, Model, Record, RustTarget, Shape, View,
};
use crate::template::{fill, lines};
use crate::types::{Language, Type, doc, variant};
use crate::{ENGINE, HEADER};

const RUST: Language = Language::Rust;

/// A `rust = […]` target → when it is compiled, and the plugin's module with its factories.
const TARGETS: [(RustTarget, &str, &str); 3] = [
    (RustTarget::Windows, "target_os = \"windows\"", "windows"),
    (RustTarget::Linux, "target_os = \"linux\"", "linux"),
    (RustTarget::Web, "target_family = \"wasm\"", "web"),
];

pub fn file(model: &Model, package: &str, android_package: Option<&str>) -> String {
    let enums = model.enums.iter().map(|(name, def)| enumeration(name, def));
    let records = model
        .records
        .iter()
        .map(|(name, def)| record(model, name, def));
    let kinds = model
        .kinds
        .iter()
        .map(|kind| self::kind(model, kind, android_package));
    fill(
        FILE,
        &[
            ("header", HEADER),
            (
                "inlay",
                if package == ENGINE {
                    "crate"
                } else {
                    "parallax_inlay"
                },
            ),
            ("items", &lines(enums.chain(records).chain(kinds))),
        ],
    )
}

const FILE: &str = r#"{header}
#![allow(unused, irrefutable_let_patterns, clippy::all)]

use {inlay} as inlay;
use {inlay}::value::{Reader, Value, same};
use parallax::gpui;

{items}
"#;

fn enumeration(name: &str, def: &Enum) -> String {
    let variants: Vec<String> = def.variants.iter().map(|v| variant(RUST, v)).collect();
    fill(
        ENUM,
        &[
            ("doc", &doc(RUST, &def.doc)),
            ("name", name),
            ("variants", &variants.join(",\n")),
            (
                "takes",
                &lines(
                    variants
                        .iter()
                        .enumerate()
                        .map(|(index, variant)| format!("{index} => Some(Self::{variant}),")),
                ),
            ),
        ],
    )
}

const ENUM: &str = r#"
{doc}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum {name} {
    #[default]
    {variants}
}

impl Value for {name} {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u16).put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        match u16::take(from)? {
            {takes}
            _ => None,
        }
    }
}
"#;

fn record(model: &Model, name: &str, def: &Record) -> String {
    let copy = def.fields.iter().all(|field| field.ty.is_copy(model));
    let takes = def.fields.iter().map(|field| {
        let name = member(RUST, &field.name);
        format!("{name}: {},", field.ty.read(model, RUST, "from"))
    });
    let puts = def.fields.iter().map(put);
    let initials = def.fields.iter().map(|field| {
        let initial = field.initial(model, RUST);
        format!("{}: {initial},", member(RUST, &field.name))
    });
    let building = match def.built {
        true => building(name, &def.fields),
        false => String::new(),
    };
    fill(
        RECORD,
        &[
            ("initials", &lines(initials)),
            ("building", &building),
            ("doc", &doc(RUST, &def.doc)),
            ("copy", if copy { ", Copy" } else { "" }),
            ("name", name),
            ("fields", &fields(&def.fields)),
            ("puts", &lines(puts)),
            ("takes", &lines(takes)),
        ],
    )
}

const RECORD: &str = r#"
{doc}
#[derive(Clone{copy}, Debug, PartialEq)]
#[non_exhaustive]
pub struct {name} {
    {fields}
}

impl Default for {name} {
    fn default() -> Self {
        Self {
            {initials}
        }
    }
}

{building}

impl Value for {name} {
    fn put(&self, out: &mut Vec<u8>) {
        {puts}
    }
    fn take(from: &mut Reader) -> Option<Self> {
        Some(Self {
            {takes}
        })
    }
}
"#;

/// How an app makes a record: `new` takes the fields without a default, a method each the others. One whose `new`
/// takes a lone string is also made from that.
fn building(name: &str, fields: &[Field]) -> String {
    let (optional, needed): (Vec<&Field>, Vec<&Field>) =
        fields.iter().partition(|field| field.default.is_some());
    let from = match &needed[..] {
        [one] if one.ty == Type::Str => lines(
            ["&'static str", "String", "gpui::SharedString"]
                .map(|text| fill(FROM, &[("name", name), ("text", text)])),
        ),
        _ => String::new(),
    };
    fill(
        BUILDING,
        &[
            ("name", name),
            ("parameters", &parameters(&needed)),
            ("inits", &inits(fields, |field| field.default.is_none())),
            ("builders", &builders(optional)),
            ("from", &from),
        ],
    )
}

const BUILDING: &str = r#"impl {name} {
    pub fn new({parameters}) -> Self {
        Self {
            {inits}
        }
    }

    {builders}
}

{from}"#;

const FROM: &str = r#"impl From<{text}> for {name} {
    fn from(text: {text}) -> Self {
        Self::new(text)
    }
}
"#;

fn parameters(fields: &[&Field]) -> String {
    let parameters = fields.iter().map(|field| {
        let name = member(RUST, &field.name);
        format!("{name}: {}", field.ty.taken(&name).0)
    });
    parameters.collect::<Vec<_>>().join(", ")
}

/// Each field's value in `new`: the parameter of one `needed` there, the others' defaults.
fn inits(fields: &[Field], needed: impl Fn(&Field) -> bool) -> String {
    lines(fields.iter().map(|field| {
        let name = member(RUST, &field.name);
        let value = match &field.default {
            Some(default) if !needed(field) => field.ty.literal(RUST, default),
            _ => field.ty.taken(&name).1,
        };
        format!("{name}: {value},")
    }))
}

fn builders<'a>(fields: impl IntoIterator<Item = &'a Field>) -> String {
    lines(fields.into_iter().map(|field| {
        let name = member(RUST, &field.name);
        let (taken, value) = field.ty.taken(&name);
        let holes = [("name", &*name), ("taken", &taken), ("value", &value)];
        documented(&field.doc, &fill(BUILDER, &holes))
    }))
}

fn fields(fields: &[Field]) -> String {
    lines(fields.iter().map(|field| {
        let name = member(RUST, &field.name);
        documented(&field.doc, &format!("pub {name}: {},", field.ty.name(RUST)))
    }))
}

fn put(field: &Field) -> String {
    let value = format!("&self.{}", member(RUST, &field.name));
    field.ty.write(RUST, "out", &value)
}

fn documented(text: &str, item: &str) -> String {
    fill(
        "{doc}\n{item}",
        &[("doc", &doc(RUST, text)), ("item", item)],
    )
}

fn kind(model: &Model, kind: &Kind, android_package: Option<&str>) -> String {
    let name = upper_camel(&kind.name);
    let needed: Vec<&Field> = kind
        .new
        .iter()
        .filter_map(|new| kind.props.iter().find(|prop| prop.name == *new))
        .collect();
    let changed = kind.props.iter().enumerate().map(|(bit, prop)| {
        let name = member(RUST, &prop.name);
        format!("| u64::from(!same(&self.{name}, &previous.{name})) << {bit}")
    });
    let puts = kind
        .props
        .iter()
        .enumerate()
        .map(|(bit, prop)| format!("if mask & 1 << {bit} != 0 {{ {} }}", put(prop)));
    let events = kind.events.iter().enumerate().map(|(index, event)| {
        let variant = variant(RUST, &event.name);
        match &event.value {
            Some(ty) => format!(
                "{index} => Some({name}Event::{variant}({})),",
                ty.read(model, RUST, "from")
            ),
            None => format!("{index} => Some({name}Event::{variant}),"),
        }
    });
    let absorbs = kind.events.iter().map(|event| {
        let pattern = pattern(&name, "Event", event);
        match &event.echoes {
            Some(prop) => fill(
                ABSORB,
                &[("pattern", &pattern), ("prop", &member(RUST, prop))],
            ),
            None => format!("{pattern} => false,"),
        }
    });
    let commands = kind.commands.iter().enumerate().map(|(index, command)| {
        let write = match &command.value {
            Some(ty) => ty.write(RUST, "out", "value"),
            None => String::new(),
        };
        format!(
            "{} => {{ {write} {index} }}",
            pattern(&name, "Command", command)
        )
    });
    let shape = match &kind.shape {
        // An app listens to an object through `Object::on_event`.
        Shape::Object => format!("impl inlay::ObjectKind for {name} {{}}"),
        Shape::View(view) => self::view(kind, view, &name),
    };
    fill(
        KIND,
        &[
            ("doc", &doc(RUST, &kind.doc)),
            ("name", &name),
            ("fields", &fields(&kind.props)),
            ("parameters", &parameters(&needed)),
            (
                "inits",
                &inits(&kind.props, |prop| kind.new.contains(&prop.name)),
            ),
            ("builders", &builders(&kind.props)),
            ("events", &variants(&kind.events)),
            ("commands", &variants(&kind.commands)),
            ("spec", &spec(kind, &name, android_package)),
            ("changed", &lines(changed)),
            ("puts", &lines(puts)),
            ("event_takes", &lines(events)),
            ("absorbs", &lines(absorbs)),
            ("command_puts", &lines(commands)),
            ("shape", &shape),
            ("rust", &rust_side(model, kind, &name)),
        ],
    )
}

const BUILDER: &str = r#"pub fn {name}(mut self, {name}: {taken}) -> Self {
    self.{name} = {value};
    self
}
"#;

const ABSORB: &str = r#"{pattern} => {
    let changed = !same(&self.{prop}, value);
    self.{prop} = value.clone();
    changed
}"#;

const KIND: &str = r#"
{doc}
#[derive(Clone)]
#[non_exhaustive]
pub struct {name} {
    {fields}
}

impl {name} {
    pub fn new({parameters}) -> Self {
        Self {
            {inits}
        }
    }

    {builders}
}

/// Equal when the OS side would get the same bytes, so a NaN equals itself.
impl PartialEq for {name} {
    fn eq(&self, other: &Self) -> bool {
        inlay::Kind::changed(self, other) == 0
    }
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum {name}Event {
    {events}
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum {name}Command {
    {commands}
}

impl inlay::Kind for {name} {
    type Event = {name}Event;
    type Command = {name}Command;

    const SPEC: inlay::KindSpec = {spec};

    fn changed(&self, previous: &Self) -> u64 {
        0
        {changed}
    }

    fn put(&self, mask: u64, out: &mut Vec<u8>) {
        {puts}
    }

    fn event(index: u16, from: &mut Reader) -> Option<Self::Event> {
        match index {
            {event_takes}
            _ => None,
        }
    }

    fn absorb(&mut self, event: &Self::Event) -> bool {
        match *event {
            {absorbs}
        }
    }

    fn command(command: &Self::Command, out: &mut Vec<u8>) -> u16 {
        match *command {
            {command_puts}
        }
    }
}

{shape}

{rust}
"#;

/// What only a kind with a view has: its facts, its fallback, and its events by name.
fn view(kind: &Kind, view: &View, name: &str) -> String {
    let input = match &view.input {
        Input::App => "inlay::Input::App".to_owned(),
        Input::Os { claims } => format!(
            "inlay::Input::Os {{ claims: inlay::Axes {{ horizontal: {}, vertical: {} }} }}",
            claims.contains(&Axis::Horizontal),
            claims.contains(&Axis::Vertical)
        ),
    };
    let mut props = kind.props.iter();
    // A fact is stated when it is so. To add one: its row, and its method on `ViewSpec`.
    let facts: Vec<&str> = [
        (view.layer == Layer::Over, ".over()"),
        (view.intrinsic, ".intrinsic()"),
        (view.first_frame, ".first_frame()"),
        (
            props.any(|prop| matches!(prop.ty, Type::Object(_))),
            ".holds_objects()",
        ),
    ]
    .into_iter()
    .filter_map(|(so, fact)| so.then_some(fact))
    .collect();
    let fallback = match view.fallback {
        true => fill(FALLBACK, &[("function", &member(RUST, &kind.name))]),
        false => String::new(),
    };
    let on = match kind.events.is_empty() {
        true => String::new(),
        false => inlay_ext(kind, name),
    };
    fill(
        VIEW,
        &[
            ("name", name),
            ("input", &input),
            ("keep", &format!("{:?}", view.keep)),
            ("facts", &facts.concat()),
            ("fallback", &fallback),
            ("on", &on),
        ],
    )
}

const VIEW: &str = r#"impl inlay::ViewKind for {name} {
    const VIEW: inlay::ViewSpec =
        inlay::ViewSpec::new(<Self as inlay::Kind>::SPEC, {input}, inlay::Keep::{keep}){facts};

    {fallback}
}

{on}"#;

const FALLBACK: &str = r#"fn fallback(
    &self,
    label: Option<&gpui::SharedString>,
    emit: inlay::Emit<Self::Event>,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) -> Option<gpui::AnyElement> {
    crate::fallback::{function}(self, label, emit, window, cx)
}"#;

/// What a kind written in Rust reads and tells, as a generated base class does it in Swift and Kotlin.
fn rust_side(model: &Model, kind: &Kind, name: &str) -> String {
    if kind.rust.is_empty() {
        return String::new();
    }
    // A handle comes as its id, for `Peers`.
    let received = |prop: &Field| match &prop.ty {
        Type::Object(_) => ("inlay::Id".to_owned(), "0".to_owned()),
        ty => (ty.name(RUST), prop.initial(model, RUST)),
    };
    let fields = kind.props.iter().map(|prop| {
        let field = format!("pub {}: {},", member(RUST, &prop.name), received(prop).0);
        documented(&prop.doc, &field)
    });
    let inits = kind
        .props
        .iter()
        .map(|prop| format!("{}: {},", member(RUST, &prop.name), received(prop).1));
    let bits = kind.props.iter().enumerate().map(|(bit, prop)| {
        let name = prop.name.to_ascii_uppercase();
        format!("pub const {name}: u64 = 1 << {bit};")
    });
    let takes = kind.props.iter().map(|prop| {
        format!(
            "if mask & Self::{} != 0 {{ self.{} = {}; }}",
            prop.name.to_ascii_uppercase(),
            member(RUST, &prop.name),
            prop.ty.read(model, RUST, "from")
        )
    });
    let says = kind.events.iter().enumerate().map(|(index, event)| {
        let write = event.value.as_ref();
        let write = write.map(|ty| ty.write(RUST, "&mut out", "value"));
        format!(
            "{} => {{ {} {index} }}",
            pattern(name, "Event", event),
            write.unwrap_or_default()
        )
    });
    let commands = kind.commands.iter().enumerate().map(|(index, command)| {
        let value = command.value.as_ref();
        let value = value.map(|ty| format!("({})", ty.read(model, RUST, "from")));
        format!(
            "{index} => Some(Self::{}{}),",
            variant(RUST, &command.name),
            value.unwrap_or_default()
        )
    });
    let parts = [
        (true, PROPS),
        (!kind.events.is_empty(), SAY),
        (!kind.commands.is_empty(), COMMANDS),
    ];
    fill(
        &lines(
            parts
                .iter()
                .filter(|(has, _)| *has)
                .map(|(_, part)| (*part).to_owned()),
        ),
        &[
            ("name", name),
            ("fields", &lines(fields)),
            ("inits", &lines(inits)),
            ("bits", &lines(bits)),
            ("takes", &lines(takes)),
            ("says", &lines(says)),
            ("commands", &lines(commands)),
        ],
    )
}

const PROPS: &str = r#"
/// The props [`{name}`]'s implementation in Rust has; each constant is a prop's bit in a change's mask.
#[derive(Clone)]
pub(crate) struct {name}Props {
    {fields}
}

impl {name}Props {
    {bits}

    /// Takes a change's props. `None` when they do not decode.
    pub fn take(&mut self, mask: u64, from: &mut Reader) -> Option<()> {
        {takes}
        Some(())
    }
}

impl Default for {name}Props {
    fn default() -> Self {
        Self {
            {inits}
        }
    }
}
"#;

const SAY: &str = r#"
impl {name}Event {
    /// Tells the app, from any thread.
    pub(crate) fn say(&self, emitter: &inlay::Emitter) {
        let mut out = Vec::new();
        let index = match *self {
            {says}
        };
        emitter.emit(index, out);
    }
}
"#;

const COMMANDS: &str = r#"
impl {name}Command {
    /// `None` when it does not decode.
    pub(crate) fn take(index: u16, from: &mut Reader) -> Option<Self> {
        match index {
            {commands}
            _ => None,
        }
    }
}
"#;

/// An event's or command's variant as a pattern, its value bound as `value`.
fn pattern(kind: &str, what: &str, event: &Event) -> String {
    let variant = variant(RUST, &event.name);
    let value = event.value.as_ref().map(|_| "(ref value)");
    format!("{kind}{what}::{variant}{}", value.unwrap_or_default())
}

fn variants(events: &[Event]) -> String {
    lines(events.iter().map(|event| {
        let variant = variant(RUST, &event.name);
        let value = event
            .value
            .as_ref()
            .map(|ty| format!("({})", ty.name(RUST)));
        documented(
            &event.doc,
            &format!("{variant}{},", value.unwrap_or_default()),
        )
    }))
}

fn spec(kind: &Kind, name: &str, android_package: Option<&str>) -> String {
    let apple = kind
        .apple
        .map(|_: Host| format!(".apple(c\"PLXMake_{}\")", kind.name));
    let android = kind
        .android
        .then_some(android_package)
        .flatten()
        .map(|package| format!(".android(\"{package}.{name}Inlay\")"));
    let rust = (!kind.rust.is_empty()).then(|| format!(".rust({})", factories(kind)));
    let ends: String = [apple, android, rust].into_iter().flatten().collect();
    format!("inlay::KindSpec::new(\"{}\"){ends}", kind.name)
}

fn factories(kind: &Kind) -> String {
    let arms = TARGETS
        .iter()
        .filter(|(target, ..)| kind.rust.contains(target))
        .map(|(_, cfg, module)| {
            format!(
                "{cfg} => {{ Some(crate::{module}::{}) }}",
                member(RUST, &kind.name)
            )
        });
    // Indented as it lands: rustfmt leaves a macro's arms alone.
    fill(
        "cfg_select! {\n            {arms}\n            _ => { None }\n        }",
        &[("arms", &lines(arms))],
    )
}

/// The trait that gives `Inlay<…>` one `on_…` method per event. A handler takes a `Copy` value itself, any other by
/// reference.
fn inlay_ext(kind: &Kind, name: &str) -> String {
    let signature = |event: &Event| {
        let value = event.value.as_ref().map(|ty| ty.name(RUST));
        format!(
            "fn on_{}(self, handler: impl Fn(&{}, &mut gpui::Window, &mut gpui::App) + 'static) -> Self",
            event.name,
            value.as_deref().unwrap_or("()")
        )
    };
    let declared = kind
        .events
        .iter()
        .map(|event| documented(&event.doc, &format!("{};", signature(event))));
    let defined = kind.events.iter().map(|event| {
        let value = event.value.as_ref().map(|_| "value");
        fill(
            ON,
            &[
                ("signature", &signature(event)),
                ("pattern", &pattern(name, "Event", event)),
                ("value", value.unwrap_or("&()")),
            ],
        )
    });
    fill(
        EXT,
        &[
            ("name", name),
            ("declared", &lines(declared)),
            ("defined", &lines(defined)),
        ],
    )
}

const ON: &str = r#"{signature} {
    self.on_event(move |event, window, cx| {
        if let {pattern} = *event {
            handler({value}, window, cx);
        }
    })
}"#;

const EXT: &str = r#"/// [`{name}`]'s events, by name. A handler takes what `cx.listener` makes.
pub trait {name}InlayExt: Sized {
    {declared}
}

impl {name}InlayExt for inlay::Inlay<{name}> {
    {defined}
}"#;
