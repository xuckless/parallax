//! The demo's launch options (docs/examples-widgets.md): `--look <name>` and `--appearance <light|dark>`, so Gate 10's
//! checks (docs/looks-checks.md) open it in a given theme, and `--page <name>` for one catalogue page
//! (catalogue.rs) in place of the tabs, or `--speed <rows>` for the speed screen (speed.rs, docs/speed.md). Desktop and iOS read the command line
//! (`xcrun simctl launch … --look neutral`); the web reads the page's query (`?look=neutral&appearance=dark&page=toggles`,
//! the same names); Android reads the Activity's `look` and `appearance` intent extras (`am start --es look neutral`),
//! not `page`: the catalogue is measured on Linux.

use parallax::platform::behaviour::Behaviour;
use parallax::widgets::{Appearance, Theme};

/// The looks and their `--look` names: parallax-looks' table (to add a look, add a row there).
pub use parallax_looks::LOOKS;

/// `--appearance` names. To add one: a row.
pub const APPEARANCES: [(&str, Appearance); 2] =
    [("light", Appearance::Light), ("dark", Appearance::Dark)];

/// What the demo opens in: a `LOOKS` row, an appearance, and a catalogue page (a `catalogue::PAGES` row) or the tabs;
/// or the speed screen's list of `speed` rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub look: usize,
    pub appearance: Appearance,
    pub page: Option<usize>,
    pub speed: Option<usize>,
}

impl Options {
    /// The look's theme in `appearance` (the theme switch keeps the look and changes the appearance).
    pub fn theme(&self, appearance: Appearance, behaviour: &Behaviour) -> Theme {
        LOOKS[self.look].1.theme(appearance, behaviour)
    }
}

/// The options in `args` (the program name left out): pairs of `--look <name>` and `--appearance <name>`, either
/// absent for the first row of its table. Anything else is an error naming what is accepted.
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Options, String> {
    let mut options = Options {
        look: 0,
        appearance: APPEARANCES[0].1,
        page: None,
        speed: None,
    };
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("{} needs a value", pair[0].as_ref()));
        };
        match flag.as_ref() {
            "--look" => options.look = row(&LOOKS, value.as_ref(), "--look")?,
            "--appearance" => {
                options.appearance =
                    APPEARANCES[row(&APPEARANCES, value.as_ref(), "--appearance")?].1
            }
            "--page" => {
                let pages = crate::catalogue::PAGES.map(|p| (p.name, ()));
                options.page = Some(row(&pages, value.as_ref(), "--page")?);
            }
            "--speed" => {
                let rows = value.as_ref();
                options.speed = Some(
                    rows.parse()
                        .map_err(|_| format!("--speed {rows}: not a row count"))?,
                );
            }
            other => {
                return Err(format!(
                    "unknown option {other} (--look, --appearance, --page, --speed)"
                ));
            }
        }
    }
    Ok(options)
}

/// The index of `name` in a name → value table, or an error listing the names.
fn row<T>(table: &[(&str, T)], name: &str, flag: &str) -> Result<usize, String> {
    table.iter().position(|(n, _)| *n == name).ok_or_else(|| {
        let names: Vec<&str> = table.iter().map(|(n, _)| *n).collect();
        format!("{flag} {name}: not one of {}", names.join(", "))
    })
}

/// A page query (`?look=neutral&appearance=dark`) as command-line arguments.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A row's outcome: the look's name and the appearance, or how the error starts.
    type Want = Result<(&'static str, Appearance), &'static str>;

    /// (name, arguments, outcome). To extend: a row.
    const ROWS: [(&str, &[&str], Want); 9] = [
        (
            "a page",
            &["--page", "toggles"],
            Ok(("neutral", Appearance::Light)),
        ),
        (
            "an unknown page",
            &["--page", "gizmos"],
            Err("--page gizmos: not one of buttons"),
        ),
        ("defaults", &[], Ok(("neutral", Appearance::Light))),
        (
            "dark",
            &["--appearance", "dark"],
            Ok(("neutral", Appearance::Dark)),
        ),
        (
            "both, any order",
            &["--appearance", "dark", "--look", "neutral"],
            Ok(("neutral", Appearance::Dark)),
        ),
        (
            "an unknown look",
            &["--look", "glossy"],
            Err(
                "--look glossy: not one of neutral, matter, liquid27, laptop-liquid27, doors11, donux",
            ),
        ),
        (
            "an unknown appearance",
            &["--appearance", "dim"],
            Err("--appearance dim: not one of light, dark"),
        ),
        (
            "a flag without its value",
            &["--look"],
            Err("--look needs a value"),
        ),
        (
            "an unknown flag",
            &["--theme", "dark"],
            Err("unknown option --theme"),
        ),
    ];

    #[test]
    fn option_rows() {
        for (name, args, want) in ROWS {
            let got = parse(args).map(|o| (LOOKS[o.look].0, o.appearance));
            let same = match (&got, &want) {
                (Ok(got), Ok(want)) => got == want,
                (Err(got), Err(want)) => got.starts_with(want),
                _ => false,
            };
            assert!(same, "{name}: {got:?}, expected {want:?}");
        }
    }

    #[test]
    fn query_rows() {
        let rows: [(&str, &[&str]); 4] = [
            ("", &[]),
            ("?page=toggles", &["--page", "toggles"]),
            (
                "?look=neutral&appearance=dark",
                &["--look", "neutral", "--appearance", "dark"],
            ),
            ("?appearance", &["--appearance", ""]),
        ];
        for (query, want) in rows {
            assert_eq!(query_args(query), want, "{query}");
        }
    }
}
