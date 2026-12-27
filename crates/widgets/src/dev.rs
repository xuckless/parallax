//! What `cargo parallax dev` and the dev overlay change in the running app (docs/cli-dev.md): theme tokens, pictures and
//! the notice of a file that does not parse. Debug builds only; the app's own values are kept beside what lies over them.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, Bounds, Global, Image, ImageFormat, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderImage, StatefulInteractiveElement as _, Styled as _, Window,
    WindowId, div, px, rgb,
};

use crate::theme_file::{ThemeFile, ThemeToken, TokenValue};
use crate::{Error, Theme};

/// The changes, made once a first one comes. A GPUI global because they reach the app from outside any view: the CLI's
/// messages, the overlay on whichever window.
#[derive(Default)]
struct DevChanges {
    /// The theme as the app set it last.
    app_theme: Option<Theme>,
    /// The theme file saved last that parses.
    theme_file: ThemeFile,
    /// The overlay's edits, over the file.
    edits: Vec<(&'static ThemeToken, TokenValue)>,
    /// Asset path → the picture saved last that decodes.
    pictures: HashMap<String, Arc<RenderImage>>,
    /// File → what is wrong with it now.
    problems: BTreeMap<String, String>,
}

impl Global for DevChanges {}

/// Notes `theme` as the app's own and lays the changes over it (called by `Theme::set`).
pub(crate) fn over_theme(theme: &mut Theme, cx: &mut App) {
    if cx.has_global::<DevChanges>() {
        let changes = cx.global_mut::<DevChanges>();
        changes.app_theme = Some(theme.clone());
        theme.apply_file(&changes.theme_file);
        for (token, value) in &changes.edits {
            token.write(theme, *value);
        }
    }
}

/// Changes what lies over the app's theme and shows it.
fn change_theme(cx: &mut App, change: impl FnOnce(&mut DevChanges)) {
    let shown = Theme::try_global(cx).ok().cloned();
    let changes = cx.default_global::<DevChanges>();
    // Before the first change the theme that shows is the app's.
    let app_theme = changes.app_theme.take().or(shown);
    change(changes);
    if let Some(theme) = app_theme {
        theme.set(cx);
    }
}

/// Shows `text`, a theme file's, over the app's theme in place of the one before.
pub fn set_theme_file(text: &str, cx: &mut App) -> Result<(), Error> {
    let file = ThemeFile::parse(text)?;
    change_theme(cx, |changes| changes.theme_file = file);
    Ok(())
}

/// Shows `token` at `value` over the app's theme and its file.
pub fn edit_token(token: &'static ThemeToken, value: TokenValue, cx: &mut App) {
    change_theme(cx, |changes| {
        changes
            .edits
            .retain(|(edited, _)| !std::ptr::eq(*edited, token));
        changes.edits.push((token, value));
    });
}

/// Takes back the edit of `token`, or every one.
pub fn undo_edits(token: Option<&'static ThemeToken>, cx: &mut App) {
    change_theme(cx, |changes| {
        changes
            .edits
            .retain(|(edited, _)| token.is_some_and(|token| !std::ptr::eq(*edited, token)));
    });
}

/// The tokens edited now, in the order of their edits.
pub fn edited_tokens(cx: &App) -> &[(&'static ThemeToken, TokenValue)] {
    cx.try_global::<DevChanges>()
        .map_or(&[], |changes| &changes.edits)
}

/// Shows `strings` (language → key → text) in place of the app's own, through
/// [`ReloadedStrings`](crate::i18n::ReloadedStrings).
pub fn set_strings(strings: BTreeMap<String, BTreeMap<String, String>>, cx: &mut App) {
    crate::i18n::set_reloaded(strings, cx);
}

/// Shows `bytes` wherever the app draws its asset `path` with `parallax::asset_image`. Bytes that do not decode change
/// nothing and say why.
pub fn set_picture(path: &str, bytes: Vec<u8>, cx: &mut App) -> Result<(), String> {
    let picture = Image::from_bytes(image_format(path), bytes)
        .to_image_data(cx.svg_renderer())
        .map_err(|error| format!("{error:#}"))?;
    cx.default_global::<DevChanges>()
        .pictures
        .insert(path.to_owned(), picture);
    cx.refresh_windows();
    Ok(())
}

/// The picture saved last as the asset `path`, if one was since the app started.
pub fn picture(path: &str, cx: &App) -> Option<Arc<RenderImage>> {
    cx.try_global::<DevChanges>()?.pictures.get(path).cloned()
}

/// A picture file's format by its name's end; the decoder finds most others by their bytes.
fn image_format(path: &str) -> ImageFormat {
    let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
    let kind = match ending.to_ascii_lowercase().as_str() {
        "svg" => "svg+xml".to_owned(),
        "jpg" => "jpeg".to_owned(),
        other => other.to_owned(),
    };
    ImageFormat::from_mime_type(&format!("image/{kind}")).unwrap_or(ImageFormat::PNG)
}

/// Shows in every window what is wrong with `file`; `None` once it is right again.
pub fn set_problem(file: &str, problem: Option<String>, cx: &mut App) {
    if problem.is_none() && !cx.has_global::<DevChanges>() {
        return;
    }
    let problems = &mut cx.default_global::<DevChanges>().problems;
    let before = problems.get(file).cloned();
    if before == problem {
        return;
    }
    match problem {
        Some(problem) => problems.insert(file.to_owned(), problem),
        None => problems.remove(file),
    };
    cx.refresh_windows();
}

/// A frame the overlay draws a bar for.
#[derive(Clone, Copy, Debug)]
pub struct FrameBar {
    /// How long the app worked on it.
    pub took: Duration,
    /// How many refreshes of the display it came too late for.
    pub missed: u64,
}

/// The last frames of a window, oldest first, and the time its display gives each; `None`: it does not tell.
pub type FrameBars = (Vec<FrameBar>, Option<Duration>);

/// A node of the semantics tree, as the overlay lists it.
#[derive(Clone, Debug)]
pub struct SemanticsRow {
    /// How many nodes it is in.
    pub depth: usize,
    /// Its role, name and state.
    pub text: String,
    /// Its box in the window.
    pub bounds: Option<Bounds<Pixels>>,
}

/// What the overlay shows and `cargo parallax inspect` reads too, by the same functions; parallax-inspect sets it where the
/// app has its feature.
#[derive(Clone, Copy)]
pub struct Reads {
    /// The last frames of a window, at most this many.
    pub frames: fn(WindowId, usize, &App) -> FrameBars,
    /// A window's semantics tree in reading order, or why there is none.
    pub semantics: fn(&Window, &App) -> Result<Vec<SemanticsRow>, String>,
}

impl Global for Reads {}

/// The notice along a window's bottom edge while a saved file does not parse (drawn by [`crate::Root`]).
pub(crate) fn notice(cx: &App) -> Option<impl IntoElement + use<>> {
    let problems = &cx.try_global::<DevChanges>()?.problems;
    (!problems.is_empty()).then(|| {
        // Flutter's error widget's red under white, whatever the theme is: the theme may be what broke.
        div()
            .id("dev-notice")
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .max_h(gpui::relative(0.5))
            .overflow_y_scroll()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .bg(rgb(0x900000))
            .text_color(rgb(0xffffff))
            .text_size(px(13.))
            .children(problems.iter().map(|(file, problem)| {
                div()
                    .child(format!("{file}: the last good version still shows"))
                    .children(problem.lines().map(|line| div().child(line.to_owned())))
            }))
    })
}
