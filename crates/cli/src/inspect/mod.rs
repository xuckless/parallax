//! `cargo parallax inspect` (docs/cli-inspect.md): sees and drives a running app that was built with `--inspect`. One
//! command and out, a prompt (no command), or an MCP server for an agent (`--mcp`). What the app can be asked is
//! `parallax_inspect::protocol`; [`find`] finds the app, [`COMMANDS`] is what people type, [`mcp`] what agents call.

pub mod find;
mod mcp;
pub mod relay;

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use base64::Engine as _;
use parallax_inspect::protocol::{
    Acted, Failure, FrameTimes, LayoutBox, LogLine, Node, Outcome, Request, Screenshot, Target,
    WindowInfo,
};
use serde_json::{Value, json};

use crate::args_after_parallax;
use crate::error::CliError;
use find::{Connection, Where};

/// How long `wait` and `idle` wait when no `--timeout` says.
const DEFAULT_WAIT_MS: u64 = 10_000;
/// How many log lines `logs` gives when no number says.
const DEFAULT_LOG_LINES: usize = 50;
/// Where `screenshot` writes when no file is named.
const DEFAULT_SCREENSHOT: &str = "screenshot.png";

/// What to do once attached.
enum Mode {
    /// Read commands from standard input.
    Prompt,
    /// Serve MCP on standard input and output.
    Mcp,
    /// Do this.
    Once(Asked),
}

/// A command as asked: the request, and for `screenshot` the file.
struct Asked {
    request: Request,
    file: Option<PathBuf>,
}

impl From<Request> for Asked {
    fn from(request: Request) -> Self {
        Self {
            request,
            file: None,
        }
    }
}

/// How an answer is printed.
#[derive(Clone, Copy, PartialEq)]
enum Print {
    /// For people.
    Text,
    /// The answer's JSON, one line; a failure as `{"error": …}`.
    Json,
}

/// One `cargo parallax inspect` invocation.
pub struct Invocation {
    place: Where,
    window: Option<u64>,
    print: Print,
    mode: Mode,
}

/// A command people type.
struct Command {
    name: &'static str,
    args: &'static str,
    about: &'static str,
    parse: fn(&[String]) -> Result<Asked, String>,
}

/// The commands. To add one: a row, a request in `parallax_inspect::protocol` and a tool in mcp.rs.
const COMMANDS: [Command; 16] = [
    Command {
        name: "tree",
        args: "[<selector>]",
        about: "the semantics tree: what a screen reader is told",
        parse: |args| {
            at_most(args, 1)?;
            Ok(Request::Tree {
                selector: args.first().cloned(),
            }
            .into())
        },
    },
    Command {
        name: "layout",
        args: "",
        about: "the stacks' boxes, padding, gaps and overflow",
        parse: |args| alone(args, Request::Layout),
    },
    Command {
        name: "screenshot",
        args: "[<file.png>]",
        about: "the window's pixels, into a file; on Android the whole screen's",
        parse: |args| {
            at_most(args, 1)?;
            let file = args.first().map_or(DEFAULT_SCREENSHOT, String::as_str);
            Ok(Asked {
                request: Request::Screenshot,
                file: Some(file.into()),
            })
        },
    },
    Command {
        name: "tap",
        args: "<place>",
        about: "click, or tap with a finger on a phone",
        parse: |args| {
            let [at] = exactly(args)?;
            Ok(Request::Tap { at }.into())
        },
    },
    Command {
        name: "long-press",
        args: "<place>",
        about: "hold a finger past the long-press time",
        parse: |args| {
            let [at] = exactly(args)?;
            Ok(Request::LongPress { at }.into())
        },
    },
    Command {
        name: "type",
        args: "<text> [<place>]",
        about: "type into what has the focus, or into a place, tapped first",
        parse: |args| {
            at_most(args, 2)?;
            let text = args.first().ok_or("needs the text")?.clone();
            let into = args.get(1).map(|into| into.as_str().into());
            Ok(Request::Type { text, into }.into())
        },
    },
    Command {
        name: "scroll",
        args: "<right> <down> [<place>]",
        about: "turn the wheel by pixels over a place, else the middle; negative goes back",
        parse: |args| {
            at_most(args, 3)?;
            let [right, down, at @ ..] = args else {
                return Err("needs how far right and how far down".into());
            };
            let pixels = |text: &String| {
                text.parse::<f32>()
                    .map_err(|_| format!("{text:?} is no number of pixels"))
            };
            Ok(Request::Scroll {
                right: pixels(right)?,
                down: pixels(down)?,
                at: at.first().map(|at| at.as_str().into()),
            }
            .into())
        },
    },
    Command {
        name: "drag",
        args: "<place> <place>",
        about: "press at one, move to the other, let go",
        parse: |args| {
            let [from, to] = exactly(args)?;
            Ok(Request::Drag { from, to }.into())
        },
    },
    Command {
        name: "key",
        args: "<key>",
        about: "press a key: enter, escape, ctrl-a, shift-tab",
        parse: |args| match args {
            [key] => Ok(Request::Key { key: key.clone() }.into()),
            _ => Err("needs one key".into()),
        },
    },
    Command {
        name: "back",
        args: "",
        about: "the system's back",
        parse: |args| alone(args, Request::Back),
    },
    Command {
        name: "wait",
        args: "<selector> [--gone] [--timeout <ms>]",
        about: "until it shows, or shows no more",
        parse: |args| {
            let (timeout_ms, mut rest) = timeout(args)?;
            let all = rest.len();
            rest.retain(|arg| arg != "--gone");
            let gone = rest.len() < all;
            match &rest[..] {
                [selector] => Ok(Request::WaitFor {
                    selector: selector.clone(),
                    gone,
                    timeout_ms,
                }
                .into()),
                _ => Err("needs one selector".into()),
            }
        },
    },
    Command {
        name: "idle",
        args: "[--timeout <ms>]",
        about: "until the window draws nothing new",
        parse: |args| {
            let (timeout_ms, rest) = timeout(args)?;
            alone(&rest, Request::WaitUntilIdle { timeout_ms })
        },
    },
    Command {
        name: "logs",
        args: "[<lines>]",
        about: "the last log lines",
        parse: |args| {
            at_most(args, 1)?;
            let lines = match args.first() {
                Some(lines) => lines
                    .parse()
                    .map_err(|_| format!("{lines:?} is no number of lines"))?,
                None => DEFAULT_LOG_LINES,
            };
            Ok(Request::Logs { lines }.into())
        },
    },
    Command {
        name: "frames",
        args: "",
        about: "how long the last frames took, and how many were dropped",
        parse: |args| alone(args, Request::FrameTimes),
    },
    Command {
        name: "windows",
        args: "",
        about: "the open windows and their ids, for --window",
        parse: |args| alone(args, Request::Windows),
    },
    Command {
        name: "help",
        args: "",
        about: "this list",
        parse: |_| Err(help()),
    },
];

fn at_most(args: &[String], most: usize) -> Result<(), String> {
    match args.get(most) {
        Some(extra) => Err(format!(
            "{extra:?} is one too many; put quotes around what has spaces"
        )),
        None => Ok(()),
    }
}

fn alone(args: &[String], request: Request) -> Result<Asked, String> {
    at_most(args, 0)?;
    Ok(request.into())
}

fn exactly<const N: usize>(args: &[String]) -> Result<[Target; N], String> {
    at_most(args, N)?;
    let places: Vec<Target> = args.iter().map(|place| place.as_str().into()).collect();
    places
        .try_into()
        .map_err(|_| format!("needs {N} of <place>: a selector, or a point as 120,48"))
}

/// `--timeout <ms>` out of `args`, and the rest.
fn timeout(args: &[String]) -> Result<(u64, Vec<String>), String> {
    let mut rest = args.to_vec();
    let Some(at) = rest.iter().position(|arg| arg == "--timeout") else {
        return Ok((DEFAULT_WAIT_MS, rest));
    };
    let ms = rest
        .get(at + 1)
        .and_then(|ms| ms.parse().ok())
        .ok_or("--timeout needs milliseconds")?;
    rest.drain(at..=at + 1);
    Ok((ms, rest))
}

fn help() -> String {
    let rows = COMMANDS.iter().map(|command| {
        let usage = format!("{} {}", command.name, command.args);
        format!("  {usage:<44} {}", command.about)
    });
    format!(
        "{}\n\nA <place> is a selector or a point as 120,48. A selector: id:save, label:Close, text:Total, \
         role:button[Save],\none inside another with >> and one of several with nth=: 'role:list >> text:Edit >> nth=0'.",
        rows.collect::<Vec<_>>().join("\n")
    )
}

fn asked(words: &[String]) -> Result<Asked, String> {
    let [name, args @ ..] = words else {
        return Err(help());
    };
    let command = COMMANDS
        .iter()
        .find(|command| command.name == name)
        .ok_or_else(|| format!("no command {name:?}; one of:\n{}", help()))?;
    (command.parse)(args).map_err(|why| match command.name {
        "help" => why,
        name => format!("{name} {}: {why}", command.args),
    })
}

/// `inspect [--on <target>] [--device <serial>] [--pid <n>] [--window <id>] [--json] [--mcp | <command> …]` (cargo passes
/// a leading `parallax`); `None` when the arguments are no `inspect` command.
pub fn parse(args: &[String]) -> Option<Result<Invocation, CliError>> {
    match args_after_parallax(args) {
        [verb, rest @ ..] if verb == "inspect" => Some(parse_flags(rest)),
        _ => None,
    }
}

fn parse_flags(args: &[String]) -> Result<Invocation, CliError> {
    let usage = |why: String| CliError::Inspect(why);
    let mut out = Invocation {
        place: Where::default(),
        window: None,
        print: Print::Text,
        mode: Mode::Prompt,
    };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || {
            rest.next()
                .ok_or_else(|| usage(format!("{arg} needs a value")))
        };
        let number = |text: &String| {
            text.parse::<u64>()
                .map_err(|_| usage(format!("{arg} {text:?} is no number")))
        };
        match arg.as_str() {
            "--on" => out.place.target = Some(find::target(value()?)?),
            "--device" => out.place.device = Some(value()?.clone()),
            "--pid" => out.place.pid = Some(number(value()?)?),
            "--window" => out.window = Some(number(value()?)?),
            "--json" => out.print = Print::Json,
            "--mcp" => out.mode = Mode::Mcp,
            "--help" | "-h" => return Err(usage(help())),
            flag if flag.starts_with("--") => {
                return Err(usage(format!("unknown argument {flag:?}")));
            }
            _ => {
                let mut words = vec![arg.clone()];
                words.extend(rest.by_ref().cloned());
                // Also after the command, where people put it.
                let all = words.len();
                words.retain(|word| word != "--json");
                if words.len() < all {
                    out.print = Print::Json;
                }
                out.mode = Mode::Once(asked(&words).map_err(usage)?);
            }
        }
    }
    Ok(out)
}

pub fn command(app_dir: &Path, invocation: Invocation) -> Result<(), CliError> {
    let Invocation {
        place,
        window,
        print,
        mode,
    } = invocation;
    match mode {
        Mode::Mcp => mcp::serve(place, window, app_dir.to_owned()),
        Mode::Once(asked) => {
            let mut connection = find::connect(&place, app_dir)?;
            match run(&mut connection, window, asked, print)? {
                Ok(()) => Ok(()),
                // The JSON on standard output has said why.
                Err(_) if print == Print::Json => std::process::exit(1),
                Err(failure) => Err(CliError::Inspect(failure.to_string())),
            }
        }
        Mode::Prompt => prompt(&mut find::connect(&place, app_dir)?, window, print),
    }
}

/// Reads a command a line until the input ends.
fn prompt(connection: &mut Connection, window: Option<u64>, print: Print) -> Result<(), CliError> {
    let stdin = std::io::stdin();
    let people = stdin.is_terminal();
    let app = &connection.client.app;
    eprintln!(
        "attached to {} ({}, process {}); help lists the commands, Ctrl-D ends",
        app.name, app.platform, app.pid
    );
    loop {
        if people {
            eprint!("> ");
            // A prompt that does not show is no reason to stop.
            let _ = std::io::stderr().flush();
        }
        let mut line = String::new();
        let read = stdin
            .lock()
            .read_line(&mut line)
            .map_err(|error| CliError::Inspect(format!("standard input: {error}")))?;
        if read == 0 {
            return Ok(());
        }
        let words = match words(&line) {
            Ok(words) if words.is_empty() => continue,
            words => words,
        };
        match words.and_then(|words| asked(&words)) {
            Ok(asked) => {
                if let Err(failure) = run(connection, window, asked, print)?
                    && print == Print::Text
                {
                    println!("{failure}");
                }
            }
            Err(why) => println!("{why}"),
        }
    }
}

/// A line's words; quotes, single or double, keep spaces in one.
fn words(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in line.chars() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                // `""` is a word too.
                word.get_or_insert_default();
            }
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (_, c) => word.get_or_insert_default().push(c),
        }
    }
    match quote {
        Some(open) => Err(format!("a {open} without its other")),
        None => {
            words.extend(word);
            Ok(words)
        }
    }
}

/// Asks and prints. The outer error ends the command: the app is gone, a file can't be written.
fn run(
    connection: &mut Connection,
    window: Option<u64>,
    asked: Asked,
    print: Print,
) -> Result<Result<(), Failure>, CliError> {
    let Asked { request, file } = asked;
    let outcome = connection
        .request(window, request.clone())
        .map_err(|error| CliError::Inspect(error.to_string()))?;
    let mut value = match outcome {
        Outcome::Done { value } => value,
        Outcome::Failed { error } => {
            if print == Print::Json {
                println!("{}", failure_json(&error));
            }
            return Ok(Err(error));
        }
    };
    if let Some(file) = file {
        let shot: Screenshot = read(value)?;
        let png = base64::engine::general_purpose::STANDARD
            .decode(&shot.png_base64)
            .map_err(|error| CliError::Inspect(format!("the screenshot: {error}")))?;
        crate::template::write(&file, &png)?;
        value = json!({
            "file": file, "width": shot.width, "height": shot.height, "shows": connection.screenshot_shows(),
        });
    }
    println!(
        "{}",
        match print {
            Print::Json => value.to_string(),
            Print::Text => text(&request, value)?,
        }
    );
    Ok(Ok(()))
}

/// A failure for a program: its kind and fields, and the sentence.
fn failure_json(failure: &Failure) -> Value {
    let mut error = json!(failure);
    error["message"] = failure.to_string().into();
    json!({ "error": error })
}

/// An answer as the type it is; the app is another version's when it is not.
fn read<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, CliError> {
    serde_json::from_value(value)
        .map_err(|error| CliError::Inspect(format!("an answer this version can't read: {error}")))
}

/// An answer for people.
fn text(request: &Request, value: Value) -> Result<String, CliError> {
    let lines = match request {
        Request::Tree { .. } => {
            let mut lines = Vec::new();
            tree_lines(&read(value)?, 0, &mut lines);
            lines
        }
        Request::Layout => read::<Vec<LayoutBox>>(value)?
            .iter()
            .flat_map(|stack| {
                let own = format!(
                    "stack {} padding {:?}, {} gaps",
                    at(stack.bounds),
                    stack.padding,
                    stack.gaps.len()
                );
                let children = stack.children.iter().map(|child| {
                    let over = match child.overflow > 0. {
                        true => format!("  overflows by {:.1}", child.overflow),
                        false => String::new(),
                    };
                    format!("  {}{over}", at(child.bounds))
                });
                std::iter::once(own).chain(children).collect::<Vec<_>>()
            })
            .collect(),
        Request::Logs { .. } => read::<Vec<LogLine>>(value)?
            .iter()
            .map(|line| format!("{:<5} {}: {}", line.level, line.target, line.message))
            .collect(),
        Request::FrameTimes => {
            let times: FrameTimes = read(value)?;
            let dropped = times
                .dropped
                .map_or("dropped: not told here".into(), |n| format!("{n} dropped"));
            vec![format!(
                "{} frames, drawn in {:.1} ms (half), {:.1} ms (95 of 100), {:.1} ms (slowest); {dropped}",
                times.frames, times.draw_p50_ms, times.draw_p95_ms, times.draw_max_ms
            )]
        }
        Request::Windows => read::<Vec<WindowInfo>>(value)?
            .iter()
            .map(|window| {
                format!(
                    "{} {:?} {}×{} at scale {}{}",
                    window.id,
                    window.title,
                    window.width,
                    window.height,
                    window.scale,
                    if window.active { ", active" } else { "" }
                )
            })
            .collect(),
        Request::Screenshot => vec![format!(
            "{} ({}×{}, {})",
            value["file"].as_str().unwrap_or_default(),
            value["width"],
            value["height"],
            value["shows"].as_str().unwrap_or_default()
        )],
        Request::WaitFor { .. } | Request::WaitUntilIdle { .. } | Request::Change { .. } => {
            vec!["done".into()]
        }
        Request::Tap { .. }
        | Request::LongPress { .. }
        | Request::Type { .. }
        | Request::Scroll { .. }
        | Request::Drag { .. }
        | Request::Key { .. }
        | Request::Back => {
            let acted: Acted = read(value)?;
            let place = acted.at.map(|at| format!(" at {:.0},{:.0}", at.x, at.y));
            let taken = match acted.handled {
                true => "",
                false => "; nothing in the app took it",
            };
            let still = match acted.settled {
                true => "",
                false => "; the window still moves",
            };
            vec![format!("done{}{taken}{still}", place.unwrap_or_default())]
        }
    };
    Ok(match lines.is_empty() {
        true => "none".into(),
        false => lines.join("\n"),
    })
}

fn at(rect: parallax_inspect::protocol::Rect) -> String {
    format!(
        "{:.0},{:.0} {:.0}×{:.0}",
        rect.x, rect.y, rect.width, rect.height
    )
}

/// One line a node: `Button "Save" id:save 24,80 120×32 [focused]`.
fn tree_lines(node: &Node, depth: usize, into: &mut Vec<String>) {
    let mut line = format!("{}{}", "  ".repeat(depth), node.role);
    let quoted = |name: &str, text: &Option<String>| {
        text.as_ref()
            .map_or(String::new(), |text| format!(" {name}{text:?}"))
    };
    line += &quoted("", &node.label);
    line += &quoted("value=", &node.value);
    line += &quoted("placeholder=", &node.placeholder);
    if let Some(id) = &node.id {
        line += &format!(" id:{id}");
    }
    if let Some(bounds) = node.bounds {
        line += &format!(" {}", at(bounds));
    }
    if !node.state.is_empty() {
        line += &format!(" [{}]", node.state.join(", "));
    }
    if node.native_view {
        line += " (native view)";
    }
    if node.bounds.is_some() && node.visible.is_none() {
        line += " (out of view)";
    }
    into.push(line);
    for child in &node.children {
        tree_lines(child, depth + 1, into);
    }
}
