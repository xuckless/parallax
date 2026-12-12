//! The type table: what each spec type is in each language. To add a type: a [`Type`] variant, its name in [`SCALARS`]
//! (or its key in spec.rs), its row in [`row`], its impl in parallax-inlay's value.rs, and its reader and writer in
//! Runtime.swift and Runtime.kt.

use crate::names::{member, upper_camel};
use crate::spec::{Field, Model};
use crate::template::fill;

/// A value's type, as a spec states it.
#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Bool,
    I32,
    F64,
    Str,
    Color,
    Point,
    Insets,
    /// parallax-inlay's own.
    Icon,
    Enum(String),
    Record(String),
    /// A handle to the object of this kind.
    Object(String),
    Option(Box<Type>),
    Array(Box<Type>),
}

/// The types a spec names by a word; any other name is an enum's or a record's.
pub const SCALARS: [(&str, Type); 8] = [
    ("bool", Type::Bool),
    ("i32", Type::I32),
    ("f64", Type::F64),
    ("str", Type::Str),
    ("color", Type::Color),
    ("point", Type::Point),
    ("insets", Type::Insets),
    ("Icon", Type::Icon),
];

/// A default's value.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Bool(bool),
    I32(i32),
    F64(f64),
    Str(String),
    /// Red, green, blue, alpha.
    Color([u8; 4]),
    /// A point's or insets' numbers, in wire order.
    Floats(Vec<f64>),
    Variant(String),
    /// What the type is without a value: no option, an empty array, a record of zeros.
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    Rust,
    Swift,
    Kotlin,
}

/// How generated Rust takes a value in `new` and the builder methods.
#[derive(Clone, Copy)]
enum Taken {
    AsIs,
    Into,
    /// An array's items, each `Into` its type.
    Items,
}

/// One language's words for a type. Holes: `{t}` the named type, or the inner type; `{r}` and `{w}` the reader and
/// writer, `{v}` the value; `{inner}` the inner type's read or write; `{zero}` the type's value without a default;
/// `{0}`… the literal's parts as `Literal::spell` gives them.
#[derive(Clone, Copy)]
struct Words {
    ty: &'static str,
    read: &'static str,
    write: &'static str,
    literal: &'static str,
}

struct Row {
    /// Whether the Rust type is `Copy`; an option is what its inner type is, a record what its fields are.
    copy: bool,
    taken: Taken,
    /// One crossing for every type in Rust: the `Value` trait knows the type.
    rust: (&'static str, &'static str),
    swift: Words,
    kotlin: Words,
}

#[rustfmt::skip]
fn row(ty: &Type) -> &'static Row {
    match ty {
        Type::Bool => &Row {
            copy: true, taken: Taken::AsIs,
            rust: ("bool", "{0}"),
            swift: Words { ty: "Bool", read: "{r}.bool()", write: "{w}.bool({v})", literal: "{0}" },
            kotlin: Words { ty: "Boolean", read: "{r}.bool()", write: "{w}.bool({v})", literal: "{0}" },
        },
        Type::I32 => &Row {
            copy: true, taken: Taken::AsIs,
            rust: ("i32", "{0}"),
            // Int, the type UIKit and SwiftUI count in; a value outside the wire's 32 bits sticks to its end.
            swift: Words { ty: "Int", read: "Int({r}.i32())", write: "{w}.i32(Int32(clamping: {v}))", literal: "{0}" },
            kotlin: Words { ty: "Int", read: "{r}.i32()", write: "{w}.i32({v})", literal: "{0}" },
        },
        Type::F64 => &Row {
            copy: true, taken: Taken::AsIs,
            rust: ("f64", "{0}"),
            swift: Words { ty: "Double", read: "{r}.f64()", write: "{w}.f64({v})", literal: "{0}" },
            kotlin: Words { ty: "Double", read: "{r}.f64()", write: "{w}.f64({v})", literal: "{0}" },
        },
        Type::Str => &Row {
            copy: false, taken: Taken::Into,
            rust: ("gpui::SharedString", "{0}.into()"),
            swift: Words { ty: "String", read: "{r}.string()", write: "{w}.string({v})", literal: "{0}" },
            kotlin: Words { ty: "String", read: "{r}.string()", write: "{w}.string({v})", literal: "{0}" },
        },
        Type::Color => &Row {
            copy: true, taken: Taken::Into,
            rust: ("gpui::Hsla", "gpui::rgba(0x{0}{1}{2}{3}).into()"),
            swift: Words {
                ty: "PlatformColor", read: "{r}.color()", write: "{w}.color({v})",
                literal: "PlatformColor(red: 0x{0} / 255, green: 0x{1} / 255, blue: 0x{2} / 255, alpha: 0x{3} / 255)",
            },
            kotlin: Words { ty: "Int", read: "{r}.color()", write: "{w}.color({v})", literal: "0x{3}{0}{1}{2}L.toInt()" },
        },
        Type::Point => &Row {
            copy: true, taken: Taken::AsIs,
            rust: ("gpui::Point<f64>", "gpui::point({0}, {1})"),
            swift: Words { ty: "CGPoint", read: "{r}.point()", write: "{w}.point({v})", literal: "CGPoint(x: {0}, y: {1})" },
            kotlin: Words { ty: "Point", read: "{r}.point()", write: "{w}.point({v})", literal: "Point({0}, {1})" },
        },
        Type::Insets => &Row {
            copy: true, taken: Taken::AsIs,
            rust: ("gpui::Edges<f64>", "gpui::Edges { top: {0}, right: {1}, bottom: {2}, left: {3} }"),
            swift: Words {
                ty: "PlatformInsets", read: "{r}.insets()", write: "{w}.insets({v})",
                literal: "PlatformInsets(top: {0}, left: {3}, bottom: {2}, right: {1})",
            },
            kotlin: Words { ty: "Insets", read: "{r}.insets()", write: "{w}.insets({v})", literal: "Insets({0}, {1}, {2}, {3})" },
        },
        Type::Icon => &Row {
            copy: false, taken: Taken::AsIs,
            rust: ("inlay::Icon", "inlay::Icon::default()"),
            swift: Words { ty: "Icon", read: "Icon(from: &{r})", write: "{v}.put(into: &{w})", literal: "Icon()" },
            kotlin: Words { ty: "Icon", read: "Icon.take({r})", write: "{v}.put({w})", literal: "Icon()" },
        },
        // A variant the reader does not know (the two sides were generated apart) is the first one.
        Type::Enum(_) => &Row {
            copy: true, taken: Taken::AsIs,
            rust: ("{t}", "{t}::{0}"),
            swift: Words {
                ty: "{t}", read: "({t}(rawValue: {r}.u16()) ?? {zero})", write: "{w}.u16({v}.rawValue)", literal: "{t}.{0}",
            },
            kotlin: Words {
                ty: "{t}", read: "{t}.entries.getOrElse({r}.u16()) { {zero} }", write: "{w}.u16({v}.ordinal)", literal: "{t}.{0}",
            },
        },
        Type::Record(_) => &Row {
            copy: true, taken: Taken::AsIs,
            rust: ("{t}", "{t}::default()"),
            swift: Words { ty: "{t}", read: "{t}(from: &{r})", write: "{v}.put(into: &{w})", literal: "{t}()" },
            kotlin: Words { ty: "{t}", read: "{t}.take({r})", write: "{v}.put({w})", literal: "{t}()" },
        },
        // Never written: events and commands carry no objects. `{t}` is the kind's hand-written class.
        Type::Object(_) => &Row {
            copy: false, taken: Taken::AsIs,
            rust: ("inlay::Object<{t}>", ""),
            swift: Words { ty: "{t}Inlay?", read: "peer({r}.u32()) as? {t}Inlay", write: "", literal: "nil" },
            kotlin: Words { ty: "{t}Inlay?", read: "peer({r}.u32()) as? {t}Inlay", write: "", literal: "null" },
        },
        Type::Option(_) => &Row {
            copy: true, taken: Taken::Into,
            rust: ("Option<{t}>", "None"),
            swift: Words { ty: "{t}?", read: "{r}.option { {inner} }", write: "{w}.option({v}) { {inner} }", literal: "nil" },
            kotlin: Words { ty: "{t}?", read: "{r}.option { {inner} }", write: "{w}.option({v}) { {inner} }", literal: "null" },
        },
        Type::Array(_) => &Row {
            copy: false, taken: Taken::Items,
            rust: ("Vec<{t}>", "Vec::new()"),
            swift: Words { ty: "[{t}]", read: "{r}.array { {inner} }", write: "{w}.array({v}) { {inner} }", literal: "[]" },
            kotlin: Words { ty: "List<{t}>", read: "{r}.array { {inner} }", write: "{w}.array({v}) { {inner} }", literal: "emptyList()" },
        },
    }
}

/// What a closure of `option` or `array` calls its reader (or writer) and its value. Swift's are passed `inout`, so
/// the closure must use its own; Kotlin's are the one object outside it.
fn inside(language: Language, stream: &str) -> (&str, &'static str) {
    match language {
        Language::Swift => ("$0", "$1"),
        Language::Rust | Language::Kotlin => (stream, "it"),
    }
}

impl Type {
    fn words(&self, language: Language) -> Words {
        let row = row(self);
        match language {
            Language::Rust => Words {
                ty: row.rust.0,
                read: "Value::take({r})?",
                write: "Value::put({v}, {w});",
                literal: row.rust.1,
            },
            Language::Swift => row.swift,
            Language::Kotlin => row.kotlin,
        }
    }

    pub fn inner(&self) -> Option<&Type> {
        match self {
            Type::Option(inner) | Type::Array(inner) => Some(inner),
            Type::Bool
            | Type::I32
            | Type::F64
            | Type::Str
            | Type::Color
            | Type::Point
            | Type::Insets
            | Type::Icon
            | Type::Enum(_)
            | Type::Record(_)
            | Type::Object(_) => None,
        }
    }

    /// The `{t}` of its words.
    fn named(&self, language: Language) -> String {
        match self {
            Type::Enum(name) | Type::Record(name) => name.clone(),
            Type::Object(kind) => upper_camel(kind),
            _ => self
                .inner()
                .map(|inner| inner.name(language))
                .unwrap_or_default(),
        }
    }

    pub fn name(&self, language: Language) -> String {
        fill(self.words(language).ty, &[("t", &self.named(language))])
    }

    /// An expression reading one off `stream`.
    pub fn read(&self, model: &Model, language: Language, stream: &str) -> String {
        let inner = self
            .inner()
            .map(|inner| inner.read(model, language, inside(language, stream).0));
        fill(
            self.words(language).read,
            &[
                ("r", stream),
                ("t", &self.named(language)),
                ("zero", &self.literal(language, &model.zero(self))),
                ("inner", &inner.unwrap_or_default()),
            ],
        )
    }

    /// A statement writing `value` to `stream`.
    pub fn write(&self, language: Language, stream: &str, value: &str) -> String {
        let inner = self.inner().map(|inner| {
            let (stream, value) = inside(language, stream);
            inner.write(language, stream, value)
        });
        fill(
            self.words(language).write,
            &[
                ("w", stream),
                ("v", value),
                ("inner", &inner.unwrap_or_default()),
            ],
        )
    }

    pub fn literal(&self, language: Language, literal: &Literal) -> String {
        let parts = literal.spell(language);
        let holes = ["0", "1", "2", "3"];
        let name = self.named(language);
        let mut values: Vec<(&str, &str)> = holes
            .into_iter()
            .zip(parts.iter().map(String::as_str))
            .collect();
        values.push(("t", &name));
        fill(self.words(language).literal, &values)
    }

    pub fn is_copy(&self, model: &Model) -> bool {
        // The row first: an array is never `Copy`, and a record may hold itself in one.
        row(self).copy
            && match self {
                Type::Record(name) => model.records[name]
                    .fields
                    .iter()
                    .all(|field| field.ty.is_copy(model)),
                _ => self.inner().is_none_or(|inner| inner.is_copy(model)),
            }
    }

    /// The Rust parameter a builder takes one in, and `value` (that parameter) as the field's type.
    pub fn taken(&self, value: &str) -> (String, String) {
        let name = self.name(Language::Rust);
        match row(self).taken {
            Taken::AsIs => (name, value.to_owned()),
            Taken::Into => (format!("impl Into<{name}>"), format!("{value}.into()")),
            Taken::Items => (
                format!(
                    "impl IntoIterator<Item = impl Into<{}>>",
                    self.named(Language::Rust)
                ),
                format!("{value}.into_iter().map(Into::into).collect()"),
            ),
        }
    }
}

impl Field {
    /// Its value before anything is read: its default, or nothing of its type.
    pub fn initial(&self, model: &Model, language: Language) -> String {
        match &self.default {
            Some(default) => self.ty.literal(language, default),
            None => self.ty.literal(language, &model.zero(&self.ty)),
        }
    }
}

impl Literal {
    /// Its parts as `language` writes them, for the `{0}`… of a type's literal.
    fn spell(&self, language: Language) -> Vec<String> {
        match self {
            Literal::Bool(value) => vec![value.to_string()],
            // Kotlin reads -2147483648 as minus a Long.
            Literal::I32(i32::MIN) if language == Language::Kotlin => vec!["Int.MIN_VALUE".into()],
            Literal::I32(value) => vec![value.to_string()],
            Literal::F64(value) => vec![float(language, *value)],
            Literal::Str(value) => vec![quoted(language, value)],
            Literal::Color(channels) => channels.map(|c| format!("{c:02x}")).to_vec(),
            Literal::Floats(values) => values.iter().map(|v| float(language, *v)).collect(),
            Literal::Variant(name) => vec![variant(language, name)],
            Literal::Empty => Vec::new(),
        }
    }
}

/// An enum's variant as `language` declares it.
pub fn variant(language: Language, name: &str) -> String {
    match language {
        Language::Rust | Language::Kotlin => upper_camel(name),
        Language::Swift => member(language, name),
    }
}

fn float(language: Language, value: f64) -> String {
    let [nan, infinity] = match language {
        Language::Rust => ["f64::NAN", "f64::INFINITY"],
        Language::Swift => ["Double.nan", "Double.infinity"],
        Language::Kotlin => ["Double.NaN", "Double.POSITIVE_INFINITY"],
    };
    match value {
        _ if value.is_nan() => nan.to_owned(),
        f64::INFINITY => infinity.to_owned(),
        f64::NEG_INFINITY => format!("-{infinity}"),
        // `{:?}`: always a point or an exponent, so no language reads an integer.
        _ => format!("{value:?}"),
    }
}

/// A string literal nothing in `text` can end. Rust's escapes are Swift's too (`\u{…}`, and `\(` cannot come out of
/// them); Kotlin's are UTF-16 units, with `$` escaped against templates.
fn quoted(language: Language, text: &str) -> String {
    match language {
        Language::Rust | Language::Swift => format!("{text:?}"),
        Language::Kotlin => {
            let units = text.encode_utf16().map(|unit| match u8::try_from(unit) {
                Ok(byte) if matches!(byte, b' '..=b'~') && !b"\"\\$".contains(&byte) => {
                    char::from(byte).to_string()
                }
                _ => format!("\\u{unit:04x}"),
            });
            format!("\"{}\"", units.collect::<String>())
        }
    }
}

/// `text` as the doc comment above a declaration; nothing when empty. Control characters (a bare carriage return
/// ends a comment in some of them) become spaces, and Kotlin's block comments cannot be closed or nested.
pub fn doc(language: Language, text: &str) -> String {
    let line = |line: &str| {
        line.replace(|c: char| c.is_control(), " ")
            .trim_end()
            .to_owned()
    };
    let lines: Vec<String> = text.trim().lines().map(line).collect();
    let block = |lines: Vec<String>| match &lines[..] {
        [one] => format!("/** {one} */"),
        _ => format!("/**\n{}\n */", prefixed(" *", &lines)),
    };
    match language {
        _ if lines.is_empty() => String::new(),
        Language::Rust | Language::Swift => prefixed("///", &lines),
        Language::Kotlin => block(
            lines
                .iter()
                .map(|line| line.replace("*/", "*&#47;").replace("/*", "/&#42;"))
                .collect(),
        ),
    }
}

fn prefixed(prefix: &str, lines: &[String]) -> String {
    let line = |line: &String| format!("{prefix} {line}").trim_end().to_owned();
    lines.iter().map(line).collect::<Vec<_>>().join("\n")
}
