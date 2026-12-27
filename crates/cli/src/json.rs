//! `--json` on `doctor` and `build` (docs/cli-json.md). The command runs again as a child whose standard output is our
//! standard error, so everything it and its tools print lands there; the child writes one JSON object to a file, and we
//! print that. So no target has code for it, as pgo.rs.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Map, Value, json};

use crate::args_after_parallax;
use crate::error::CliError;
use crate::template;

/// The shape's version, the object's `schema`: raised only when a field is removed or changes meaning.
const SCHEMA: u32 = 1;

/// The flag the child gets, followed by the file to write; not for people.
const REPORT_TO: &str = "--json-to";

/// Who reads this run.
#[derive(Debug, PartialEq)]
pub enum Output {
    Text,
    /// `--json`: relay the child's object.
    Json,
    /// The child: run, then write the object here.
    Report(PathBuf),
}

/// The verbs that take `--json`, each with the fields it adds to the object and what they hold until known. To add a
/// verb: a row, and its fields' inserts in main.rs.
fn fields(verb: &str) -> Option<Value> {
    [
        ("doctor", json!({ "host": null, "tools": [] })),
        (
            "build",
            json!({ "target": null, "profile": null, "artifacts": [] }),
        ),
    ]
    .into_iter()
    .find(|(name, _)| *name == verb)
    .map(|(_, fields)| fields)
}

/// The output `args` ask for, and `args` without that flag.
pub fn output(args: &[String]) -> Result<(Output, Vec<String>), CliError> {
    let mut rest = args.to_vec();
    let end = rest.iter().position(|a| a == "--").unwrap_or(rest.len());
    let Some(at) = rest[..end]
        .iter()
        .position(|a| a == "--json" || a == REPORT_TO)
    else {
        return Ok((Output::Text, rest));
    };
    let verb = args_after_parallax(args).first().map(String::as_str);
    if verb.and_then(fields).is_none() {
        return Err(CliError::Usage(
            "--json goes with doctor and build only".into(),
        ));
    }
    let output = match rest.remove(at) {
        flag if flag == REPORT_TO && at < rest.len() => Output::Report(rest.remove(at).into()),
        _ => Output::Json,
    };
    Ok((output, rest))
}

/// Runs `args` (without `--json`) as the child and prints its object; the exit code is the child's.
pub fn relay(args: &[String]) -> Result<i32, CliError> {
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |source| CliError::Io { path, source }
    };
    let report = tempfile::NamedTempFile::new().map_err(io(&std::env::temp_dir()))?;
    let exe = std::env::current_exe().map_err(io(Path::new("cargo-parallax")))?;
    let mut child = args.to_vec();
    let end = child.iter().position(|a| a == "--").unwrap_or(child.len());
    child.splice(
        end..end,
        [REPORT_TO.into(), report.path().display().to_string()],
    );
    let status = Command::new(&exe)
        .args(child)
        .stdout(Stdio::from(std::io::stderr()))
        .status()
        .map_err(io(&exe))?;
    let object = template::read(report.path())?;
    // A child that was killed wrote nothing: the reader still gets an object.
    match object.is_empty() {
        true => println!(
            "{}",
            object_of(
                args,
                Map::new(),
                Some(format!("cargo parallax ended with {status}"))
            )
        ),
        false => println!("{}", String::from_utf8_lossy(&object)),
    }
    Ok(status.code().unwrap_or(1))
}

/// The child's end: `found` over the verb's empty fields, and how it went.
pub fn report(
    path: &Path,
    args: &[String],
    found: Map<String, Value>,
    error: Option<String>,
) -> Result<(), CliError> {
    template::write(path, object_of(args, found, error).to_string().as_bytes())
}

fn object_of(args: &[String], found: Map<String, Value>, error: Option<String>) -> Value {
    let verb = args_after_parallax(args)
        .first()
        .map(String::as_str)
        .unwrap_or_default();
    let mut object = json!({
        "schema": SCHEMA,
        "command": verb,
        "ok": error.is_none(),
        "error": error,
    });
    if let Value::Object(object) = &mut object {
        if let Some(Value::Object(empty)) = fields(verb) {
            object.extend(empty);
        }
        object.extend(found);
    }
    object
}
