// Ported from:
// - longbridge/gpui-kit crates/component/src/native_menu/macos.rs (`MenuTarget`, `run_menu`, `build_menu`,
//   `ns_view_ptr`: an NSMenu popped up at a point from a deferred task, rows tagged by index) @ 57db94a. Apache-2.0,
//   see third_party/gpui-kit/LICENSE.
// - microsoft/react-native-macos packages/react-native/React/CoreModules/RCTActionSheetManager.mm (`presentMenu`:
//   a desktop action sheet is an NSMenu under its anchor, or at the pointer without one; the cancel button is left
//   out, since clicking outside the menu cancels) @ react-native-macos@0.83.0. Copyright (c) Meta Platforms, Inc.
//   and affiliates. MIT, see third_party/react-native/LICENSE.
// - chromium/src content/app_shim_remote_cocoa/sharing_service_picker.mm (`SharingServicePicker`: the picker's and
//   the chosen service's delegate, a nil service is a cancel, NSUserCancelledError too, a 1×1 rect at the pointer)
//   and components/remote_cocoa/app_shim/color_panel_bridge.mm (`ColorPanelListener`: NSColorPanel's target, the
//   non-user change flag, catalog colours through generic RGB, the panel closed when it resigns key) @
//   159.0.8154.59. Copyright 2019, 2021 The Chromium Authors. BSD-3-Clause, see third_party/chromium/LICENSE.
//
// Dropped (ledgers say more): GPUI Kit's menu icons and action dispatch (rows answer the presentation's token);
// RN's callbacks map, `disabledButtonIndices`, excluded activities and subject, and its index that skips the cancel
// button (a fix: each row keeps its action's own index); Chromium's mojo plumbing, file staging and the colour
// panel's never-freed singleton (one listener per presentation). Added (glue, no port source): NSDatePicker in a
// transient NSPopover (RN-macos has no date picker), the action sheet's dismissal answering its Cancel action.

//! macOS's own UI for the items upstream GPUI has none for (docs/native-ui-macos.md): popup, context and action-sheet
//! menus (NSMenu), the date picker (NSDatePicker in an NSPopover), the share picker (NSSharingServicePicker) and
//! the colour panel (NSColorPanel). The menu bar, NSAlert and the file panels are upstream GPUI's.

// The pure rules below decide for the AppKit shell (macOS only) and its tests.
#[cfg(any(target_os = "macos", test))]
use parallax::gpui::{Hsla, Rgba, SharedString};
#[cfg(any(target_os = "macos", test))]
use parallax::widgets::jiff::{Timestamp, civil::DateTime, tz::Offset};

#[cfg(any(target_os = "macos", test))]
use crate::DateMode;
#[cfg(any(target_os = "macos", test))]
use crate::alert::{AlertButton, ButtonRole};
#[cfg(any(target_os = "macos", test))]
use crate::menu::{MenuItemId, NativeMenuItem, RowKind};

/// One NSMenu row as the shell builds it. `tag` is what choosing it answers; a row without one cannot be chosen.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Planned {
    Separator,
    Choice {
        title: SharedString,
        enabled: bool,
        /// NSControlStateValueOn (a check mark).
        on: bool,
        tag: Option<isize>,
    },
    Submenu {
        title: SharedString,
        rows: Vec<Planned>,
    },
}

/// GPUI Kit's `build_menu` rule: each enabled row gets a tag equal to its index in `ids`, so the chosen tag maps back
/// to its id; a disabled row gets none. Submenus are planned the same way, sharing `ids`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn plan(items: &[NativeMenuItem], ids: &mut Vec<MenuItemId>) -> Vec<Planned> {
    items
        .iter()
        .map(|item| match &item.kind {
            RowKind::Separator => Planned::Separator,
            RowKind::Submenu(items) => Planned::Submenu {
                title: item.label.clone(),
                rows: plan(items, ids),
            },
            // NSMenu has no destructive style (RN-macos's note): the row looks like any other.
            RowKind::Choice {
                id,
                enabled,
                checked,
                destructive: _,
            } => {
                let tag = enabled.then(|| {
                    ids.push(id.clone());
                    ids.len() as isize - 1
                });
                Planned::Choice {
                    title: item.label.clone(),
                    enabled: *enabled,
                    on: *checked == Some(true),
                    tag,
                }
            }
        })
        .collect()
}

/// RN-macos's action sheet as a menu: one row per action tagged with the action's own index, the `Cancel` one left
/// out (clicking outside cancels). Also answers the index dismissing it chooses: the `Cancel` action's, if any.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn sheet_plan(actions: &[AlertButton]) -> (Vec<Planned>, Option<usize>) {
    let cancel = actions.iter().position(|a| a.role == ButtonRole::Cancel);
    let rows = actions
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != cancel)
        .map(|(index, action)| Planned::Choice {
            title: action.label.clone(),
            enabled: true,
            on: false,
            tag: Some(index as isize),
        })
        .collect();
    (rows, cancel)
}

/// Date mode → NSDatePickerElementFlags (YearMonthDay 0x00e0, HourMinute 0x000c). To add a mode: a row.
#[cfg(any(target_os = "macos", test))]
const ELEMENTS: [(DateMode, usize); 3] = [
    (DateMode::Date, 0x00e0),
    (DateMode::Time, 0x000c),
    (DateMode::DateTime, 0x00e0 | 0x000c),
];

#[cfg(any(target_os = "macos", test))]
pub(crate) fn elements(mode: DateMode) -> usize {
    ELEMENTS
        .iter()
        .find(|(m, _)| *m == mode)
        .map_or(0x00e0, |(_, flags)| *flags)
}

/// A civil date-time as an NSDate's seconds since 1970. The picker runs in GMT, so the civil value shows and comes
/// back unchanged whatever the Mac's time zone.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn seconds(at: DateTime) -> Option<f64> {
    Some(Offset::UTC.to_timestamp(at).ok()?.as_second() as f64)
}

/// An NSDate's seconds as a civil date-time (GMT), the mode's other part kept from `initial` (DateMode's rule).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn picked(mode: DateMode, initial: DateTime, seconds: f64) -> Option<DateTime> {
    let at = Offset::UTC.to_datetime(Timestamp::from_second(seconds.floor() as i64).ok()?);
    Some(match mode {
        DateMode::Date => at.date().to_datetime(initial.time()),
        DateMode::Time => initial.date().to_datetime(at.time()),
        DateMode::DateTime => at,
    })
}

/// Chromium's `didChooseColor:`: the panel's RGB components as 8-bit channels (`SkScalarRoundToInt(255 * c)`), so
/// the answer is what the panel's own fields show.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn colour(r: f64, g: f64, b: f64, a: f64) -> Hsla {
    let byte = |c: f64| (255.0 * c.clamp(0.0, 1.0)).round() as f32 / 255.0;
    Rgba {
        r: byte(r),
        g: byte(g),
        b: byte(b),
        a: byte(a),
    }
    .into()
}

/// RN-macos's `sharingService:didShareItems:`: the service's activity type is the `[com.apple.share.…]` part of its
/// description, brackets dropped; `None` when the description has none.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn activity_type(description: &str) -> Option<String> {
    let start = description.find("[com.apple.share.")?;
    let end = description.rfind(']').filter(|end| *end > start)?;
    Some(description[start + 1..end].to_string())
}

#[cfg(target_os = "macos")]
pub(crate) use shell::{action_sheet, pick_colour, pick_date, popup_menu, share};

/// The AppKit side: the calls, their delegates and where AppKit's answers become `pending::finish`.
#[cfg(target_os = "macos")]
mod shell {
    use std::cell::{Cell, RefCell};

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{
        AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
        sel,
    };
    use objc2_app_kit::{
        NSColor, NSColorPanel, NSColorSpace, NSColorType, NSDatePicker, NSDatePickerElementFlags,
        NSDatePickerStyle, NSMenu, NSMenuItem, NSPopover, NSPopoverBehavior, NSPopoverDelegate,
        NSSharingService, NSSharingServiceDelegate, NSSharingServicePicker,
        NSSharingServicePickerDelegate, NSView, NSViewController, NSWindow,
        NSWindowDidResignKeyNotification, NSWindowWillCloseNotification,
    };
    use objc2_foundation::{
        NSArray, NSDate, NSError, NSNotification, NSNotificationCenter, NSPoint, NSRect,
        NSRectEdge, NSSize, NSString, NSTimeZone, NSURL, NSUserCancelledError,
    };
    use parallax::gpui::{
        AnyWindowHandle, App, Bounds, Hsla, Pixels, Point, Rgba, Window, px, size,
    };
    use parallax::widgets::jiff::civil::DateTime;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use super::{Planned, activity_type, colour, elements, picked, plan, seconds, sheet_plan};
    use crate::ShareOutcome;
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{ActionSheet, ColourPick, DatePick, Error, MenuItemId, NativeMenuItem, Share};

    thread_local! {
        /// The delegate of the presentation that is up. AppKit holds delegates and targets weakly, so something
        /// must own it until it answers; the OS forces this (AGENTS.md: implicit state only where forced), and one
        /// presentation at a time (pending.rs) needs one slot.
        static SHOWN: RefCell<Option<Retained<NSObject>>> = const { RefCell::new(None) };
    }

    /// Ends the presentation: delivers `outcome` and lets go of its delegate. The release waits for the current
    /// autorelease pool (the end of AppKit's event), since this often runs inside the delegate's own method.
    fn end(token: Token, outcome: Outcome) {
        pending::finish(token, outcome);
        if let Some(shown) = SHOWN.with(|shown| shown.borrow_mut().take()) {
            let _ = Retained::autorelease_ptr(shown);
        }
    }

    fn keep(delegate: Retained<NSObject>) {
        SHOWN.with(|shown| *shown.borrow_mut() = Some(delegate));
    }

    fn main_thread() -> Result<MainThreadMarker, Error> {
        MainThreadMarker::new().ok_or_else(|| Error::Os("AppKit UI off the main thread".into()))
    }

    /// GPUI Kit's `ns_view_ptr`: the window's AppKit view, retained so a deferred task may use it.
    fn ns_view(window: &Window) -> Result<Retained<NSView>, Error> {
        let handle = HasWindowHandle::window_handle(window).map_err(|_| Error::NoWindow)?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return Err(Error::NoWindow);
        };
        // SAFETY: the AppKit handle's `ns_view` is the window's live NSView; retaining it keeps it alive.
        unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }.ok_or(Error::NoWindow)
    }

    /// A window point (GPUI: logical pixels, origin top-left) in the view's coordinates (GPUI Kit's y flip, unless
    /// the view is flipped already).
    fn ns_point(view: &NSView, at: Point<Pixels>) -> NSPoint {
        let y = f64::from(f32::from(at.y));
        let y = match view.isFlipped() {
            true => y,
            false => view.bounds().size.height - y,
        };
        NSPoint::new(f64::from(f32::from(at.x)), y)
    }

    fn ns_rect(view: &NSView, area: Bounds<Pixels>) -> NSRect {
        let corner = match view.isFlipped() {
            true => area.origin,
            false => area.bottom_left(),
        };
        let size = NSSize::new(
            f64::from(f32::from(area.size.width)),
            f64::from(f32::from(area.size.height)),
        );
        NSRect::new(ns_point(view, corner), size)
    }

    /// The anchor, or Chromium's 1×1 rect at the pointer without one.
    fn anchor_or_pointer(window: &Window, anchor: Option<Bounds<Pixels>>) -> Bounds<Pixels> {
        anchor.unwrap_or_else(|| Bounds::new(window.mouse_position(), size(px(1.), px(1.))))
    }

    /// Runs `show` from a foreground task, after the current update: NSMenu's tracking loop (and the share
    /// picker's, where it is a menu) blocks, and GPUI must not be borrowed meanwhile (GPUI Kit's rule). The window
    /// is refreshed after, so it paints and takes the pointer again (GPUI Kit's note).
    fn deferred(window: &Window, cx: &mut App, show: impl FnOnce() + 'static) {
        let handle: AnyWindowHandle = Window::window_handle(window);
        cx.spawn(async move |cx| {
            show();
            let _ = handle.update(cx, |_, window, _| window.refresh());
        })
        .detach();
    }

    struct MenuTargetIvars {
        selected: Cell<isize>,
    }

    define_class!(
        // GPUI Kit's MenuTarget: records which row (by tag) was chosen.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "ParallaxNativeUiMenuTarget"]
        #[ivars = MenuTargetIvars]
        struct MenuTarget;

        impl MenuTarget {
            #[unsafe(method(menuItemClicked:))]
            fn menu_item_clicked(&self, sender: &NSMenuItem) {
                self.ivars().selected.set(sender.tag());
            }
        }

        unsafe impl NSObjectProtocol for MenuTarget {}
    );

    impl MenuTarget {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(MenuTargetIvars {
                selected: Cell::new(-1),
            });
            // SAFETY: NSObject's `init` on a freshly allocated instance.
            unsafe { msg_send![super(this), init] }
        }
    }

    fn build_menu(
        rows: &[Planned],
        target: &MenuTarget,
        mtm: MainThreadMarker,
    ) -> Retained<NSMenu> {
        let menu = NSMenu::new(mtm);
        // Rows are configured explicitly, so AppKit's automatic enabling is off.
        menu.setAutoenablesItems(false);
        for row in rows {
            match row {
                Planned::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
                Planned::Choice {
                    title,
                    enabled,
                    on,
                    tag,
                } => {
                    let item = NSMenuItem::new(mtm);
                    item.setTitle(&NSString::from_str(title));
                    item.setEnabled(*enabled);
                    item.setState(isize::from(*on));
                    if let Some(tag) = tag {
                        item.setTag(*tag);
                        // SAFETY: the target outlives the menu's tracking loop (`run_menu` owns both).
                        unsafe { item.setTarget(Some(target as &AnyObject)) };
                        // SAFETY: `menuItemClicked:` is MenuTarget's method, taking the sender.
                        unsafe { item.setAction(Some(sel!(menuItemClicked:))) };
                    }
                    menu.addItem(&item);
                }
                Planned::Submenu { title, rows } => {
                    let item = NSMenuItem::new(mtm);
                    item.setTitle(&NSString::from_str(title));
                    item.setSubmenu(Some(&build_menu(rows, target, mtm)));
                    menu.addItem(&item);
                }
            }
        }
        menu
    }

    /// Shows the menu at `at` and blocks until it closes: the chosen row's tag, or `None`.
    fn run_menu(view: &NSView, rows: &[Planned], at: Point<Pixels>) -> Option<isize> {
        let mtm = MainThreadMarker::new()?;
        let target = MenuTarget::new(mtm);
        let menu = build_menu(rows, &target, mtm);
        menu.popUpMenuPositioningItem_atLocation_inView(None, ns_point(view, at), Some(view));
        let tag = target.ivars().selected.get();
        (tag >= 0).then_some(tag)
    }

    pub(crate) fn popup_menu(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        at: Point<Pixels>,
        items: Vec<NativeMenuItem>,
    ) -> Result<(), Error> {
        let view = ns_view(window)?;
        let mut ids: Vec<MenuItemId> = Vec::new();
        let rows = plan(&items, &mut ids);
        deferred(window, cx, move || {
            let outcome = match run_menu(&view, &rows, at).and_then(|tag| ids.get(tag as usize)) {
                Some(id) => Outcome::Done(Answer::MenuItem(id.clone())),
                None => Outcome::Cancelled,
            };
            pending::finish(token, outcome);
        });
        Ok(())
    }

    pub(crate) fn action_sheet(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        sheet: ActionSheet,
    ) -> Result<(), Error> {
        let view = ns_view(window)?;
        let (rows, cancel) = sheet_plan(&sheet.actions);
        // RN-macos: under the anchor (its leading edge), or at the pointer without one.
        let at = match sheet.anchor.size.width > px(0.) && sheet.anchor.size.height > px(0.) {
            true => sheet.anchor.bottom_left(),
            false => window.mouse_position(),
        };
        deferred(window, cx, move || {
            let chosen = run_menu(&view, &rows, at)
                .map(|tag| tag as usize)
                .or(cancel);
            let outcome = match chosen {
                Some(index) => Outcome::Done(Answer::Index(index)),
                None => Outcome::Cancelled,
            };
            pending::finish(token, outcome);
        });
        Ok(())
    }

    struct DateIvars {
        token: Token,
        mode: crate::DateMode,
        initial: DateTime,
        /// The person's last change, as an NSDate's seconds; none yet is a dismissal.
        chosen: Cell<Option<f64>>,
        popover: RefCell<Option<Retained<NSPopover>>>,
    }

    define_class!(
        // The date picker's target and its popover's delegate: changes stream in, closing the popover answers the
        // last one (Escape or a click outside with none answers `None`).
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "ParallaxNativeUiDatePicker"]
        #[ivars = DateIvars]
        struct DateDelegate;

        impl DateDelegate {
            #[unsafe(method(dateChanged:))]
            fn date_changed(&self, sender: &NSDatePicker) {
                self.ivars().chosen.set(Some(sender.dateValue().timeIntervalSince1970()));
            }
        }

        unsafe impl NSObjectProtocol for DateDelegate {}

        unsafe impl NSPopoverDelegate for DateDelegate {
            #[unsafe(method(popoverDidClose:))]
            fn popover_did_close(&self, _: &NSNotification) {
                let ivars = self.ivars();
                ivars.popover.borrow_mut().take();
                let outcome = match ivars.chosen.get().and_then(|s| picked(ivars.mode, ivars.initial, s)) {
                    Some(at) => Outcome::Done(Answer::Date(at)),
                    None => Outcome::Cancelled,
                };
                end(ivars.token, outcome);
            }
        }
    );

    fn ns_date(at: DateTime) -> Option<Retained<NSDate>> {
        seconds(at).map(NSDate::dateWithTimeIntervalSince1970)
    }

    pub(crate) fn pick_date(
        token: Token,
        window: &mut Window,
        pick: DatePick,
    ) -> Result<(), Error> {
        let mtm = main_thread()?;
        let view = ns_view(window)?;
        let initial =
            ns_date(pick.initial).ok_or_else(|| Error::Os("initial date out of range".into()))?;
        let picker = NSDatePicker::new(mtm);
        picker.setDatePickerStyle(NSDatePickerStyle::ClockAndCalendar);
        picker.setDatePickerElements(NSDatePickerElementFlags(elements(pick.mode)));
        picker.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
        picker.setDateValue(&initial);
        picker.setMinDate(pick.min.and_then(ns_date).as_deref());
        picker.setMaxDate(pick.max.and_then(ns_date).as_deref());
        picker.sizeToFit();
        let delegate = DateDelegate::alloc(mtm).set_ivars(DateIvars {
            token,
            mode: pick.mode,
            initial: pick.initial,
            chosen: Cell::new(None),
            popover: RefCell::new(None),
        });
        // SAFETY: NSObject's `init` on a freshly allocated instance.
        let delegate: Retained<DateDelegate> = unsafe { msg_send![super(delegate), init] };
        // SAFETY: the delegate is kept in SHOWN until the popover closes; `dateChanged:` takes the sender.
        unsafe {
            picker.setTarget(Some(&delegate));
            picker.setAction(Some(sel!(dateChanged:)));
        }
        let controller = NSViewController::new(mtm);
        controller.setView(&picker);
        let popover = NSPopover::new(mtm);
        popover.setBehavior(NSPopoverBehavior::Transient);
        popover.setContentViewController(Some(&controller));
        popover.setContentSize(picker.frame().size);
        popover.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let at = ns_rect(&view, anchor_or_pointer(window, pick.anchor));
        *delegate.ivars().popover.borrow_mut() = Some(popover.clone());
        keep(delegate.into_super());
        popover.showRelativeToRect_ofView_preferredEdge(at, &view, NSRectEdge::MaxY);
        Ok(())
    }

    struct ShareIvars {
        token: Token,
        /// Owned while it is up (Chromium's `picker_`): AppKit does not keep it.
        _picker: Retained<NSSharingServicePicker>,
        view: Retained<NSView>,
    }

    define_class!(
        // Chromium's SharingServicePicker: the picker's delegate and the chosen service's.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "ParallaxNativeUiSharingServicePicker"]
        #[ivars = ShareIvars]
        struct ShareDelegate;

        unsafe impl NSObjectProtocol for ShareDelegate {}

        unsafe impl NSSharingServicePickerDelegate for ShareDelegate {
            // When the picker is dismissed this is the only method called, with a nil service.
            #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
            fn did_choose(&self, _: &NSSharingServicePicker, service: Option<&NSSharingService>) {
                if service.is_none() {
                    end(self.ivars().token, Outcome::Cancelled);
                }
            }

            #[unsafe(method_id(sharingServicePicker:delegateForSharingService:))]
            fn delegate_for(
                &self,
                _: &NSSharingServicePicker,
                _: &NSSharingService,
            ) -> Option<Retained<ProtocolObject<dyn NSSharingServiceDelegate>>> {
                Some(ProtocolObject::from_retained(self.retain()))
            }
        }

        unsafe impl NSSharingServiceDelegate for ShareDelegate {
            #[unsafe(method(sharingService:didShareItems:))]
            fn did_share(&self, service: &NSSharingService, _: &NSArray) {
                // SAFETY: `description` answers an NSString for every NSObject.
                let description: Retained<NSString> = unsafe { msg_send![service, description] };
                let target = activity_type(&description.to_string()).map(Into::into);
                end(
                    self.ivars().token,
                    Outcome::Done(Answer::Share(ShareOutcome::Shared { target })),
                );
            }

            #[unsafe(method(sharingService:didFailToShareItems:error:))]
            fn did_fail(&self, _: &NSSharingService, _: &NSArray, error: &NSError) {
                let outcome = match error.code() == NSUserCancelledError {
                    true => Outcome::Cancelled,
                    false => Outcome::Failed(Error::Os(error.localizedDescription().to_string())),
                };
                end(self.ivars().token, outcome);
            }

            #[unsafe(method(sharingService:sourceWindowForShareItems:sharingContentScope:))]
            fn source_window(
                &self,
                _: &NSSharingService,
                _: &NSArray,
                _: *mut isize,
            ) -> *mut NSWindow {
                self.ivars()
                    .view
                    .window()
                    .map_or(std::ptr::null_mut(), Retained::autorelease_return)
            }
        }
    );

    /// What the picker offers: the text, the link and the files (RN-macos's items: a string, URLs).
    fn share_items(share: &Share) -> Retained<NSArray> {
        let mut items: Vec<Retained<NSObject>> = Vec::new();
        if let Some(text) = &share.text {
            items.push(NSString::from_str(text).into_super());
        }
        if let Some(url) = share
            .url
            .as_deref()
            .and_then(|url| NSURL::URLWithString(&NSString::from_str(url)))
        {
            items.push(url.into_super());
        }
        for file in &share.files {
            items.push(
                NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy())).into_super(),
            );
        }
        let items: Vec<&AnyObject> = items.iter().map(|item| -> &AnyObject { item }).collect();
        NSArray::from_slice(&items)
    }

    pub(crate) fn share(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        share: Share,
    ) -> Result<(), Error> {
        let mtm = main_thread()?;
        let view = ns_view(window)?;
        let items = share_items(&share);
        if items.is_empty() {
            return Err(Error::Unavailable {
                reason: "nothing to share: no text, link or file".into(),
            });
        }
        // SAFETY: every item is an NSString or an NSURL, both NSPasteboardWriting.
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items)
        };
        let delegate = ShareDelegate::alloc(mtm).set_ivars(ShareIvars {
            token,
            _picker: picker.clone(),
            view: view.clone(),
        });
        // SAFETY: NSObject's `init` on a freshly allocated instance.
        let delegate: Retained<ShareDelegate> = unsafe { msg_send![super(delegate), init] };
        picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let at = ns_rect(&view, anchor_or_pointer(window, share.anchor));
        keep(delegate.into_super());
        deferred(window, cx, move || {
            picker.showRelativeToRect_ofView_preferredEdge(at, &view, NSRectEdge::MinY)
        });
        Ok(())
    }

    struct ColourIvars {
        token: Token,
        /// A change the app made (`setColor:` answering through the action) is not the person's.
        non_user_change: Cell<bool>,
        chosen: Cell<Option<Hsla>>,
    }

    define_class!(
        // Chromium's ColorPanelListener, one per presentation: the panel's target, told when it closes or resigns
        // key (a click back in the app closes it, which answers the last colour chosen).
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "ParallaxNativeUiColorPanelListener"]
        #[ivars = ColourIvars]
        struct ColourListener;

        impl ColourListener {
            #[unsafe(method(windowWillClose:))]
            fn window_will_close(&self, _: &NSNotification) {
                let Some(mtm) = MainThreadMarker::new() else { return };
                let panel = NSColorPanel::sharedColorPanel(mtm);
                // SAFETY: clearing the panel's target and this listener's observations before it is let go.
                unsafe {
                    panel.setTarget(None);
                    NSNotificationCenter::defaultCenter().removeObserver(self);
                }
                let outcome = match self.ivars().chosen.get() {
                    Some(colour) => Outcome::Done(Answer::Colour(colour)),
                    None => Outcome::Cancelled,
                };
                end(self.ivars().token, outcome);
            }

            #[unsafe(method(windowDidResignKey:))]
            fn window_did_resign_key(&self, _: &NSNotification) {
                // Close the colour panel when the person clicks away (`close` sends windowWillClose:).
                if let Some(mtm) = MainThreadMarker::new() {
                    NSColorPanel::sharedColorPanel(mtm).close();
                }
            }

            #[unsafe(method(didChooseColor:))]
            fn did_choose_color(&self, panel: &NSColorPanel) {
                let ivars = self.ivars();
                if ivars.non_user_change.replace(false) {
                    return;
                }
                let mut color = panel.color();
                if color.r#type() == NSColorType::Catalog {
                    // Some colours in the "Developer" palette can't be converted to RGB: ignored.
                    match color.colorUsingColorSpace(&NSColorSpace::genericRGBColorSpace()) {
                        Some(rgb) => color = rgb,
                        None => return,
                    }
                }
                // genericRGB → deviceRGB conversion isn't ignorable: the RGB values the panel shows are wanted.
                if !color.colorSpace().isEqual(Some(&NSColorSpace::genericRGBColorSpace())) {
                    match color.colorUsingColorSpace(&NSColorSpace::deviceRGBColorSpace()) {
                        Some(rgb) => color = rgb,
                        None => return,
                    }
                }
                let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
                // SAFETY: an RGB colour (converted above) answers its four components.
                unsafe { color.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a) };
                ivars.chosen.set(Some(colour(r, g, b, a)));
            }
        }

        unsafe impl NSObjectProtocol for ColourListener {}
    );

    pub(crate) fn pick_colour(token: Token, pick: ColourPick) -> Result<(), Error> {
        let mtm = main_thread()?;
        let listener = ColourListener::alloc(mtm).set_ivars(ColourIvars {
            token,
            non_user_change: Cell::new(false),
            chosen: Cell::new(None),
        });
        // SAFETY: NSObject's `init` on a freshly allocated instance.
        let listener: Retained<ColourListener> = unsafe { msg_send![super(listener), init] };
        let panel = NSColorPanel::sharedColorPanel(mtm);
        let center = NSNotificationCenter::defaultCenter();
        let rgba = Rgba::from(pick.initial);
        let initial = NSColor::colorWithDeviceRed_green_blue_alpha(
            rgba.r.into(),
            rgba.g.into(),
            rgba.b.into(),
            rgba.a.into(),
        );
        // SAFETY: the listener is kept in SHOWN until the panel closes, where it stops observing and is no longer
        // the target; both selectors are its methods taking the notification or the panel.
        unsafe {
            center.addObserver_selector_name_object(
                &listener,
                sel!(windowWillClose:),
                Some(NSWindowWillCloseNotification),
                Some(&panel),
            );
            center.addObserver_selector_name_object(
                &listener,
                sel!(windowDidResignKey:),
                Some(NSWindowDidResignKeyNotification),
                Some(&panel),
            );
            panel.setTarget(Some(&listener));
            panel.setAction(Some(sel!(didChooseColor:)));
        }
        panel.setShowsAlpha(pick.alpha);
        // Chromium's `setColor:` as a non-user change; cleared after, in case the panel sent no action for it.
        listener.ivars().non_user_change.set(true);
        panel.setColor(&initial);
        listener.ivars().non_user_change.set(false);
        keep(listener.into_super());
        panel.makeKeyAndOrderFront(None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use parallax::widgets::jiff::civil::date;

    use super::*;

    #[test]
    fn menu_plan_rows() {
        // (name, items, planned rows, ids in tag order): GPUI Kit's tagging rule.
        let rows = [
            (
                "rows get tags in order",
                vec![
                    NativeMenuItem::new("copy", "Copy"),
                    NativeMenuItem::new("paste", "Paste"),
                ],
                vec![
                    Planned::Choice {
                        title: "Copy".into(),
                        enabled: true,
                        on: false,
                        tag: Some(0),
                    },
                    Planned::Choice {
                        title: "Paste".into(),
                        enabled: true,
                        on: false,
                        tag: Some(1),
                    },
                ],
                vec!["copy", "paste"],
            ),
            (
                "a disabled row has no tag",
                vec![
                    NativeMenuItem::new("a", "A").disabled(true),
                    NativeMenuItem::new("b", "B"),
                ],
                vec![
                    Planned::Choice {
                        title: "A".into(),
                        enabled: false,
                        on: false,
                        tag: None,
                    },
                    Planned::Choice {
                        title: "B".into(),
                        enabled: true,
                        on: false,
                        tag: Some(0),
                    },
                ],
                vec!["b"],
            ),
            (
                "checked is on, unchecked and destructive are plain",
                vec![
                    NativeMenuItem::new("w", "Wrap").checked(true),
                    NativeMenuItem::new("x", "X").checked(false),
                    NativeMenuItem::new("d", "Delete").destructive(),
                ],
                vec![
                    Planned::Choice {
                        title: "Wrap".into(),
                        enabled: true,
                        on: true,
                        tag: Some(0),
                    },
                    Planned::Choice {
                        title: "X".into(),
                        enabled: true,
                        on: false,
                        tag: Some(1),
                    },
                    Planned::Choice {
                        title: "Delete".into(),
                        enabled: true,
                        on: false,
                        tag: Some(2),
                    },
                ],
                vec!["w", "x", "d"],
            ),
            (
                "submenus share the tags",
                vec![
                    NativeMenuItem::new("r", "Rename"),
                    NativeMenuItem::separator(),
                    NativeMenuItem::submenu("Share", vec![NativeMenuItem::new("mail", "Mail")]),
                ],
                vec![
                    Planned::Choice {
                        title: "Rename".into(),
                        enabled: true,
                        on: false,
                        tag: Some(0),
                    },
                    Planned::Separator,
                    Planned::Submenu {
                        title: "Share".into(),
                        rows: vec![Planned::Choice {
                            title: "Mail".into(),
                            enabled: true,
                            on: false,
                            tag: Some(1),
                        }],
                    },
                ],
                vec!["r", "mail"],
            ),
        ];
        for (name, items, want, want_ids) in rows {
            let mut ids = Vec::new();
            assert_eq!(plan(&items, &mut ids), want, "{name}");
            let ids: Vec<&str> = ids.iter().map(MenuItemId::as_str).collect();
            assert_eq!(ids, want_ids, "{name}");
        }
    }

    #[test]
    fn sheet_plan_rows() {
        // (name, actions, tags shown, what dismissing answers): RN-macos leaves the cancel button out; each row
        // keeps its action's own index (RN's skipped index is not copied).
        let rows = [
            (
                "cancel last",
                vec![
                    AlertButton::new("Save"),
                    AlertButton::destructive("Delete"),
                    AlertButton::cancel("Cancel"),
                ],
                vec![0, 1],
                Some(2),
            ),
            (
                "cancel first: later rows keep their index",
                vec![
                    AlertButton::cancel("Cancel"),
                    AlertButton::new("Save"),
                    AlertButton::new("Copy"),
                ],
                vec![1, 2],
                Some(0),
            ),
            ("no cancel", vec![AlertButton::new("Save")], vec![0], None),
        ];
        for (name, actions, want_tags, want_cancel) in rows {
            let (planned, cancel) = sheet_plan(&actions);
            let tags: Vec<isize> = planned
                .iter()
                .filter_map(|row| match row {
                    Planned::Choice { tag, .. } => *tag,
                    _ => None,
                })
                .collect();
            assert_eq!(tags, want_tags, "{name}");
            assert_eq!(cancel, want_cancel, "{name}");
        }
    }

    #[test]
    fn date_rows() {
        let initial = date(2026, 12, 3).at(9, 30, 0, 0);
        let chosen = date(2027, 1, 15).at(18, 45, 0, 0);
        let at = seconds(chosen).expect("in range");
        // (mode, flags, answer when `chosen` is picked)
        let rows = [
            (DateMode::Date, 0x00e0, date(2027, 1, 15).at(9, 30, 0, 0)),
            (DateMode::Time, 0x000c, date(2026, 12, 3).at(18, 45, 0, 0)),
            (DateMode::DateTime, 0x00ec, chosen),
        ];
        for (mode, flags, want) in rows {
            assert_eq!(elements(mode), flags, "{mode:?} flags");
            assert_eq!(picked(mode, initial, at), Some(want), "{mode:?} answer");
        }
        assert_eq!(
            seconds(date(1970, 1, 1).at(0, 0, 0, 0)),
            Some(0.0),
            "the epoch, in GMT"
        );
        assert_eq!(
            picked(DateMode::DateTime, initial, at + 0.75),
            Some(chosen),
            "fractions dropped"
        );
    }

    #[test]
    fn colour_rows() {
        // (name, panel components, answer): Chromium's 8-bit rounding.
        let rows = [
            (
                "opaque blue",
                (0.231, 0.51, 0.965, 1.0),
                Rgba {
                    r: 59. / 255.,
                    g: 130. / 255.,
                    b: 246. / 255.,
                    a: 1.,
                },
            ),
            (
                "half alpha",
                (1.0, 0.0, 0.0, 0.5),
                Rgba {
                    r: 1.,
                    g: 0.,
                    b: 0.,
                    a: 128. / 255.,
                },
            ),
            (
                "out of range clamps",
                (1.2, -0.1, 0.0, 1.0),
                Rgba {
                    r: 1.,
                    g: 0.,
                    b: 0.,
                    a: 1.,
                },
            ),
        ];
        for (name, (r, g, b, a), want) in rows {
            assert_eq!(colour(r, g, b, a), Hsla::from(want), "{name}");
        }
    }

    #[test]
    fn activity_type_rows() {
        // (description, activity type): RN-macos's `\[com.apple.share.*\]` rule.
        let rows = [
            (
                "<NSSharingService: 0x6000 [com.apple.share.Mail.compose]>",
                Some("com.apple.share.Mail.compose"),
            ),
            (
                "<NSSharingService: 0x6000 [com.apple.share.AirDrop.send]>",
                Some("com.apple.share.AirDrop.send"),
            ),
            ("<NSSharingService: 0x6000 [com.example.other]>", None),
            ("no brackets", None),
        ];
        for (description, want) in rows {
            assert_eq!(activity_type(description).as_deref(), want, "{description}");
        }
    }
}
