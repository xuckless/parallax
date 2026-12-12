//! `android/kotlin/<package>/Generated.kt`: the same types and each kind's abstract base class over the runtime's.
//! Contract: docs/inlay-specs.md.

use crate::HEADER;
use crate::names::{member, upper_camel};
use crate::spec::{Enum, Event, Field, Host, Kind, Model, Record, Shape};
use crate::template::{fill, lines};
use crate::types::{Language, doc, variant};

const KOTLIN: Language = Language::Kotlin;

/// Where Runtime.kt is.
const RUNTIME: &str = "io.github.xuckless.parallax.inlay";

pub fn file(model: &Model, package: &str) -> String {
    let enums = model.enums.iter().map(|(name, def)| enumeration(name, def));
    let records = model
        .records
        .iter()
        .map(|(name, def)| record(model, name, def));
    let kinds = model
        .kinds
        .iter()
        .filter_map(|kind| Some(self::kind(model, kind, kind.android?)));
    let runtime = match package {
        RUNTIME => String::new(),
        _ => format!("import {RUNTIME}.*"),
    };
    fill(
        FILE,
        &[
            ("header", HEADER),
            ("package", package),
            ("runtime", &runtime),
            ("items", &lines(enums.chain(records).chain(kinds))),
        ],
    )
}

const FILE: &str = r#"{header}

package {package}

import android.content.Context
{runtime}
{items}
"#;

fn enumeration(name: &str, def: &Enum) -> String {
    let variants: Vec<String> = def.variants.iter().map(|v| variant(KOTLIN, v)).collect();
    fill(
        "\n{doc}\nenum class {name} { {variants} }",
        &[
            ("doc", &doc(KOTLIN, &def.doc)),
            ("name", name),
            ("variants", &variants.join(", ")),
        ],
    )
}

fn record(model: &Model, name: &str, def: &Record) -> String {
    let reads = def
        .fields
        .iter()
        .map(|field| format!("{},", field.ty.read(model, KOTLIN, "reader")));
    let writes = def.fields.iter().map(|field| {
        let value = format!("this.{}", member(KOTLIN, &field.name));
        field.ty.write(KOTLIN, "writer", &value)
    });
    fill(
        RECORD,
        &[
            ("doc", &doc(KOTLIN, &def.doc)),
            ("name", name),
            ("fields", &fields(model, &def.fields)),
            ("reads", &lines(reads)),
            ("writes", &lines(writes)),
        ],
    )
}

const RECORD: &str = r#"
{doc}
data class {name}(
    {fields}
) {
    fun put(writer: Writer) {
        {writes}
    }

    companion object {
        fun take(reader: Reader): {name} = {name}(
            {reads}
        )
    }
}"#;

/// Constructor properties, each with its value before anything is read.
fn fields(model: &Model, fields: &[Field]) -> String {
    lines(fields.iter().map(|field| {
        let zero = model.zero(&field.ty);
        let value = field
            .ty
            .literal(KOTLIN, field.default.as_ref().unwrap_or(&zero));
        documented(
            &field.doc,
            &format!(
                "val {}: {} = {value},",
                member(KOTLIN, &field.name),
                field.ty.name(KOTLIN)
            ),
        )
    }))
}

fn documented(text: &str, item: &str) -> String {
    fill(
        "{doc}\n{item}",
        &[("doc", &doc(KOTLIN, text)), ("item", item)],
    )
}

fn kind(model: &Model, kind: &Kind, host: Host) -> String {
    let setters = kind.props.iter().map(|prop| {
        documented(
            &prop.doc,
            &format!(
                "open fun set{}({}: {}) {}",
                upper_camel(&prop.name),
                member(KOTLIN, &prop.name),
                prop.ty.name(KOTLIN),
                "{}"
            ),
        )
    });
    let bit = |bit: usize| format!("if (mask and (1L shl {bit}) != 0L)");
    let reads = kind.props.iter().enumerate().map(|(index, prop)| {
        let name = member(KOTLIN, &prop.name);
        let read = prop.ty.read(model, KOTLIN, "reader");
        format!("{name} = {} {read} else props.{name},", bit(index))
    });
    let sets = kind.props.iter().enumerate().map(|(index, prop)| {
        let name = member(KOTLIN, &prop.name);
        format!(
            "{} set{}(props.{name})",
            bit(index),
            upper_camel(&prop.name)
        )
    });
    let commands = kind.commands.iter().map(|command| {
        documented(
            &command.doc,
            &format!(
                "open fun {}({}) {}",
                member(KOTLIN, &command.name),
                parameter(command),
                "{}"
            ),
        )
    });
    let cases = kind.commands.iter().enumerate().map(|(index, command)| {
        let value = command.value.as_ref();
        let value = value.map(|ty| ty.read(model, KOTLIN, "reader"));
        format!(
            "{index} -> {}({})",
            member(KOTLIN, &command.name),
            value.unwrap_or_default()
        )
    });
    let emits = kind.events.iter().enumerate().map(|(index, event)| {
        let name = upper_camel(&event.name);
        let parameter = parameter(event);
        let emit = match &event.value {
            Some(ty) => format!(
                "emit({index}) {{ writer -> {} }}",
                ty.write(KOTLIN, "writer", "value")
            ),
            None => format!("emit({index}) {{}}"),
        };
        let body = match &event.echoes {
            Some(prop) => {
                let prop = member(KOTLIN, prop);
                format!("{{\n    props = props.copy({prop} = value)\n    {emit}\n}}")
            }
            None => format!("= {emit}"),
        };
        documented(&event.doc, &format!("fun emit{name}({parameter}) {body}"))
    });
    let base = match (&kind.shape, host) {
        (Shape::Object, _) => "InlayObject",
        (Shape::View(_), Host::Plain) => "InlayView",
        (Shape::View(_), Host::Declarative) => "ComposeInlay",
    };
    let name = upper_camel(&kind.name);
    let values = [
        ("doc", doc(KOTLIN, &kind.doc)),
        ("name", name),
        ("base", base.to_owned()),
        ("fields", fields(model, &kind.props)),
        ("setters", lines(setters)),
        ("commands", lines(commands)),
        ("emits", lines(emits)),
        ("reads", lines(reads)),
        ("sets", lines(sets)),
        ("cases", lines(cases)),
    ];
    // A data class needs a property.
    let props = if kind.props.is_empty() {
        NO_PROPS
    } else {
        PROPS
    };
    let values: Vec<(&str, &str)> = values.iter().map(|(hole, text)| (*hole, &**text)).collect();
    fill(props, &values) + &fill(KIND, &values)
}

/// An event's or command's value as a parameter.
fn parameter(event: &Event) -> String {
    let value = event.value.as_ref();
    value
        .map(|ty| format!("value: {}", ty.name(KOTLIN)))
        .unwrap_or_default()
}

const PROPS: &str = r#"
{doc}
data class {name}Props(
    {fields}
)
"#;

const NO_PROPS: &str = r#"
{doc}
class {name}Props
"#;

const KIND: &str = r#"
/** Your `{name}Inlay(context: Context)` extends it and overrides what it needs. */
abstract class {name}InlayBase(context: Context) : {base}(context) {
    var props = {name}Props()
        private set

    // Props: called for each one that changed, once `props` holds them all.
    {setters}
    /** After the setters of one change. */
    open fun done() {}

    {commands}

    // Events. One that echoes a prop sets it, as the Rust side does: the prop comes back only if the app refuses it.
    {emits}

    final override fun apply(mask: Long, reader: Reader) {
        props = {name}Props(
            {reads}
        )
        {sets}
        done()
    }

    final override fun command(index: Int, reader: Reader) {
        when (index) {
            {cases}
        }
    }
}"#;
