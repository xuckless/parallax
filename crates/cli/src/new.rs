//! `cargo parallax new --plugin <name>`: a plugin crate in `./<name>` from templates/plugin/: a lib on the
//! `parallax` facade only, Java and Swift declared in `[package.metadata.parallax]` (plugin.rs), an example app, a
//! README with the compatibility row, licence files and a CI workflow for its own repository. docs/plugins.md.

use std::path::Path;

use crate::error::CliError;
use crate::template::{render, write};

/// The parallax line new plugins depend on: `parallax = "<line>"` (docs/compatibility.md). Move it with each line.
const LINE: &str = "0.4";

/// The Rust toolchain of that line: the workspace's rust-toolchain.toml channel (a test keeps them equal).
const TOOLCHAIN: &str = "1.100.0";

/// Output path (`{{key}}` filled like the text) → template text. To add a file: put it under templates/plugin/ and
/// add a row.
const FILES: [(&str, &str); 18] = [
    ("Cargo.toml", include_str!("../templates/plugin/Cargo.toml")),
    ("README.md", include_str!("../templates/plugin/README.md")),
    (
        "LICENSE-MIT",
        include_str!("../templates/plugin/LICENSE-MIT"),
    ),
    // Parallax's own Apache-2.0 text, which cargo-parallax ships.
    ("LICENSE-APACHE", include_str!("../LICENSE")),
    (
        "rust-toolchain.toml",
        include_str!("../templates/plugin/rust-toolchain.toml"),
    ),
    (".gitignore", include_str!("../templates/plugin/gitignore")),
    (
        ".github/workflows/ci.yml",
        include_str!("../templates/plugin/github/workflows/ci.yml"),
    ),
    ("src/lib.rs", include_str!("../templates/plugin/src/lib.rs")),
    (
        "src/android.rs",
        include_str!("../templates/plugin/src/android.rs"),
    ),
    ("src/ios.rs", include_str!("../templates/plugin/src/ios.rs")),
    (
        "android/java/{{java_dir}}/{{class}}.java",
        include_str!("../templates/plugin/android/java/Greeting.java"),
    ),
    (
        "android/application.xml",
        include_str!("../templates/plugin/android/application.xml"),
    ),
    (
        "android/proguard-rules.pro",
        include_str!("../templates/plugin/android/proguard-rules.pro"),
    ),
    (
        "ios/{{class}}.swift",
        include_str!("../templates/plugin/ios/Greeting.swift"),
    ),
    (
        "example/Cargo.toml",
        include_str!("../templates/plugin/example/Cargo.toml"),
    ),
    (
        "example/parallax.toml",
        include_str!("../templates/plugin/example/parallax.toml"),
    ),
    (
        "example/src/lib.rs",
        include_str!("../templates/plugin/example/src/lib.rs"),
    ),
    (
        "example/src/main.rs",
        include_str!("../templates/plugin/example/src/main.rs"),
    ),
];

/// `new --plugin <name>` (cargo passes a leading `parallax`); `None` when the arguments are no `new` command.
pub fn parse(args: &[String]) -> Option<Result<&str, CliError>> {
    let args = match args.first().map(String::as_str) {
        Some("parallax") => &args[1..],
        _ => args,
    };
    match args {
        [new, rest @ ..] if new == "new" => Some(match rest {
            [flag, name] if flag == "--plugin" => Ok(name.as_str()),
            _ => Err(CliError::Usage(
                "new takes --plugin <name> (apps: copy examples/hello)".into(),
            )),
        }),
        _ => None,
    }
}

/// `{{key}}` values from the plugin's name, which must be a crate name that does not take Parallax's own prefix
/// (docs/plugins.md: neutral names).
fn vars(name: &str) -> Result<Vec<(&'static str, String)>, CliError> {
    let refuse = |reason| {
        Err(CliError::PluginName {
            name: name.to_string(),
            reason,
        })
    };
    let starts_with_letter = name.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    if !starts_with_letter
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return refuse("use lower-case letters, digits, - and _, starting with a letter");
    }
    if name.starts_with("parallax") {
        return refuse("parallax-* names are the project's own crates; pick a neutral name");
    }
    let crate_name = name.replace('-', "_");
    let class: String = name
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| part[..1].to_ascii_uppercase() + &part[1..])
        .collect();
    let java_package = format!("com.example.{crate_name}");
    Ok(vec![
        ("name", name.to_string()),
        ("crate", crate_name),
        ("class", class),
        ("java_dir", java_package.replace('.', "/")),
        ("java_package", java_package),
        // Apple bundle ids take no `_`.
        ("bundle", name.replace(['-', '_'], "")),
        ("line", LINE.to_string()),
        ("toolchain", TOOLCHAIN.to_string()),
    ])
}

/// The plugin's files: (path, text).
fn files(name: &str) -> Result<Vec<(String, String)>, CliError> {
    let vars = vars(name)?;
    Ok(FILES
        .iter()
        .map(|(path, text)| (render(path, &vars), render(text, &vars)))
        .collect())
}

/// Writes the plugin into `dir/<name>`, which must not exist yet.
pub fn plugin(dir: &Path, name: &str) -> Result<(), CliError> {
    let files = files(name)?;
    let root = dir.join(name);
    if root.exists() {
        return Err(CliError::DirExists(root));
    }
    for (path, text) in &files {
        write(&root.join(path), text.as_bytes())?;
    }
    println!(
        "cargo parallax: plugin {name} in {}. Next: cd {name}/example && cargo parallax run",
        root.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[test]
    fn parse_table() {
        // (row name, argv after the binary, expected: None (not `new`), Ok(name) or the error variant)
        type Case<'a> = (&'a str, &'a [&'a str], Option<Result<&'a str, &'a str>>);
        let cases: [Case; 6] = [
            (
                "as cargo subcommand",
                &["parallax", "new", "--plugin", "maps"],
                Some(Ok("maps")),
            ),
            ("as binary", &["new", "--plugin", "maps"], Some(Ok("maps"))),
            ("no name", &["new", "--plugin"], Some(Err("Usage"))),
            ("an app", &["new", "hello"], Some(Err("Usage"))),
            ("another command", &["run", "android"], None),
            ("nothing", &[], None),
        ];
        for (name, args, want) in cases {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let got = parse(&args).map(|r| r.map_err(|e| e.variant()));
            assert_eq!(got, want.map(|r| r.map_err(String::from)), "{name}");
        }
    }

    #[test]
    fn vars_table() {
        // (row name, plugin name, expected (crate, class, java_dir, bundle) or the error variant)
        type Case<'a> = (&'a str, &'a str, Result<[&'a str; 4], &'a str>);
        let cases: [Case; 6] = [
            (
                "one word",
                "maps",
                Ok(["maps", "Maps", "com/example/maps", "maps"]),
            ),
            (
                "dashes and underscores",
                "native-ui_kit",
                Ok([
                    "native_ui_kit",
                    "NativeUiKit",
                    "com/example/native_ui_kit",
                    "nativeuikit",
                ]),
            ),
            ("Parallax's prefix", "parallax-maps", Err("PluginName")),
            ("upper case", "Maps", Err("PluginName")),
            ("leading digit", "2d", Err("PluginName")),
            ("empty", "", Err("PluginName")),
        ];
        for (row, name, want) in cases {
            let got = vars(name)
                .map(|vars| {
                    ["crate", "class", "java_dir", "bundle"].map(|key| {
                        vars.iter()
                            .find(|(k, _)| *k == key)
                            .map(|(_, v)| v.clone())
                            .unwrap_or_default()
                    })
                })
                .map_err(|e| e.variant());
            let want = want.map(|w| w.map(String::from)).map_err(String::from);
            assert_eq!(got, want, "{row}");
        }
    }

    /// Every file is filled, the manifest's native code parses as plugin metadata, and the toolchain is the workspace's.
    #[test]
    fn plugin_files_are_filled() {
        let files = files("native-ui").expect("a good name");
        for (path, text) in &files {
            assert!(!path.contains("{{"), "{path}");
            // GitHub's `${{ … }}` expressions are the workflow's own.
            let ours = text.replace("${{", "");
            assert!(!ours.contains("{{"), "{path} keeps a placeholder");
        }
        let text = |path: &str| {
            files
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, t)| t.as_str())
                .unwrap_or_default()
        };
        assert!(
            text("android/java/com/example/native_ui/NativeUi.java")
                .contains("public final class NativeUi")
        );
        assert!(text("ios/NativeUi.swift").contains("@_cdecl(\"native_ui_greeting\")"));
        let manifest: toml::Table = toml::from_str(text("Cargo.toml")).expect("Cargo.toml is TOML");
        let metadata = serde_json::to_value(&manifest["package"]["metadata"]).expect("JSON");
        let declared =
            crate::plugin::Declared::deserialize(&metadata["parallax"]).expect("plugin metadata");
        assert!(declared.android.is_some() && declared.ios.is_some());
        assert_eq!(
            manifest["dependencies"].as_table().map(|t| t.len()),
            Some(1),
            "parallax only"
        );
        let toolchain = include_str!("../../../rust-toolchain.toml");
        assert!(
            toolchain.contains(&format!("channel = \"{TOOLCHAIN}\"")),
            "TOOLCHAIN is the workspace's"
        );
        let _: toml::Table =
            toml::from_str(text("example/Cargo.toml")).expect("example Cargo.toml is TOML");
    }
}
