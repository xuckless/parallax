//! Linux: a `.desktop` file in the person's applications folder that handles `x-scheme-handler/<scheme>`, made the
//! default with `xdg-mime`.
//!
//! Ported from tauri-apps/plugins-workspace plugins/deep-link/src/lib.rs @ e469f01 (`register`, `unregister`,
//! `is_registered`, Linux parts, and their helpers) and its template.desktop. Copyright 2019-2023 Tauri Programme within
//! The Commons Conservancy. Apache-2.0 OR MIT, used under Apache-2.0, see third_party/tauri/LICENSE-APACHE. Changed:
//! the file is named by app id and known as ours by its `Exec`, and goes with its last scheme; `dirs` for Tauri's path
//! resolver, `$APPIMAGE` read directly, the app's name given by the caller, `Error` for `std::io::Error`. Dropped: `tracing`.

use std::fs::{File, create_dir_all};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Error;

const TEMPLATE: &str = "[Desktop Entry]
Type=Application
Name={name}
Exec={qualified_exec}
Terminal=false
MimeType={mime_type}
NoDisplay=true
";

fn io(error: std::io::Error) -> Error {
    Error::failed(error)
}

fn exe() -> Result<PathBuf, Error> {
    std::env::current_exe().map_err(io)
}

/// What ends the names of the files made here, so that they are never an app's own launcher entry.
const HANDLER: &str = "-handler.desktop";

/// The name up to 0.11.1, by program: two apps whose programs share a name shared the file.
fn old_file_name() -> Result<String, Error> {
    let exe = exe()?;
    let name = exe
        .file_name()
        .ok_or_else(|| Error::Failed("the executable has no file name".into()))?;
    Ok(format!("{}{HANDLER}", name.to_string_lossy()))
}

/// The `Exec` line that starts this program with a link.
fn own_exec() -> Result<String, Error> {
    let exec =
        std::env::var_os("APPIMAGE").map_or_else(exe, |appimage| Ok(PathBuf::from(appimage)))?;
    let exec = exec.to_string_lossy();
    if exec.chars().any(char::is_control) {
        return Err(Error::Failed(
            "the executable's path has a control character".into(),
        ));
    }
    // A quoted `Exec` argument: the quoting rule's backslash, doubled by the rule for string values, and `%%` for `%`.
    let escaped: String = exec
        .chars()
        .map(|c| match c {
            '\\' => r"\\\\".to_owned(),
            '"' | '`' | '$' => format!(r"\\{c}"),
            '%' => "%%".to_owned(),
            c => c.to_string(),
        })
        .collect();
    Ok(format!("\"{escaped}\" %u"))
}

/// Whether the desktop file is one made here for this program. Its name alone doesn't say: another app's program may be
/// called the same.
fn is_ours(desktop_file: &Path) -> Result<bool, Error> {
    let exec = own_exec()?;
    Ok(load_desktop_ini(desktop_file)
        .is_ok_and(|file| file.get_from(Some("Desktop Entry"), "Exec") == Some(exec.as_str())))
}

fn applications_dir() -> Result<PathBuf, Error> {
    dirs::data_dir()
        .map(|dir| dir.join("applications"))
        .ok_or_else(|| Error::Failed("no data directory".into()))
}

pub(crate) fn register(app_id: &str, app_name: &str, scheme: &str) -> Result<(), Error> {
    let file_name = format!("{app_id}{HANDLER}");
    let qualified_exec = own_exec()?;
    let target = applications_dir()?;
    create_dir_all(&target).map_err(io)?;
    let target_file = target.join(&file_name);
    let mime_type = format!("x-scheme-handler/{scheme}");

    // A file without a [Desktop Entry] section is no handler either: fall through and rewrite it.
    let mut existing = load_desktop_ini(&target_file)
        .ok()
        .filter(|desktop_file| desktop_file.section(Some("Desktop Entry")).is_some());
    if let Some(desktop_file) = existing.as_mut() {
        if let Some(section) = desktop_file.section_mut(Some("Desktop Entry")) {
            // A new scheme joins the list; a moved executable replaces `Exec`.
            let mut change = add_list_entry(section, "MimeType", &mime_type);
            if section.get("Exec") != Some(qualified_exec.as_str()) {
                section.insert("Exec", qualified_exec);
                change = true;
            }
            if change {
                desktop_file
                    .write_to_file_policy(&target_file, ini::EscapePolicy::Nothing)
                    .map_err(io)?;
            }
        }
    } else {
        let text = TEMPLATE
            .replace(
                "{name}",
                if app_name.is_empty() {
                    &file_name
                } else {
                    app_name
                },
            )
            .replace("{qualified_exec}", &qualified_exec)
            .replace("{mime_type}", &mime_type);
        File::create(target_file)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(io)?;
    }

    update_desktop_database(&target)?;
    run_command(Command::new("xdg-mime").args(["default", &file_name, &mime_type]))?;

    // The file named by program gives the scheme up, once the new one has it; another scheme of ours stays until it is
    // registered again.
    let old = old_file_name()?;
    if old != file_name && is_ours(&target.join(&old))? {
        remove_scheme(&target, &old, &mime_type)?;
    }
    Ok(())
}

pub(crate) fn unregister(scheme: &str) -> Result<(), Error> {
    let scheme = format!("x-scheme-handler/{scheme}");
    let target = applications_dir()?;
    let files = match std::fs::read_dir(&target) {
        Ok(files) => files,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io(error)),
    };
    // The app id isn't given here: every file made here for this program lets the scheme go.
    for file in files {
        let name = file.map_err(io)?.file_name();
        if let Some(name) = name.to_str().filter(|name| name.ends_with(HANDLER))
            && is_ours(&target.join(name))?
        {
            remove_scheme(&target, name, &scheme)?;
        }
    }
    Ok(())
}

/// Takes `scheme` from our desktop file `file_name` in `target`, and the file away with its last one.
fn remove_scheme(target: &Path, file_name: &str, scheme: &str) -> Result<(), Error> {
    // Drop the defaults first so a failed cache refresh below cannot leave them behind.
    let config = dirs::config_dir().ok_or_else(|| Error::Failed("no config directory".into()))?;
    let mimeapps_path = config.join("mimeapps.list");
    match std::fs::read_to_string(&mimeapps_path) {
        Ok(mimeapps) => {
            if let Some(mimeapps) = remove_mimeapps_association(&mimeapps, scheme, file_name) {
                std::fs::write(&mimeapps_path, mimeapps).map_err(io)?;
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(io(error)),
    }

    let desktop_path = target.join(file_name);
    let mut desktop = load_desktop_ini(&desktop_path).map_err(Error::failed)?;
    let Some(section) = desktop.section_mut(Some("Desktop Entry")) else {
        return Ok(());
    };
    let changed = remove_list_entry(section, "MimeType", scheme);
    if !section.contains_key("MimeType") {
        std::fs::remove_file(&desktop_path).map_err(io)?;
    } else if changed {
        desktop
            .write_to_file_policy(&desktop_path, ini::EscapePolicy::Nothing)
            .map_err(io)?;
    }
    // Also when nothing changed: an earlier refresh may have failed.
    update_desktop_database(target)
}

pub(crate) fn is_registered(scheme: &str) -> Result<bool, Error> {
    let output = Command::new("xdg-mime")
        .args(["query", "default", &format!("x-scheme-handler/{scheme}")])
        .output()
        .map_err(io)?;
    // xdg-utils exits with 4 ("action failed") when no default handler exists.
    if output.status.code() == Some(4) {
        return Ok(false);
    }
    check_command_status("xdg-mime", output.status)?;
    // Backends may pad the name or print more lines, so only the first is compared.
    let stdout = String::from_utf8_lossy(&output.stdout);
    match stdout.lines().next().map(str::trim) {
        Some(name) if name.ends_with(HANDLER) => is_ours(&applications_dir()?.join(name)),
        _ => Ok(false),
    }
}

/// Runs the command, failing if it cannot be spawned or exits unsuccessfully.
fn run_command(command: &mut Command) -> Result<(), Error> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(io)?;
    check_command_status(&name, status)
}

/// Refreshes the desktop entry MIME cache. `update-desktop-database` is not installed on every distro and the cache is
/// only an optimisation, so a missing binary is not an error.
fn update_desktop_database(target: &Path) -> Result<(), Error> {
    match Command::new("update-desktop-database").arg(target).status() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io(error)),
        Ok(status) => check_command_status("update-desktop-database", status),
    }
}

fn check_command_status(command: &str, status: std::process::ExitStatus) -> Result<(), Error> {
    match status.success() {
        true => Ok(()),
        false => Err(Error::Failed(format!("`{command}` failed: {status}"))),
    }
}

/// Loads a desktop entry file keeping its values in desktop-file syntax, so quotes and escapes (in `Exec`) survive a
/// rewrite with [`ini::EscapePolicy::Nothing`].
fn load_desktop_ini(path: &Path) -> Result<ini::Ini, ini::Error> {
    ini::Ini::load_from_file_opt(
        path,
        #[allow(clippy::needless_update, reason = "rust-ini 0.21.3 added fields")]
        ini::ParseOption {
            enabled_quote: false,
            enabled_escape: false,
            ..Default::default()
        },
    )
}

/// Adds `item` to the front of the `;`-separated list in `key`. Returns whether it changed.
fn add_list_entry(section: &mut ini::Properties, key: &str, item: &str) -> bool {
    let value = section.get(key).unwrap_or_default();
    if value.split(';').any(|entry| entry == item) {
        return false;
    }
    let entries = std::iter::once(item)
        .chain(value.split(';').filter(|entry| !entry.is_empty()))
        .collect::<Vec<_>>()
        .join(";");
    section.insert(key, format!("{entries};"));
    true
}

/// Removes `item` from the `;`-separated list in `key`, dropping the key once it is empty. Returns whether it changed.
fn remove_list_entry(section: &mut ini::Properties, key: &str, item: &str) -> bool {
    let Some(remaining) = section
        .get(key)
        .and_then(|value| remove_from_list(value, item))
    else {
        return false;
    };
    match remaining.is_empty() {
        true => {
            section.remove(key);
        }
        false => {
            section.insert(key, remaining);
        }
    }
    true
}

/// The `;`-separated `list` without `item`, or `None` if it does not contain it.
fn remove_from_list(list: &str, item: &str) -> Option<String> {
    if !list.split(';').any(|entry| entry == item) {
        return None;
    }
    let remaining = list
        .split(';')
        .filter(|entry| !entry.is_empty() && *entry != item)
        .collect::<Vec<_>>()
        .join(";");
    Some(match remaining.is_empty() {
        true => remaining,
        false => format!("{remaining};"),
    })
}

/// Removes `desktop_file` from the `mime_type` associations of a `mimeapps.list`. Edits it line by line so the person's
/// comments and formatting survive. `None` if nothing changed.
fn remove_mimeapps_association(
    mimeapps: &str,
    mime_type: &str,
    desktop_file: &str,
) -> Option<String> {
    let mut group = "";
    let mut changed = false;
    let mut out = String::with_capacity(mimeapps.len());
    for line in mimeapps.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = name;
        } else if matches!(group, "Default Applications" | "Added Associations")
            && let Some((key, value)) = trimmed.split_once('=')
            && key.trim_end() == mime_type
            && let Some(remaining) = remove_from_list(value.trim_start(), desktop_file)
        {
            changed = true;
            if !remaining.is_empty() {
                out.push_str(&format!("{key}={remaining}"));
                if line.ends_with('\n') {
                    out.push('\n');
                }
            }
            continue;
        }
        out.push_str(line);
    }
    changed.then_some(out)
}
