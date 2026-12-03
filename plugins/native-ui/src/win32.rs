// Ported from:
// - longbridge/gpui-kit crates/component/src/native_menu/windows.rs (`show`, `run_menu`, `build_menu`, `hwnd_ptr`)
//   @ 57db94a3eaa74709237dfb37c61e764759b1906e. Copyright GPUI Kit authors. Apache-2.0, see
//   third_party/gpui-kit/LICENSE.
// - tauri-apps/muda src/platform_impl/windows/mod.rs (`init_for_hwnd`, `attach_item`, `menu_subclass_proc`: the menu
//   bar on the window, `WM_COMMAND` through `SetWindowSubclass`, command ids from 1000) and
//   src/accelerator/windows.rs (`write_modifiers`, `named_key_display`, `character_display`) @ muda-v0.22.0.
//   Copyright 2022-2022 Tauri Programme within The Commons Conservancy. Apache-2.0 OR MIT, see third_party/muda/.
// - chromium/chromium chrome/browser/webshare/win/show_share_ui_for_window_operation.cc (`Run`,
//   `GetDataTransferManagerHandles`, the 30 s `kMaxExecutionTime`) and share_operation.cc
//   (`PutShareContentInEventArgs`, `PutShareContentInDataPackage`: a blank title, text, web link, files behind a
//   deferral) @ 159.0.8154.59; chrome/browser/ui/views/color_chooser_dialog.cc (`ExecuteOpen`: ChooseColor on its own
//   thread, CC_ANYCOLOR | CC_FULLOPEN | CC_RGBINIT) @ 90.0.4430.212, its last tag. Copyright The Chromium Authors.
//   BSD-3-Clause, see third_party/chromium/LICENSE.
//
// Dropped: GPUI Kit's item icons (GDI+, resvg) and its undocumented uxtheme dark-mode calls; muda's accelerator
// tables (GPUI's own key handling runs the shortcuts, the menu only shows their text), dark menu bar drawing,
// predefined items, icons, per-item updates in place (the bar is rebuilt when the menus change) and its global id
// counter (ids are per bar); Chromium's attachment policy check, its blob-to-stream files (ours are paths) and its
// process-wide custom colours. Added (glue): the presentation token, the action sheet as a menu at its anchor, the
// title-bar probe, dispatching a bar command as a GPUI action.

//! Windows' own UI (docs/native-ui-windows.md): popup, context and action-sheet menus (`TrackPopupMenuEx`), the app's
//! menu bar (an `HMENU` on the window), the colour dialog (`ChooseColorW`) and the share window
//! (`IDataTransferManagerInterop::ShowShareUIForWindow`). Alerts and file dialogs are upstream GPUI's.

#[cfg(any(windows, test))]
use parallax::gpui::{Hsla, Modifiers, Rgba};

/// The first menu bar command id: muda's `COMMAND_IDS` range starts here, clear of dialog control ids and zero (a
/// dismissed menu and every separator).
#[cfg(windows)]
const FIRST_COMMAND: usize = 1000;

/// GPUI key name → the label Windows menus show (muda's `named_key_display`); a key not listed shows uppercased when
/// it is one character (`character_display`) and as GPUI names it otherwise (`f5` → `F5`). To extend: a row.
#[cfg(any(windows, test))]
const KEY_LABELS: &[(&str, &str)] = &[
    ("space", "Space"),
    ("enter", "Enter"),
    ("tab", "Tab"),
    ("up", "Up"),
    ("down", "Down"),
    ("left", "Left"),
    ("right", "Right"),
    ("home", "Home"),
    ("end", "End"),
    ("pageup", "PgUp"),
    ("pagedown", "PgDn"),
    ("backspace", "Backspace"),
    ("delete", "Del"),
    ("insert", "Ins"),
    ("escape", "Esc"),
    ("menu", "Menu"),
];

/// A shortcut as a Windows menu row shows it after a tab: `Ctrl+Shift+S` (muda's `write_modifiers` order).
#[cfg(any(windows, test))]
fn accelerator(modifiers: &Modifiers, key: &str) -> String {
    let held = [
        (modifiers.control, "Ctrl+"),
        (modifiers.shift, "Shift+"),
        (modifiers.alt, "Alt+"),
        (modifiers.platform, "Win+"),
    ];
    let mut text: String = held
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, label)| *label)
        .collect();
    match KEY_LABELS.iter().find(|(name, _)| *name == key) {
        Some((_, label)) => text.push_str(label),
        None => text.push_str(&key.to_uppercase()),
    }
    text
}

/// A colour as a `COLORREF` (0x00BBGGRR, Chromium's `SkColorToCOLORREF`); the alpha is dropped.
#[cfg(any(windows, test))]
fn colorref(colour: Hsla) -> u32 {
    let rgba = Rgba::from(colour);
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
    byte(rgba.r) | (byte(rgba.g) << 8) | (byte(rgba.b) << 16)
}

/// A `COLORREF` back as a colour with `alpha` (the dialog has no opacity: the initial colour's is kept).
#[cfg(any(windows, test))]
fn from_colorref(colorref: u32, alpha: f32) -> Hsla {
    let channel = |shift: u32| ((colorref >> shift) & 0xff) as f32 / 255.;
    Hsla::from(Rgba {
        r: channel(0),
        g: channel(8),
        b: channel(16),
        a: alpha,
    })
}

#[cfg(windows)]
pub(crate) use shell::*;

/// The Win32 and WinRT shell: every OS call, decided by the pure functions above.
#[cfg(windows)]
mod shell {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use futures_channel::{mpsc, oneshot};
    use parallax::gpui::{Action, App, OwnedMenu, OwnedMenuItem, Pixels, Point, Window};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::ApplicationModel::DataTransfer::{
        DataPackage, DataRequestDeferral, DataRequestedEventArgs, DataTransferManager,
    };
    use windows::Foundation::{TypedEventHandler, Uri};
    use windows::Storage::{IStorageItem, StorageFile};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Controls::Dialogs::{
        CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW, CommDlgExtendedError,
    };
    use windows::Win32::UI::Shell::{
        DefSubclassProc, GetWindowSubclass, IDataTransferManagerInterop, RemoveWindowSubclass,
        SetWindowSubclass,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateMenu, CreatePopupMenu, DestroyMenu, DrawMenuBar, GetWindowRect, HMENU,
        MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
        SetForegroundWindow, SetMenu, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_TOPALIGN,
        TrackPopupMenuEx, WM_COMMAND, WM_NCDESTROY,
    };
    use windows::core::{HSTRING, IUnknown, Interface, PCWSTR};

    use super::{FIRST_COMMAND, accelerator, colorref, from_colorref};
    use crate::menu::{AppMenus, MenuItemId, NativeMenuItem, RowKind};
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{ColourPick, Error, Share, ShareOutcome};

    fn os(error: windows::core::Error) -> Error {
        Error::Os(error.message())
    }

    /// GPUI Kit's `hwnd_ptr`: the window's `HWND`.
    fn hwnd(window: &Window) -> Result<HWND, Error> {
        let handle = HasWindowHandle::window_handle(window).map_err(|_| Error::NoWindow)?;
        match handle.as_raw() {
            RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
            _ => Err(Error::NoWindow),
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Whether the window draws its own title bar (GPUI's `appears_transparent`): its client area then starts at
    /// the frame's top, and a menu bar in the non-client area would never show.
    pub(crate) fn custom_title_bar(window: &Window) -> bool {
        let Ok(hwnd) = hwnd(window) else {
            return false;
        };
        let mut frame = RECT::default();
        let mut client = POINT::default();
        // SAFETY: a live window of this thread; both out-pointers outlive the calls.
        unsafe {
            if GetWindowRect(hwnd, &mut frame).is_err()
                || !ClientToScreen(hwnd, &mut client).as_bool()
            {
                return false;
            }
        }
        client.y <= frame.top
    }

    /// GPUI Kit's `build_menu`: `items` as a popup `HMENU`; each choice's command id is 1 + its index in `ids`.
    ///
    /// # Safety
    /// Win32 menu calls; the caller destroys the returned menu (its submenus go with it).
    unsafe fn build_popup(
        items: &[NativeMenuItem],
        ids: &mut Vec<MenuItemId>,
    ) -> Result<HMENU, Error> {
        // SAFETY: as the function's.
        let menu = unsafe { CreatePopupMenu() }.map_err(os)?;
        for item in items {
            let label = wide(&item.label);
            let (flags, id) = match &item.kind {
                RowKind::Separator => (MF_SEPARATOR, 0),
                // Windows menus have no destructive style (parity §1.2).
                RowKind::Choice {
                    id,
                    enabled,
                    checked,
                    ..
                } => {
                    ids.push(id.clone());
                    let mut flags = MF_STRING;
                    if !enabled {
                        flags |= MF_GRAYED;
                    }
                    if *checked == Some(true) {
                        flags |= MF_CHECKED;
                    }
                    (flags, ids.len())
                }
                // SAFETY: as the function's; the submenu is owned by `menu` once appended.
                RowKind::Submenu(rows) => (MF_POPUP, unsafe { build_popup(rows, ids) }?.0 as usize),
            };
            // SAFETY: `label` outlives the call, which copies it.
            unsafe { AppendMenuW(menu, flags, id, PCWSTR(label.as_ptr())) }.map_err(os)?;
        }
        Ok(menu)
    }

    /// GPUI Kit's `show`: a menu of `items` at `at` (window coordinates). `TrackPopupMenuEx` runs a modal loop, so it
    /// opens from a foreground task after the current update, never inside it; `answer` turns the chosen row (or
    /// `None`, dismissed) into the presentation's outcome.
    pub(crate) fn popup_menu(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        at: Point<Pixels>,
        items: Vec<NativeMenuItem>,
        answer: impl FnOnce(Option<MenuItemId>) -> Outcome + 'static,
    ) -> Result<(), Error> {
        let hwnd = hwnd(window)?;
        // `at` is logical pixels; Win32 wants physical ones.
        let scale = window.scale_factor();
        let mut point = POINT {
            x: (f32::from(at.x) * scale).round() as i32,
            y: (f32::from(at.y) * scale).round() as i32,
        };
        cx.spawn(async move |_| {
            let mut ids = Vec::new();
            // SAFETY: Win32 menu calls on a live window of this (the main) thread; the menu is destroyed before
            // the block ends.
            let chosen = unsafe {
                build_popup(&items, &mut ids).map(|menu| {
                    let _ = ClientToScreen(hwnd, &mut point);
                    // Required so the menu dismisses when the person clicks elsewhere.
                    let _ = SetForegroundWindow(hwnd);
                    let flags = TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY;
                    let id = TrackPopupMenuEx(menu, flags.0, point.x, point.y, hwnd, None).0;
                    let _ = DestroyMenu(menu);
                    id
                })
            };
            let outcome = match chosen {
                // Ids are 1-based: 0 is a dismissal.
                Ok(id) => answer(
                    usize::try_from(id)
                        .ok()
                        .and_then(|id| ids.get(id.checked_sub(1)?))
                        .cloned(),
                ),
                Err(error) => Outcome::Failed(error),
            };
            pending::finish(token, outcome);
        })
        .detach();
        Ok(())
    }

    /// Chromium's `ColorChooserDialog::ExecuteOpen`: `ChooseColorW` on its own thread, owned by the window (as
    /// upstream GPUI's own dialogs), answered on the main thread.
    pub(crate) fn pick_colour(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        pick: ColourPick,
    ) -> Result<(), Error> {
        // The handle crosses to the dialog's thread as a number: the dialog only names it as its owner.
        let owner = hwnd(window)?.0 as isize;
        let initial = colorref(pick.initial);
        let (reply, chosen) = oneshot::channel::<Result<Option<u32>, String>>();
        std::thread::Builder::new()
            .name("native-ui-colour".into())
            .spawn(move || {
                // Chromium keeps the 16 custom colours for the process; here they last one dialog.
                let mut custom = [COLORREF(0); 16];
                let mut dialog = CHOOSECOLORW {
                    lStructSize: size_of::<CHOOSECOLORW>() as u32,
                    hwndOwner: HWND(owner as *mut _),
                    rgbResult: COLORREF(initial),
                    lpCustColors: custom.as_mut_ptr(),
                    Flags: CC_ANYCOLOR | CC_FULLOPEN | CC_RGBINIT,
                    ..Default::default()
                };
                // SAFETY: `dialog` and `custom` outlive the modal call.
                let result = match unsafe { ChooseColorW(&mut dialog) }.as_bool() {
                    true => Ok(Some(dialog.rgbResult.0)),
                    // Cancelled, unless the dialog failed (CommDlgExtendedError names why).
                    false => match unsafe { CommDlgExtendedError() }.0 {
                        0 => Ok(None),
                        code => Err(format!("ChooseColorW failed: {code:#x}")),
                    },
                };
                let _ = reply.send(result);
            })
            .map_err(|error| Error::Os(error.to_string()))?;
        let alpha = pick.initial.a;
        cx.spawn(async move |_| {
            let outcome = match chosen.await {
                Ok(Ok(Some(colour))) => Outcome::Done(Answer::Colour(from_colorref(colour, alpha))),
                Ok(Ok(None)) | Err(_) => Outcome::Cancelled,
                Ok(Err(error)) => Outcome::Failed(Error::Os(error)),
            };
            pending::finish(token, outcome);
        })
        .detach();
        Ok(())
    }

    /// What the share window gets, as plain values: the handler runs on whichever thread WinRT calls it on.
    struct Content {
        text: Option<String>,
        url: Option<String>,
        files: Vec<PathBuf>,
    }

    type Reply = Arc<Mutex<Option<oneshot::Sender<Result<(), String>>>>>;

    fn answer(reply: &Reply, result: Result<(), String>) {
        if let Some(reply) = reply.lock().ok().and_then(|mut reply| reply.take()) {
            let _ = reply.send(result);
        }
    }

    /// Chromium's `PutShareContentInEventArgs` / `PutShareContentInDataPackage`: the title (required: blank when
    /// none), text and link; files through a deferral, read on a worker thread (Chromium's async handlers).
    fn on_data_requested(args: Option<&DataRequestedEventArgs>, content: &Content, reply: &Reply) {
        let filled = (|| -> windows::core::Result<Option<(DataPackage, DataRequestDeferral)>> {
            let Some(args) = args else {
                return Err(windows::core::Error::empty());
            };
            let request = args.Request()?;
            let package = request.Data()?;
            package.Properties()?.SetTitle(&HSTRING::from(" "))?;
            if let Some(text) = &content.text {
                package.SetText(&HSTRING::from(text))?;
            }
            if let Some(url) = &content.url {
                package.SetWebLink(&Uri::CreateUri(&HSTRING::from(url))?)?;
            }
            match content.files.is_empty() {
                true => Ok(None),
                false => Ok(Some((package, request.GetDeferral()?))),
            }
        })();
        match filled {
            Ok(None) => answer(reply, Ok(())),
            Ok(Some((package, deferral))) => {
                let (files, reply) = (content.files.clone(), reply.clone());
                std::thread::spawn(move || {
                    let items = files
                        .iter()
                        .map(|path| {
                            let path = HSTRING::from(path.as_os_str());
                            StorageFile::GetFileFromPathAsync(&path)?
                                .join()?
                                .cast::<IStorageItem>()
                        })
                        .collect::<windows::core::Result<Vec<_>>>()
                        .and_then(|items| {
                            let items: Vec<Option<IStorageItem>> =
                                items.into_iter().map(Some).collect();
                            package
                                .SetStorageItems(&windows_collections::IIterable::from(items), true)
                        });
                    let _ = deferral.Complete();
                    answer(&reply, items.map_err(|error| error.message()));
                });
            }
            Err(error) => answer(reply, Err(error.message())),
        }
    }

    /// Chromium's `ShowShareUIForWindowOperation::Run`: the data transfer manager for the window (its interop
    /// interface is cloaked: fetched as `IUnknown`, then cast), a `DataRequested` handler, the share window. Answers
    /// `Shared` once the window has the data (Windows says no more); no request in 30 s fails, as Chromium's
    /// `kMaxExecutionTime`.
    pub(crate) fn share(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        share: &Share,
    ) -> Result<(), Error> {
        const MAX_EXECUTION_TIME: Duration = Duration::from_secs(30);
        let hwnd = hwnd(window)?;
        let interop: IDataTransferManagerInterop =
            windows::core::factory::<DataTransferManager, IUnknown>()
                .and_then(|f| f.cast())
                .map_err(os)?;
        // SAFETY: a live window of this thread.
        let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd) }.map_err(os)?;
        let content = Content {
            text: share.text.as_ref().map(|text| text.to_string()),
            url: share.url.as_ref().map(|url| url.to_string()),
            files: share.files.clone(),
        };
        let (sender, shared) = oneshot::channel();
        let reply: Reply = Arc::new(Mutex::new(Some(sender)));
        let handler_reply = reply.clone();
        let handler =
            TypedEventHandler::new(move |_, args: windows::core::Ref<DataRequestedEventArgs>| {
                on_data_requested(args.as_ref(), &content, &handler_reply);
                // Always S_OK: a failed handler gets the process killed (Chromium); the failure is the answer.
                Ok(())
            });
        let registration = manager.DataRequested(&handler).map_err(os)?;
        // SAFETY: a live window of this thread.
        if let Err(error) = unsafe { interop.ShowShareUIForWindow(hwnd) } {
            let _ = manager.RemoveDataRequested(registration);
            return Err(os(error));
        }
        let timer = cx.background_executor().timer(MAX_EXECUTION_TIME);
        cx.spawn(async move |_| {
            timer.await;
            answer(
                &reply,
                Err("the share window never asked for the data".into()),
            );
        })
        .detach();
        cx.spawn(async move |_| {
            let outcome = match shared.await {
                Ok(Ok(())) => Outcome::Done(Answer::Share(ShareOutcome::Shared { target: None })),
                Ok(Err(error)) => Outcome::Failed(Error::Os(error)),
                Err(_) => Outcome::Cancelled,
            };
            let _ = manager.RemoveDataRequested(registration);
            pending::finish(token, outcome);
        })
        .detach();
        Ok(())
    }

    /// muda's subclass id for the menu bar (one subclass per window).
    const MENU_BAR_SUBCLASS: usize = 200;

    /// A window's menu bar: the subclass's reference data, owned by the window from `SetWindowSubclass` until
    /// `WM_NCDESTROY` (muda keeps it in its `PlatformMenu`; here the window is the only owner).
    struct MenuBar {
        /// The `AppMenus` generation the bar shows.
        generation: u64,
        menu: HMENU,
        /// Command id `FIRST_COMMAND + n` → its action.
        actions: Vec<Box<dyn Action>>,
        /// Where a chosen command goes: the window's dispatch task.
        chosen: mpsc::UnboundedSender<Box<dyn Action>>,
    }

    /// muda's `attach_item` for GPUI's menus: a menu bar of `menus`, each action row `name\tshortcut`.
    ///
    /// # Safety
    /// Win32 menu calls; the caller destroys the returned menu or gives it to a window.
    unsafe fn build_bar(
        menus: &[OwnedMenu],
        window: &Window,
        actions: &mut Vec<Box<dyn Action>>,
    ) -> Result<HMENU, Error> {
        // SAFETY: as the function's.
        let bar = unsafe { CreateMenu() }.map_err(os)?;
        for menu in menus {
            // SAFETY: as the function's; the submenu is owned by `bar` once appended.
            let submenu = unsafe { build_items(&menu.items, window, actions) }?;
            let flags = match menu.disabled {
                true => MF_POPUP | MF_GRAYED,
                false => MF_POPUP,
            };
            let label = wide(&menu.name);
            // SAFETY: `label` outlives the call.
            unsafe { AppendMenuW(bar, flags, submenu.0 as usize, PCWSTR(label.as_ptr())) }
                .map_err(os)?;
        }
        Ok(bar)
    }

    /// # Safety
    /// As [`build_bar`].
    unsafe fn build_items(
        items: &[OwnedMenuItem],
        window: &Window,
        actions: &mut Vec<Box<dyn Action>>,
    ) -> Result<HMENU, Error> {
        // SAFETY: as the function's.
        let menu = unsafe { CreatePopupMenu() }.map_err(os)?;
        for item in items {
            let (flags, id, label): (MENU_ITEM_FLAGS, usize, String) = match item {
                OwnedMenuItem::Separator => (MF_SEPARATOR, 0, String::new()),
                // SAFETY: as the function's.
                OwnedMenuItem::Submenu(submenu) => (
                    MF_POPUP,
                    unsafe { build_items(&submenu.items, window, actions) }?.0 as usize,
                    submenu.name.to_string(),
                ),
                // macOS's Services menu: Windows has none.
                OwnedMenuItem::SystemMenu(_) => continue,
                OwnedMenuItem::Action {
                    name,
                    action,
                    checked,
                    disabled,
                    ..
                } => {
                    let shortcut = window
                        .highest_precedence_binding_for_action(action.as_ref())
                        .filter(|binding| binding.keystrokes().len() == 1)
                        .and_then(|binding| {
                            binding.keystrokes().first().map(|keystroke| {
                                accelerator(keystroke.modifiers(), keystroke.key())
                            })
                        });
                    let label = match shortcut {
                        Some(shortcut) => format!("{name}\t{shortcut}"),
                        None => name.to_string(),
                    };
                    let mut flags = MF_STRING;
                    if *disabled {
                        flags |= MF_GRAYED;
                    }
                    if *checked {
                        flags |= MF_CHECKED;
                    }
                    actions.push(action.boxed_clone());
                    (flags, FIRST_COMMAND + actions.len() - 1, label)
                }
            };
            let label = wide(&label);
            // SAFETY: `label` outlives the call.
            unsafe { AppendMenuW(menu, flags, id, PCWSTR(label.as_ptr())) }.map_err(os)?;
        }
        Ok(menu)
    }

    /// muda's `init_for_hwnd`: puts the app's menus ([`AppMenus`]) on the window as its menu bar, once per
    /// generation (the bar is rebuilt when they change); a chosen row dispatches its action to the window, as GPUI's
    /// macOS menu bar does.
    pub(crate) fn menu_bar(window: &mut Window, cx: &mut App) -> Result<(), Error> {
        let hwnd = hwnd(window)?;
        let Some(AppMenus { menus, generation }) = cx.try_global::<AppMenus>() else {
            return Ok(());
        };
        let generation = *generation;
        let mut data = 0usize;
        // SAFETY: a live window of this thread; `data` outlives the call.
        let attached = unsafe {
            GetWindowSubclass(
                hwnd,
                Some(menu_bar_proc),
                MENU_BAR_SUBCLASS,
                Some(&mut data),
            )
        }
        .as_bool();
        let mut actions = Vec::new();
        if attached {
            // SAFETY: the subclass's data is the `MenuBar` this function boxed, alive until `WM_NCDESTROY`, and
            // used on this thread only.
            let bar = unsafe { &mut *(data as *mut MenuBar) };
            if bar.generation == generation {
                return Ok(());
            }
            let menus = menus.clone();
            // SAFETY: Win32 menu calls on a live window; the old menu is destroyed once replaced.
            unsafe {
                let menu = build_bar(&menus, window, &mut actions)?;
                SetMenu(hwnd, Some(menu)).map_err(os)?;
                let _ = DestroyMenu(bar.menu);
                let _ = DrawMenuBar(hwnd);
                *bar = MenuBar {
                    generation,
                    menu,
                    actions,
                    chosen: bar.chosen.clone(),
                };
            }
            return Ok(());
        }
        let menus = menus.clone();
        let (chosen, mut commands) = mpsc::unbounded::<Box<dyn Action>>();
        let handle = Window::window_handle(window);
        // Ends when the window's bar is freed (`WM_NCDESTROY` drops the sender).
        cx.spawn(async move |cx| {
            while let Ok(action) = commands.recv().await {
                let _ = handle.update(cx, |_, window, cx| window.dispatch_action(action, cx));
            }
        })
        .detach();
        // SAFETY: Win32 menu calls on a live window of this thread; the boxed bar goes to the subclass, which frees
        // it at `WM_NCDESTROY`.
        unsafe {
            let menu = build_bar(&menus, window, &mut actions)?;
            let bar = Box::into_raw(Box::new(MenuBar {
                generation,
                menu,
                actions,
                chosen,
            }));
            if !SetWindowSubclass(hwnd, Some(menu_bar_proc), MENU_BAR_SUBCLASS, bar as usize)
                .as_bool()
            {
                drop(Box::from_raw(bar));
                let _ = DestroyMenu(menu);
                return Err(Error::Os("SetWindowSubclass failed".into()));
            }
            SetMenu(hwnd, Some(menu)).map_err(os)?;
            let _ = DrawMenuBar(hwnd);
        }
        Ok(())
    }

    /// muda's `menu_subclass_proc`: a `WM_COMMAND` from the bar (high word 0, no control) sends its action; the
    /// window's end frees the bar.
    unsafe extern "system" fn menu_bar_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        subclass: usize,
        data: usize,
    ) -> LRESULT {
        match message {
            WM_COMMAND if (wparam.0 >> 16) & 0xffff == 0 && lparam.0 == 0 => {
                // SAFETY: `data` is this subclass's live `MenuBar` (see `menu_bar`); messages arrive on its thread.
                let bar = unsafe { &*(data as *const MenuBar) };
                match (wparam.0 & 0xffff)
                    .checked_sub(FIRST_COMMAND)
                    .and_then(|n| bar.actions.get(n))
                {
                    Some(action) => {
                        let _ = bar.chosen.unbounded_send(action.boxed_clone());
                        LRESULT(0)
                    }
                    // SAFETY: passes the message on unchanged.
                    None => unsafe { DefSubclassProc(hwnd, message, wparam, lparam) },
                }
            }
            WM_NCDESTROY => {
                // SAFETY: the subclass ends here and owned the box (see `menu_bar`); the window destroys its menu.
                unsafe {
                    let _ = RemoveWindowSubclass(hwnd, Some(menu_bar_proc), subclass);
                    drop(Box::from_raw(data as *mut MenuBar));
                    DefSubclassProc(hwnd, message, wparam, lparam)
                }
            }
            // SAFETY: passes the message on unchanged.
            _ => unsafe { DefSubclassProc(hwnd, message, wparam, lparam) },
        }
    }
}

/// Off Windows no route reaches these: each answers `Unavailable`, so the items' calls read the same everywhere.
#[cfg(not(windows))]
mod off_windows {
    use parallax::gpui::{App, Pixels, Point, Window};

    use crate::menu::{MenuItemId, NativeMenuItem};
    use crate::pending::{Outcome, Token};
    use crate::{ColourPick, Error, Share};

    fn not_windows() -> Error {
        Error::Unavailable {
            reason: "Windows' own menus and dialogs exist only on Windows".into(),
        }
    }

    pub(crate) fn custom_title_bar(_: &Window) -> bool {
        false
    }

    pub(crate) fn popup_menu(
        _: Token,
        _: &mut Window,
        _: &mut App,
        _: Point<Pixels>,
        _: Vec<NativeMenuItem>,
        _: impl FnOnce(Option<MenuItemId>) -> Outcome + 'static,
    ) -> Result<(), Error> {
        Err(not_windows())
    }

    pub(crate) fn pick_colour(
        _: Token,
        _: &mut Window,
        _: &mut App,
        _: ColourPick,
    ) -> Result<(), Error> {
        Err(not_windows())
    }

    pub(crate) fn share(_: Token, _: &mut Window, _: &mut App, _: &Share) -> Result<(), Error> {
        Err(not_windows())
    }

    pub(crate) fn menu_bar(_: &mut Window, _: &mut App) -> Result<(), Error> {
        Err(not_windows())
    }
}

#[cfg(not(windows))]
pub(crate) use off_windows::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_rows() {
        let m = |control, shift, alt, platform| Modifiers {
            control,
            shift,
            alt,
            platform,
            function: false,
        };
        // (name, modifiers, GPUI key, menu text): muda's modifier order and key labels.
        let rows = [
            (
                "a letter uppercased",
                m(true, false, false, false),
                "s",
                "Ctrl+S",
            ),
            (
                "modifiers in muda's order",
                m(true, true, true, true),
                "n",
                "Ctrl+Shift+Alt+Win+N",
            ),
            (
                "a named key",
                m(false, false, true, false),
                "pagedown",
                "Alt+PgDn",
            ),
            ("escape", m(false, false, false, false), "escape", "Esc"),
            (
                "a function key",
                m(false, true, false, false),
                "f5",
                "Shift+F5",
            ),
            ("delete", m(true, false, false, false), "delete", "Ctrl+Del"),
            ("space", m(true, false, false, false), "space", "Ctrl+Space"),
            ("a symbol", m(true, false, false, false), "=", "Ctrl+="),
        ];
        for (name, modifiers, key, want) in rows {
            assert_eq!(accelerator(&modifiers, key), want, "{name}");
        }
    }

    #[test]
    fn colorref_rows() {
        let rgb = |hex: u32, a: f32| {
            Hsla::from(Rgba {
                a,
                ..parallax::gpui::rgb(hex)
            })
        };
        // (name, colour, COLORREF): 0x00BBGGRR, the alpha dropped.
        let rows = [
            ("red", rgb(0xff0000, 1.), 0x0000ff),
            ("blue", rgb(0x0000ff, 1.), 0xff0000),
            ("the example's blue", rgb(0x3b82f6, 1.), 0xf6823b),
            ("translucent: alpha dropped", rgb(0x00ff00, 0.5), 0x00ff00),
        ];
        for (name, colour, want) in rows {
            assert_eq!(colorref(colour), want, "{name}");
            let back = Rgba::from(from_colorref(want, colour.a));
            let byte = |v: f32| (v * 255.).round() as u32;
            assert_eq!(
                byte(back.r) | byte(back.g) << 8 | byte(back.b) << 16,
                want,
                "{name}: back from the COLORREF"
            );
            assert!((back.a - colour.a).abs() < 1e-6, "{name}: alpha kept");
        }
    }
}
