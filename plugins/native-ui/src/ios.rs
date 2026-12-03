//! iOS: the plugin's Swift, Objective-C and Objective-C++ (ios/, `[package.metadata.parallax.ios]`), linked into
//! the app by cargo-parallax. Rust calls their presenters with GPUI's `UIView` and the presentation's token; each
//! answers once through one of the `parallax_native_ui_answer_*` functions here (ios/ParallaxNativeUI.h), on the
//! main thread GPUI runs on.

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;

use parallax::gpui::{Bounds, Hsla, Pixels, Point, Rgba, Window};
use parallax::widgets::jiff::civil::DateTime;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::alert::{ActionSheet, ButtonRole};
use crate::date::{DateMode, DatePick};
use crate::files::{FileSource, ImageKinds, ImagePick, PickedFile};
use crate::menu::{MenuItemId, NativeMenuItem, rn_menu_actions};
use crate::pending::{self, Answer, Outcome, Token};
use crate::{ColourPick, Error, Share, ShareOutcome};

/// UIKit's `CGRect` (four `CGFloat`s, doubles on 64-bit iOS): where a popover points.
#[repr(C)]
#[derive(Clone, Copy)]
struct CgRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// A popover's anchor; an empty rectangle centres it with no arrow (ParallaxPresent.m).
fn anchor(bounds: Option<Bounds<Pixels>>) -> CgRect {
    let bounds = bounds.unwrap_or_default();
    CgRect {
        x: f64::from(f32::from(bounds.origin.x)),
        y: f64::from(f32::from(bounds.origin.y)),
        width: f64::from(f32::from(bounds.size.width)),
        height: f64::from(f32::from(bounds.size.height)),
    }
}

/// A civil date-time for ios/RNDateTimePicker.m, read in the person's calendar and time zone.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Civil {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
}

impl From<DateTime> for Civil {
    fn from(at: DateTime) -> Self {
        Self {
            year: at.year().into(),
            month: at.month().into(),
            day: at.day().into(),
            hour: at.hour().into(),
            minute: at.minute().into(),
            second: at.second().into(),
        }
    }
}

unsafe extern "C" {
    // ios/ParallaxMenu.swift
    fn parallax_native_ui_popup_menu(
        token: u64,
        view: *mut c_void,
        x: f64,
        y: f64,
        json: *const c_char,
    );
    // ios/RCTActionSheetManager.mm
    fn parallax_native_ui_action_sheet(
        token: u64,
        view: *mut c_void,
        title: *const c_char,
        message: *const c_char,
        labels: *const *const c_char,
        roles: *const u8,
        count: usize,
        anchor: CgRect,
    ) -> bool;
    fn parallax_native_ui_share(
        token: u64,
        view: *mut c_void,
        message: *const c_char,
        url: *const c_char,
        files: *const *const c_char,
        count: usize,
        anchor: CgRect,
    ) -> bool;
    // ios/RNDateTimePicker.m
    fn parallax_native_ui_pick_date(
        token: u64,
        view: *mut c_void,
        mode: u8,
        initial: Civil,
        has_min: bool,
        min: Civil,
        has_max: bool,
        max: Civil,
        minute_interval: i64,
        anchor: CgRect,
    ) -> bool;
    // ios/ImagePickerManager.mm
    fn parallax_native_ui_pick_images(
        token: u64,
        view: *mut c_void,
        kind: u8,
        limit: i64,
        anchor: CgRect,
    ) -> bool;
    // ios/ParallaxColourPicker.m
    fn parallax_native_ui_pick_colour(
        token: u64,
        view: *mut c_void,
        red: f64,
        green: f64,
        blue: f64,
        alpha: f64,
        supports_alpha: bool,
        anchor: CgRect,
    ) -> bool;
}

/// GPUI's `UIView` for `window`: what every presentation hangs off.
fn ui_view(window: &Window) -> Result<*mut c_void, Error> {
    let handle = HasWindowHandle::window_handle(window).map_err(|e| Error::Os(e.to_string()))?;
    match handle.as_raw() {
        RawWindowHandle::UiKit(handle) => Ok(handle.ui_view.as_ptr()),
        _ => Err(Error::NoWindow),
    }
}

fn c_string(text: &str) -> Result<CString, Error> {
    CString::new(text).map_err(|e| Error::Os(e.to_string()))
}

fn optional(text: Option<&str>) -> Result<Option<CString>, Error> {
    text.map(c_string).transpose()
}

fn ptr(text: &Option<CString>) -> *const c_char {
    text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr())
}

/// A presenter's "no window to present in".
fn shown(presented: bool) -> Result<(), Error> {
    match presented {
        true => Ok(()),
        false => Err(Error::NoWindow),
    }
}

/// `popup_menu`'s native arm: UIEditMenuInteraction at `position` (ParallaxMenu.swift).
pub(crate) fn popup_menu(
    token: Token,
    window: &Window,
    position: Point<Pixels>,
    items: &[NativeMenuItem],
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let json = c_string(&rn_menu_actions(items).to_string())?;
    // SAFETY: `view` is GPUI's live UIView (its window is borrowed); `json` is NUL-terminated and Swift copies it
    // before returning; main thread.
    unsafe {
        parallax_native_ui_popup_menu(
            token.raw(),
            view,
            f64::from(f32::from(position.x)),
            f64::from(f32::from(position.y)),
            json.as_ptr(),
        )
    };
    Ok(())
}

/// Button role → `ParallaxButtonRole` in RCTActionSheetManager.mm, which takes the first cancel as React Native's
/// `cancelButtonIndex` and every destructive one into `destructiveButtonIndices`.
fn role_byte(role: ButtonRole) -> u8 {
    match role {
        ButtonRole::Default => 0,
        ButtonRole::Cancel => 1,
        ButtonRole::Destructive => 2,
    }
}

/// `action_sheet`'s native arm: UIAlertController's action sheet (RCTActionSheetManager.mm).
pub(crate) fn action_sheet(
    token: Token,
    window: &Window,
    sheet: &ActionSheet,
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let title = optional(sheet.title.as_deref())?;
    let message = optional(sheet.message.as_deref())?;
    let labels = sheet
        .actions
        .iter()
        .map(|action| c_string(&action.label))
        .collect::<Result<Vec<_>, _>>()?;
    let label_ptrs: Vec<*const c_char> = labels.iter().map(|label| label.as_ptr()).collect();
    let roles: Vec<u8> = sheet.actions.iter().map(|a| role_byte(a.role)).collect();
    // SAFETY: every pointer lives until the call returns and Objective-C copies the strings; `count` is both
    // arrays' length; `view` is GPUI's live UIView; main thread.
    shown(unsafe {
        parallax_native_ui_action_sheet(
            token.raw(),
            view,
            ptr(&title),
            ptr(&message),
            label_ptrs.as_ptr(),
            roles.as_ptr(),
            roles.len(),
            anchor(Some(sheet.anchor)),
        )
    })
}

/// `share`'s native arm: UIActivityViewController (RCTActionSheetManager.mm).
pub(crate) fn share(token: Token, window: &Window, share: &Share) -> Result<(), Error> {
    let view = ui_view(window)?;
    let message = optional(share.text.as_deref())?;
    let url = optional(share.url.as_deref())?;
    let files = share
        .files
        .iter()
        .map(|path| c_string(&path.to_string_lossy()))
        .collect::<Result<Vec<_>, _>>()?;
    let file_ptrs: Vec<*const c_char> = files.iter().map(|file| file.as_ptr()).collect();
    // SAFETY: as `action_sheet`.
    shown(unsafe {
        parallax_native_ui_share(
            token.raw(),
            view,
            ptr(&message),
            ptr(&url),
            file_ptrs.as_ptr(),
            file_ptrs.len(),
            anchor(share.anchor),
        )
    })
}

/// `DateMode` → the row of `ParallaxDateModes` in RNDateTimePicker.m.
fn mode_byte(mode: DateMode) -> u8 {
    match mode {
        DateMode::Date => 0,
        DateMode::Time => 1,
        DateMode::DateTime => 2,
    }
}

/// `pick_date`'s native arm: UIDatePicker in a sheet, or a popover on an iPad (RNDateTimePicker.m).
pub(crate) fn pick_date(token: Token, window: &Window, pick: &DatePick) -> Result<(), Error> {
    let view = ui_view(window)?;
    // SAFETY: plain values only; `view` is GPUI's live UIView; main thread.
    shown(unsafe {
        parallax_native_ui_pick_date(
            token.raw(),
            view,
            mode_byte(pick.mode),
            pick.initial.into(),
            pick.min.is_some(),
            pick.min.map(Civil::from).unwrap_or_default(),
            pick.max.is_some(),
            pick.max.map(Civil::from).unwrap_or_default(),
            pick.minute_interval.into(),
            anchor(pick.anchor),
        )
    })
}

/// `ImageKinds` → the row of `ParallaxMediaTypes` in ImagePickerManager.mm (react-native-image-picker's
/// `mediaType`: photo, video, mixed).
fn kind_byte(kinds: ImageKinds) -> u8 {
    match kinds {
        ImageKinds::Images => 0,
        ImageKinds::Videos => 1,
        ImageKinds::Both => 2,
    }
}

/// `pick_images`'s native arm: PHPickerViewController (ImagePickerManager.mm). PHPicker's limit 0 is "no limit".
pub(crate) fn pick_images(token: Token, window: &Window, pick: ImagePick) -> Result<(), Error> {
    let view = ui_view(window)?;
    let limit = pick
        .limit
        .map_or(0, |limit| i64::try_from(limit.max(1)).unwrap_or(i64::MAX));
    // SAFETY: plain values only; `view` is GPUI's live UIView; main thread.
    shown(unsafe {
        parallax_native_ui_pick_images(
            token.raw(),
            view,
            kind_byte(pick.kinds),
            limit,
            anchor(None),
        )
    })
}

/// `pick_colour`'s native arm: UIColorPickerViewController (ParallaxColourPicker.m).
pub(crate) fn pick_colour(token: Token, window: &Window, pick: ColourPick) -> Result<(), Error> {
    let view = ui_view(window)?;
    let rgba = Rgba::from(pick.initial);
    // SAFETY: plain values only; `view` is GPUI's live UIView; main thread.
    shown(unsafe {
        parallax_native_ui_pick_colour(
            token.raw(),
            view,
            rgba.r.into(),
            rgba.g.into(),
            rgba.b.into(),
            rgba.a.into(),
            pick.alpha,
            anchor(None),
        )
    })
}

/// A C string from Objective-C or Swift as text; `None` for null.
fn text(ptr: *const c_char) -> Option<String> {
    match ptr.is_null() {
        true => None,
        // SAFETY: non-null pointers from ios/ are NUL-terminated and live for the call.
        false => Some(
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned(),
        ),
    }
}

/// An action sheet's chosen index; -1 when it was dismissed.
#[unsafe(no_mangle)]
extern "C" fn parallax_native_ui_answer_index(token: u64, index: i64) {
    let outcome = match usize::try_from(index) {
        Ok(index) => Outcome::Done(Answer::Index(index)),
        Err(_) => Outcome::Cancelled,
    };
    pending::finish(Token::from_raw(token), outcome);
}

/// A popup menu's chosen action id; null when it was dismissed.
#[unsafe(no_mangle)]
extern "C" fn parallax_native_ui_answer_menu(token: u64, id: *const c_char) {
    let outcome = match text(id) {
        Some(id) => Outcome::Done(Answer::MenuItem(MenuItemId::from(id))),
        None => Outcome::Cancelled,
    };
    pending::finish(Token::from_raw(token), outcome);
}

/// The share sheet's end: completed with the activity type, or closed without sharing.
#[unsafe(no_mangle)]
extern "C" fn parallax_native_ui_answer_shared(
    token: u64,
    completed: bool,
    activity: *const c_char,
) {
    let outcome = match completed {
        true => ShareOutcome::Shared {
            target: text(activity).map(Into::into),
        },
        false => ShareOutcome::Dismissed,
    };
    pending::finish(
        Token::from_raw(token),
        Outcome::Done(Answer::Share(outcome)),
    );
}

/// The date picker's answer, in the person's calendar; `picked` false when it was cancelled.
#[unsafe(no_mangle)]
extern "C" fn parallax_native_ui_answer_date(
    token: u64,
    picked: bool,
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) {
    let at = Civil {
        year,
        month,
        day,
        hour,
        minute,
        second,
    };
    let outcome = match picked {
        false => Outcome::Cancelled,
        true => match civil(at) {
            Some(at) => Outcome::Done(Answer::Date(at)),
            None => Outcome::Failed(Error::Os(format!(
                "the picker answered no valid date: {year}-{month}-{day} {hour}:{minute}:{second}"
            ))),
        },
    };
    pending::finish(Token::from_raw(token), outcome);
}

fn civil(at: Civil) -> Option<DateTime> {
    DateTime::new(
        at.year.try_into().ok()?,
        at.month.try_into().ok()?,
        at.day.try_into().ok()?,
        at.hour.try_into().ok()?,
        at.minute.try_into().ok()?,
        at.second.try_into().ok()?,
        0,
    )
    .ok()
}

/// The photo picker's copies (paths under tmp, names, MIME types or null); none when it was dismissed.
#[unsafe(no_mangle)]
extern "C" fn parallax_native_ui_answer_files(
    token: u64,
    count: usize,
    paths: *const *const c_char,
    names: *const *const c_char,
    mimes: *const *const c_char,
) {
    let files = (0..count)
        .filter_map(|i| {
            // SAFETY: Objective-C passes three arrays of `count` entries that live for the call (none when 0).
            let (path, name, mime) = unsafe { (*paths.add(i), *names.add(i), *mimes.add(i)) };
            Some(PickedFile {
                name: text(name).unwrap_or_default(),
                mime: text(mime),
                source: FileSource::Path(PathBuf::from(text(path)?)),
            })
        })
        .collect();
    pending::finish(Token::from_raw(token), Outcome::Done(Answer::Files(files)));
}

/// The colour picker's colour (sRGB components, clamped to 0…1).
#[unsafe(no_mangle)]
extern "C" fn parallax_native_ui_answer_colour(
    token: u64,
    picked: bool,
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
) {
    let channel = |value: f64| value.clamp(0., 1.) as f32;
    let outcome = match picked {
        true => Outcome::Done(Answer::Colour(Hsla::from(Rgba {
            r: channel(red),
            g: channel(green),
            b: channel(blue),
            a: channel(alpha),
        }))),
        false => Outcome::Cancelled,
    };
    pending::finish(Token::from_raw(token), outcome);
}

/// A presentation that failed after it began.
#[unsafe(no_mangle)]
extern "C" fn parallax_native_ui_answer_failed(token: u64, reason: *const c_char) {
    let reason = text(reason).unwrap_or_default();
    pending::finish(Token::from_raw(token), Outcome::Failed(Error::Os(reason)));
}
