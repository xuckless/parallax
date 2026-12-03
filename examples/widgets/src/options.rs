//! The demo's launch options (docs/examples-widgets.md): `--look <name>` and `--appearance <light|dark>`, so Gate 10's
//! checks (docs/presets-checks.md) open it in a given theme. Desktop and iOS read the command line
//! (`xcrun simctl launch … --look neutral`); the web reads the page's query (`?look=neutral&appearance=dark`, the
//! same names); Android starts with the defaults and the checks flip the "Dark theme" switch.

use parallax::platform::behaviour::Behaviour;
use parallax::widgets::{Appearance, Theme};

/// How a look builds its theme for an appearance and the target's behaviour row.
type BuildTheme = fn(Appearance, &Behaviour) -> Theme;

/// A look: its `--look` name and the theme it builds. parallax-presets' looks join in Wave 23. To add a look: a row.
pub const LOOKS: [(&str, BuildTheme); 1] = [("neutral", Theme::neutral)];

/// `--appearance` names. To add one: a row.
pub const APPEARANCES: [(&str, Appearance); 2] =
    [("light", Appearance::Light), ("dark", Appearance::Dark)];

/// What the demo opens in: a `LOOKS` row and an appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub look: usize,
    pub appearance: Appearance,
}

impl Options {
    /// The look's theme in `appearance` (the theme switch keeps the look and changes the appearance).
    pub fn theme(&self, appearance: Appearance, behaviour: &Behaviour) -> Theme {
        (LOOKS[self.look].1)(appearance, behaviour)
    }
}

/// The options in `args` (the program name left out): pairs of `--look <name>` and `--appearance <name>`, either
/// absent for the first row of its table. Anything else is an error naming what is accepted.
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Options, String> {
    let mut options = Options {
        look: 0,
        appearance: APPEARANCES[0].1,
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
            other => return Err(format!("unknown option {other} (--look, --appearance)")),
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
    const ROWS: [(&str, &[&str], Want); 7] = [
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
            Err("--look glossy: not one of neutral"),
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
        let rows: [(&str, &[&str]); 3] = [
            ("", &[]),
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
