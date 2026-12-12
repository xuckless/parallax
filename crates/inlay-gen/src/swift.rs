//! `apple/Generated.swift`: the same types, each kind's open base class over the runtime's, and the Objective-C
//! factory the Rust host looks up by name. Contract: docs/inlay-specs.md.

use crate::names::{member, upper_camel};
use crate::spec::{Enum, Event, Field, Host, Kind, Model, Record, Shape};
use crate::template::{fill, lines};
use crate::types::{Language, Type, doc, variant};
use crate::{ENGINE, HEADER};

const SWIFT: Language = Language::Swift;

pub fn file(model: &Model, package: &str) -> String {
    let enums = model.enums.iter().map(|(name, def)| enumeration(name, def));
    let records = model
        .records
        .iter()
        .map(|(name, def)| record(model, name, def));
    let kinds = model
        .kinds
        .iter()
        .filter_map(|kind| Some(self::kind(model, kind, kind.apple?)));
    let runtime = match package {
        ENGINE => "",
        _ => "import parallax_inlay",
    };
    fill(
        FILE,
        &[
            ("header", HEADER),
            ("runtime", runtime),
            ("items", &lines(enums.chain(records).chain(kinds))),
        ],
    )
}

const FILE: &str = r#"{header}

{runtime}
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
{items}
"#;

fn enumeration(name: &str, def: &Enum) -> String {
    let cases = def
        .variants
        .iter()
        .map(|name| format!("case {}", variant(SWIFT, name)));
    fill(
        "\n{doc}\npublic enum {name}: UInt16 {\n  {cases}\n}",
        &[
            ("doc", &doc(SWIFT, &def.doc)),
            ("name", name),
            ("cases", &lines(cases)),
        ],
    )
}

fn record(model: &Model, name: &str, def: &Record) -> String {
    let parameters: Vec<String> = def
        .fields
        .iter()
        .map(|field| {
            format!(
                "{}: {} = {}",
                member(SWIFT, &field.name),
                field.ty.name(SWIFT),
                zero(model, field)
            )
        })
        .collect();
    let fields = def.fields.iter().map(|field| {
        let name = member(SWIFT, &field.name);
        documented(
            &field.doc,
            &format!("public var {name}: {}", field.ty.name(SWIFT)),
        )
    });
    let each = |item: &dyn Fn(&str, &Field) -> String| {
        lines(
            def.fields
                .iter()
                .map(|field| item(&member(SWIFT, &field.name), field)),
        )
    };
    fill(
        RECORD,
        &[
            ("doc", &doc(SWIFT, &def.doc)),
            ("name", name),
            ("fields", &lines(fields)),
            ("parameters", &parameters.join(", ")),
            ("inits", &each(&|name, _| format!("self.{name} = {name}"))),
            (
                "reads",
                &each(&|name, field| {
                    format!("self.{name} = {}", field.ty.read(model, SWIFT, "reader"))
                }),
            ),
            (
                "writes",
                &each(&|name, field| field.ty.write(SWIFT, "writer", &format!("self.{name}"))),
            ),
        ],
    )
}

const RECORD: &str = r#"
{doc}
public struct {name}: Equatable {
  {fields}

  public init({parameters}) {
    {inits}
  }

  init(from reader: inout Reader) {
    {reads}
  }

  func put(into writer: inout Writer) {
    {writes}
  }
}"#;

/// A prop's access level. One with a handle names the object's hand-written class, which need not be public.
fn access(prop: &Field, level: &'static str) -> &'static str {
    match prop.ty {
        Type::Object(_) => "",
        _ => level,
    }
}

/// A field's value before anything is read.
fn zero(model: &Model, field: &Field) -> String {
    let zero = model.zero(&field.ty);
    field
        .ty
        .literal(SWIFT, field.default.as_ref().unwrap_or(&zero))
}

fn documented(text: &str, item: &str) -> String {
    fill(
        "{doc}\n{item}",
        &[("doc", &doc(SWIFT, text)), ("item", item)],
    )
}

fn kind(model: &Model, kind: &Kind, host: Host) -> String {
    let fields = kind.props.iter().map(|prop| {
        documented(
            &prop.doc,
            &format!(
                "{}var {}: {} = {}",
                access(prop, "public "),
                member(SWIFT, &prop.name),
                prop.ty.name(SWIFT),
                zero(model, prop)
            ),
        )
    });
    let setters = kind.props.iter().map(|prop| {
        documented(
            &prop.doc,
            &format!(
                "{}func set{}(_ {}: {}) {}",
                access(prop, "open "),
                upper_camel(&prop.name),
                member(SWIFT, &prop.name),
                prop.ty.name(SWIFT),
                "{}"
            ),
        )
    });
    let each_set =
        |statement: &dyn Fn(&Field) -> String| {
            lines(kind.props.iter().enumerate().map(|(bit, prop)| {
                format!("if mask & (1 << {bit}) != 0 {{ {} }}", statement(prop))
            }))
        };
    let commands = kind.commands.iter().map(|command| {
        let value = parameter(command);
        documented(
            &command.doc,
            &format!("open func {}({value}) {{}}", member(SWIFT, &command.name)),
        )
    });
    let cases = kind.commands.iter().enumerate().map(|(index, command)| {
        let value = command.value.as_ref();
        let value = value.map(|ty| ty.read(model, SWIFT, "reader"));
        format!(
            "case {index}: {}({})",
            member(SWIFT, &command.name),
            value.unwrap_or_default()
        )
    });
    let emits = kind.events.iter().enumerate().map(|(index, event)| {
        let write = event
            .value
            .as_ref()
            .map(|ty| format!(" {{ {} }}", ty.write(SWIFT, "$0", "value")));
        let echo = event
            .echoes
            .as_ref()
            .map(|prop| format!("props.{} = value; ", member(SWIFT, prop)));
        documented(
            &event.doc,
            &format!(
                "{}public func emit{}({}) {{ {}emit({index}){} }}",
                // `emit` goes from any thread; `props` is the main thread's.
                if event.echoes.is_none() {
                    "nonisolated "
                } else {
                    ""
                },
                upper_camel(&event.name),
                parameter(event),
                echo.unwrap_or_default(),
                write.unwrap_or_default()
            ),
        )
    });
    let base = match (&kind.shape, host) {
        (Shape::Object, _) => "InlayObject",
        (Shape::View(_), Host::Plain) => "InlayView",
        (Shape::View(_), Host::SwiftUi) => "SwiftUIInlay",
    };
    let property = |prop: &Field| member(SWIFT, &prop.name);
    fill(
        KIND,
        &[
            ("doc", &doc(SWIFT, &kind.doc)),
            ("kind", &kind.name),
            ("name", &upper_camel(&kind.name)),
            ("base", base),
            ("fields", &lines(fields)),
            ("setters", &lines(setters)),
            ("commands", &lines(commands)),
            ("emits", &lines(emits)),
            (
                "reads",
                &each_set(&|prop| {
                    format!(
                        "props.{} = {}",
                        property(prop),
                        prop.ty.read(model, SWIFT, "reader")
                    )
                }),
            ),
            (
                "sets",
                &each_set(&|prop| {
                    format!("set{}(props.{})", upper_camel(&prop.name), property(prop))
                }),
            ),
            ("cases", &lines(cases)),
        ],
    )
}

/// An event's or command's value as a parameter.
fn parameter(event: &Event) -> String {
    let value = event.value.as_ref();
    value
        .map(|ty| format!("_ value: {}", ty.name(SWIFT)))
        .unwrap_or_default()
}

const KIND: &str = r#"
{doc}
public struct {name}Props {
  {fields}

  public init() {}
}

{doc}
///
/// Your `{name}Inlay` extends it and overrides what it needs.
open class {name}InlayBase: {base} {
  public private(set) var props = {name}Props()

  // Props: called for each one that changed, once `props` holds them all.
  {setters}
  /// After the setters of one change.
  open func done() {}

  {commands}

  // Events. One that echoes a prop sets it, as the Rust side does: the prop comes back only if the app refuses it.
  {emits}

  public final override func apply(mask: UInt64, from reader: inout Reader) {
    {reads}
    {sets}
    done()
  }

  public final override func command(_ index: UInt16, from reader: inout Reader) {
    switch index {
    {cases}
    default: break
    }
  }
}

@objc(PLXMake_{kind})
final class {name}InlayFactory: NSObject, InlayFactory {
  static func make() -> InlayObject { {name}Inlay() }
}"#;
