//! Launch options, so a screenshot or a check opens the app where it wants: `--appearance <light|dark|system>`,
//! `--look <name>` (parallax-presets' LOOKS: neutral is Paraphrase's own), `--size <w>x<h>` (the desktop window),
//! `--place <name>` (nav::PLACES), `--route <route>` (`post:12`, `profile:3`, `compose`; nav::Route::parse) and
//! `--open <overlay>` (`OVERLAYS`: the account drawer, the shortcuts sheet, a toast), so a screenshot shows a modal state.
//! `--autoscroll <seconds>` scrolls the shown place down for that long and logs its frame times (lib.rs `autoscroll`).
//! Desktop and iOS read the command line, the web the page's query (`?appearance=light&place=explore`), Android the
//! Activity's extras (`am start --es place explore`).

use parallax_presets::LOOKS;

use parallax::gpui::{App, Entity, Window};
use parallax::widgets::{Toast, ToastTimeout};

use crate::commands;
use crate::nav::{self, PLACES, Place, Route};
use crate::state::{self, Paraphrase};
use crate::theme::{MODES, ThemeChoice};

pub struct Options {
    pub theme: ThemeChoice,
    /// The desktop window's logical size.
    pub size: (f32, f32),
    pub place: Place,
    pub route: Option<Route>,
    pub overlay: Option<Overlay>,
    /// Scroll the shown place down for this long, logging frame times.
    pub autoscroll: Option<f32>,
}

/// Opens a modal over the app.
pub type Overlay = fn(&Entity<Paraphrase>, &mut Window, &mut App);

/// `--open` names → the modal it opens. To add one: a row.
const OVERLAYS: [(&str, Overlay); 4] = [
    ("drawer", nav::open_drawer),
    ("shortcuts", |_, window, cx| {
        commands::open_shortcuts(window, cx)
    }),
    ("pro", |_, window, cx| nav::open_pro(window, cx)),
    // The follow toast with its undo, kept until closed so a screenshot catches it.
    ("toast", |_, window, cx| {
        let toast = Toast::new("Following")
            .action("Undo", |_, _| {})
            .timeout(ToastTimeout::Never);
        state::show_toast(toast, window, cx);
    }),
];

/// The options in `args` (program name left out), pairs of flag and value. Anything unknown is an error naming
/// what is accepted.
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Options, String> {
    let mut options = Options {
        theme: ThemeChoice::DEFAULT,
        size: (1180., 820.),
        place: Place::Home,
        route: None,
        overlay: None,
        autoscroll: None,
    };
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("{} needs a value", pair[0].as_ref()));
        };
        let value = value.as_ref();
        match flag.as_ref() {
            "--appearance" => options.theme.mode = pick(&MODES, value, "--appearance")?,
            "--look" => options.theme.look = pick(&LOOKS, value, "--look")?,
            "--place" => {
                let names: Vec<(&str, Place)> = PLACES.iter().map(|r| (r.name, r.place)).collect();
                options.place = pick(&names, value, "--place")?;
            }
            "--open" => options.overlay = Some(pick(&OVERLAYS, value, "--open")?),
            "--route" => {
                options.route =
                    Some(Route::parse(value).ok_or(format!("--route {value}: unknown"))?)
            }
            "--autoscroll" => {
                let seconds = value
                    .parse()
                    .map_err(|_| format!("--autoscroll takes seconds, not {value}"))?;
                options.autoscroll = Some(seconds);
            }
            "--size" => {
                let (w, h) = value
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .ok_or(format!("--size takes <w>x<h>, not {value}"))?;
                options.size = (w, h);
            }
            other => {
                return Err(format!(
                    "unknown option {other} (--appearance, --look, --size, --place, --route, --open, --autoscroll)"
                ));
            }
        }
    }
    Ok(options)
}

/// The value named `name` in a name → value table, or an error listing the names.
fn pick<T: Copy>(table: &[(&str, T)], name: &str, flag: &str) -> Result<T, String> {
    match table.iter().find(|(n, _)| *n == name) {
        Some((_, value)) => Ok(*value),
        None => {
            let names: Vec<&str> = table.iter().map(|(n, _)| *n).collect();
            Err(format!("{flag} {name}: not one of {}", names.join(", ")))
        }
    }
}

/// A page query (`?appearance=light&place=explore`) as command-line arguments.
#[cfg_attr(
    not(target_family = "wasm"),
    allow(dead_code, reason = "the web's entry point reads it")
)]
pub fn query_args(query: &str) -> Vec<String> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .flat_map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            [format!("--{name}"), value.to_string()]
        })
        .collect()
}
