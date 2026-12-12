//! Names: what a spec may call things, and how each language spells them. Spec names are words a letter starts
//! (`date_and_time`), so no two of them become one in camel case.

use crate::types::Language;

/// `[a-z][a-z0-9]*`, joined by single underscores: kinds, props, fields, variants, events, commands.
pub fn is_snake(name: &str) -> bool {
    name.split('_').all(|word| {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    }) && !UNSPEAKABLE.contains(&name)
}

/// An enum's or a record's name.
pub fn is_type(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric())
        && !TAKEN_TYPES.contains(&name)
}

pub fn is_kotlin_package(name: &str) -> bool {
    name.contains('.')
        && name
            .split('.')
            .all(|part| is_snake(part) && !KOTLIN_KEYWORDS.contains(&part))
}

/// `tab_bar` → `TabBar`.
pub fn upper_camel(name: &str) -> String {
    name.split('_')
        .map(|word| word[..1].to_ascii_uppercase() + &word[1..])
        .collect()
}

/// A prop, field, command or parameter as `language` declares and names it, its keywords escaped.
pub fn member(language: Language, name: &str) -> String {
    let camel = || {
        let upper = upper_camel(name);
        upper[..1].to_ascii_lowercase() + &upper[1..]
    };
    let (spelled, keywords, escape): (String, &[&str], fn(&str) -> String) = match language {
        Language::Rust => (name.to_owned(), RUST_KEYWORDS, |name| format!("r#{name}")),
        Language::Swift => (camel(), SWIFT_KEYWORDS, |name| format!("`{name}`")),
        Language::Kotlin => (camel(), KOTLIN_KEYWORDS, |name| format!("`{name}`")),
    };
    match keywords.contains(&spelled.as_str()) {
        true => escape(&spelled),
        false => spelled,
    }
}

/// Words Rust cannot name anything by, even raw.
const UNSPEAKABLE: &[&str] = &["self", "super", "crate"];

/// Props that would replace something generated beside them.
pub const TAKEN_PROPS: &[&str] = &["new"];

/// Props of a view whose `set…` method its runtime base class already has.
pub const TAKEN_VIEW_PROPS: &[&str] = &["background_color"];

/// Events whose `on_…` method `Inlay` already has.
pub const TAKEN_EVENTS: &[&str] = &["event", "native_view_attached"];

/// Commands that would override a runtime base class's or the language's own method (docs/inlay-generated.md's member
/// table, `NSObject`, `java.lang.Object`). A new runtime member adds its name.
pub const TAKEN_COMMANDS: &[&str] = &[
    "apply_props",
    "body",
    "content",
    "copy",
    "end",
    "finalize",
    "first_frame_drawn",
    "listen",
    "live_inlay",
    "measure",
    "notify",
    "props",
    "props_changed",
    "request_size",
    "reset_for_next_inlay",
    "run_command",
    "screen_proximity_changed",
    "send_event",
    "stop_listening",
    "view",
    "view_failed",
    "wait",
    "will_be_destroyed",
];

/// Type names the generated code of some language uses unqualified. A type a template starts naming adds its name.
const TAKEN_TYPES: &[&str] = &[
    "Any",
    "Array",
    "Bool",
    "Boolean",
    "Clone",
    "ComposeInlayView",
    "Context",
    "Copy",
    "Debug",
    "Default",
    "Double",
    "Eq",
    "Float",
    "Fn",
    "From",
    "Hash",
    "InlayFactory",
    "InlayIcon",
    "InlayObject",
    "InlayView",
    "Insets",
    "Int",
    "Int32",
    "Into",
    "IntoIterator",
    "Iterator",
    "List",
    "Long",
    "None",
    "Nothing",
    "Option",
    "Optional",
    "PartialEq",
    "PlatformColor",
    "PlatformInsets",
    "PlatformView",
    "Protocol",
    "ScreenProximity",
    "Self",
    "SizeLimits",
    "Sized",
    "Some",
    "String",
    "SwiftUIInlayView",
    "Type",
    "UInt16",
    "UInt64",
    "Unit",
    "Vec",
    "Void",
    "WireReader",
    "WireValue",
    "WireWriter",
];

/// Strict and reserved keywords of the 2024 edition (The Rust Reference, Keywords).
const RUST_KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do", "dyn",
    "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let",
    "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return",
    "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe", "unsized", "use",
    "virtual", "where", "while", "yield",
];

/// Reserved words (The Swift Programming Language, Lexical Structure), in declarations, statements and expressions.
const SWIFT_KEYWORDS: &[&str] = &[
    "as",
    "associatedtype",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "defer",
    "deinit",
    "do",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "fileprivate",
    "for",
    "func",
    "guard",
    "if",
    "import",
    "in",
    "init",
    "inout",
    "internal",
    "is",
    "let",
    "nil",
    "operator",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
    "static",
    "struct",
    "subscript",
    "switch",
    "throw",
    "throws",
    "true",
    "try",
    "typealias",
    "var",
    "where",
    "while",
];

/// Hard keywords (Kotlin's Keywords and operators).
const KOTLIN_KEYWORDS: &[&str] = &[
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];
