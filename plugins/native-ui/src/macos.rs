// Ported from:
// - longbridge/gpui-kit crates/component/src/native_menu/macos.rs (`MenuTarget`, `run_menu`, `build_menu`,
//   `ns_view_ptr`: an NSMenu popped up at a point from a deferred task, rows tagged by index) @ 57db94a. Apache-2.0,
//   see third_party/gpui-kit/LICENSE.
// - microsoft/react-native-macos packages/react-native/React/CoreModules/RCTActionSheetManager.mm
//   (`sharingService:didShareItems:`'s activity type; its desktop action sheet rule is alert.rs's `desktop_sheet`,
//   shown here as an NSMenu) @ react-native-macos@0.83.0. Copyright (c) Meta Platforms, Inc. and affiliates. MIT,
//   see third_party/react-native/LICENSE.
// - chromium/src content/app_shim_remote_cocoa/sharing_service_picker.mm (`SharingServicePicker`: the picker's and
//   the chosen service's delegate, a nil service is a cancel, NSUserCancelledError too, a 1×1 rect at the pointer)
//   and components/remote_cocoa/app_shim/color_panel_bridge.mm (`ColorPanelListener`: NSColorPanel's target, the
//   non-user change flag, catalog colours through generic RGB, the panel closed when it resigns key) @
//   159.0.8154.59. Copyright 2019, 2021 The Chromium Authors. BSD-3-Clause, see third_party/chromium/LICENSE.
//
// Dropped (ledgers say more): GPUI Kit's menu icons and action dispatch (rows answer the presentation's token);
// RN's callbacks map, excluded activities and subject; Chromium's mojo plumbing, file staging and the colour
// panel's never-freed singleton (one listener per presentation). Added (glue, no port source): NSDatePicker in a
// transient NSPopover (RN-macos has no date picker), the action sheet's dismissal answering its Cancel action.

//! macOS's own UI for the items upstream GPUI has none for (docs/native-ui-macos.md): popup, context and action-sheet
//! menus (NSMenu), the date picker (NSDatePicker in an NSPopover), the share picker (NSSharingServicePicker) and
//! the colour panel (NSColorPanel). The menu bar, NSAlert and the file panels are upstream GPUI's.

// The pure rules below decide for the AppKit shell (macOS only) and its tests.
#[cfg(any(target_os = "macos", test))]
use crate::DateMode;

/// Date mode → NSDatePickerElementFlags (YearMonthDay 0x00e0, HourMinute 0x000c). Exhaustive: a new mode is a
/// compile error here.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn elements(mode: DateMode) -> usize {
    const YEAR_MONTH_DAY: usize = 0x00e0;
    const HOUR_MINUTE: usize = 0x000c;
    match mode {
        DateMode::Date => YEAR_MONTH_DAY,
        DateMode::Time => HOUR_MINUTE,
        DateMode::DateTime => YEAR_MONTH_DAY | HOUR_MINUTE,
    }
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
        AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message,
        define_class, msg_send, sel,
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
    use parallax::gpui::{AnyWindowHandle, App, Bounds, Pixels, Point, Rgba, Window, px, size};
    use parallax::widgets::jiff::civil::DateTime;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use super::{activity_type, elements};
    use crate::alert::desktop_sheet;
    use crate::colour::from_components;
    use crate::date::{from_utc_millis, utc_millis};
    use crate::menu::{Row, plan};
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{
        ActionSheet, ColourPick, DateMode, DatePick, Error, MenuItemId, NativeMenuItem, Share,
        ShareOutcome,
    };

    /// A presentation's AppKit object (a delegate or target), held by the presentation slot until the presentation
    /// ends: AppKit holds delegates and targets weakly, so something must own it (`pending::hold`). When it goes,
    /// `detach` unhooks it from AppKit (an end the OS did not report: the window closed), and the release waits for
    /// the current autorelease pool, since the end often runs inside the object's own method.
    struct Kept<T: Message> {
        object: Retained<T>,
        detach: fn(&T),
    }

    impl<T: Message> Drop for Kept<T> {
        fn drop(&mut self) {
            (self.detach)(&self.object);
            let _ = Retained::autorelease_ptr(self.object.clone());
        }
    }

    fn main_thread() -> Result<MainThreadMarker, Error> {
        MainThreadMarker::new().ok_or_else(|| {
            Error::Os("a bug in parallax-native-ui: AppKit UI off the main thread".into())
        })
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

        // SAFETY: NSObjectProtocol has no required methods; the class is an NSObject subclass.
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

    /// The plan's rows as an NSMenu; a row's command is its tag.
    fn build_menu(rows: &[Row], target: &MenuTarget, mtm: MainThreadMarker) -> Retained<NSMenu> {
        let menu = NSMenu::new(mtm);
        // Rows are configured explicitly, so AppKit's automatic enabling is off.
        menu.setAutoenablesItems(false);
        for row in rows {
            match row {
                Row::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
                Row::Choice {
                    title,
                    enabled,
                    checked,
                    command,
                } => {
                    let item = NSMenuItem::new(mtm);
                    item.setTitle(&NSString::from_str(title));
                    item.setEnabled(*enabled);
                    item.setState(isize::from(*checked));
                    if let Some(tag) = command.and_then(|c| isize::try_from(c).ok()) {
                        item.setTag(tag);
                        // SAFETY: the target outlives the menu's tracking loop (`run_menu` owns both).
                        unsafe { item.setTarget(Some(target as &AnyObject)) };
                        // SAFETY: `menuItemClicked:` is MenuTarget's method, taking the sender.
                        unsafe { item.setAction(Some(sel!(menuItemClicked:))) };
                    }
                    menu.addItem(&item);
                }
                Row::Submenu {
                    title,
                    enabled,
                    rows,
                } => {
                    let item = NSMenuItem::new(mtm);
                    item.setTitle(&NSString::from_str(title));
                    item.setEnabled(*enabled);
                    item.setSubmenu(Some(&build_menu(rows, target, mtm)));
                    menu.addItem(&item);
                }
            }
        }
        menu
    }

    /// An action sheet's title above its rows. RN-macos's `presentMenu` names the NSMenu with it, which AppKit never
    /// draws on a pop-up menu; here it is a section header (macOS 14), else a disabled row.
    fn header(title: &str, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
        let title = NSString::from_str(title);
        if NSMenuItem::class().responds_to(sel!(sectionHeaderWithTitle:)) {
            // SAFETY: AppKit's class method (macOS 14) taking a string and returning a new item.
            return unsafe { msg_send![NSMenuItem::class(), sectionHeaderWithTitle: &*title] };
        }
        let item = NSMenuItem::new(mtm);
        item.setTitle(&title);
        item.setEnabled(false);
        item
    }

    /// Shows the menu at `at` and blocks until it closes: the chosen row's command, or `None`.
    fn run_menu(
        view: &NSView,
        title: Option<&str>,
        rows: &[Row],
        at: Point<Pixels>,
    ) -> Option<usize> {
        let mtm = MainThreadMarker::new()?;
        let target = MenuTarget::new(mtm);
        let menu = build_menu(rows, &target, mtm);
        if let Some(title) = title {
            menu.insertItem_atIndex(&header(title, mtm), 0);
        }
        menu.popUpMenuPositioningItem_atLocation_inView(None, ns_point(view, at), Some(view));
        usize::try_from(target.ivars().selected.get()).ok()
    }

    pub(crate) fn popup_menu(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        (at, items): (Point<Pixels>, Vec<NativeMenuItem>),
    ) -> Result<(), Error> {
        let view = ns_view(window)?;
        let mut ids: Vec<MenuItemId> = Vec::new();
        let rows = plan(&items, &mut ids);
        deferred(window, cx, move || {
            let chosen =
                run_menu(&view, None, &rows, at).and_then(|command| ids.get(command).cloned());
            pending::finish(token, Outcome::chosen(chosen.map(Answer::MenuItem)));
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
        let (at, rows, cancel) = desktop_sheet(&sheet, window.mouse_position());
        let title = sheet.title.or(sheet.message);
        deferred(window, cx, move || {
            let chosen = run_menu(&view, title.as_deref(), &rows, at).or(cancel);
            pending::finish(token, Outcome::chosen(chosen.map(Answer::Index)));
        });
        Ok(())
    }

    struct DateIvars {
        token: Token,
        mode: DateMode,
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

        // SAFETY: NSObjectProtocol has no required methods; the class is an NSObject subclass.
        unsafe impl NSObjectProtocol for DateDelegate {}

        // SAFETY: the class implements the protocol's methods with the signatures objc2 checks.
        unsafe impl NSPopoverDelegate for DateDelegate {
            #[unsafe(method(popoverDidClose:))]
            fn popover_did_close(&self, _: &NSNotification) {
                let ivars = self.ivars();
                ivars.popover.borrow_mut().take();
                // Fractions of a second are dropped: the picker shows whole minutes.
                let picked = ivars
                    .chosen
                    .get()
                    .and_then(|seconds| from_utc_millis(seconds.floor() as i64 * 1000))
                    .map(|at| ivars.mode.merge(ivars.initial, at));
                pending::finish(ivars.token, Outcome::chosen(picked.map(Answer::Date)));
            }
        }
    );

    /// A civil date-time as an NSDate. The picker runs in GMT, so the civil value shows and comes back unchanged
    /// whatever the Mac's time zone.
    fn ns_date(at: DateTime) -> Option<Retained<NSDate>> {
        utc_millis(at).map(|ms| NSDate::dateWithTimeIntervalSince1970(ms as f64 / 1000.))
    }

    pub(crate) fn pick_date(
        token: Token,
        window: &mut Window,
        _: &mut App,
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
        // SAFETY: the delegate is held by the presentation until the popover closes; `dateChanged:` takes the
        // sender.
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
        pending::hold(
            token,
            Kept {
                object: delegate,
                // Still shown when the presentation ended another way (its window closed): close it.
                detach: |delegate: &DateDelegate| {
                    let shown = delegate.ivars().popover.borrow_mut().take();
                    if let Some(popover) = shown {
                        popover.close();
                    }
                },
            },
        );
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

        // SAFETY: NSObjectProtocol has no required methods; the class is an NSObject subclass.
        unsafe impl NSObjectProtocol for ShareDelegate {}

        // SAFETY: the class implements the protocol's methods with the signatures objc2 checks.
        unsafe impl NSSharingServicePickerDelegate for ShareDelegate {
            // When the picker is dismissed this is the only method called, with a nil service.
            #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
            fn did_choose(&self, _: &NSSharingServicePicker, service: Option<&NSSharingService>) {
                if service.is_none() {
                    pending::finish(self.ivars().token, Outcome::Cancelled);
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

        // SAFETY: the class implements the protocol's methods with the signatures objc2 checks.
        unsafe impl NSSharingServiceDelegate for ShareDelegate {
            #[unsafe(method(sharingService:didShareItems:))]
            fn did_share(&self, service: &NSSharingService, _: &NSArray) {
                // SAFETY: `description` answers an NSString for every NSObject.
                let description: Retained<NSString> = unsafe { msg_send![service, description] };
                let target = activity_type(&description.to_string()).map(Into::into);
                pending::finish(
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
                pending::finish(self.ivars().token, outcome);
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
        // The picker's delegate is weak and AppKit closes the picker itself: nothing to unhook.
        pending::hold(
            token,
            Kept {
                object: delegate,
                detach: |_: &ShareDelegate| {},
            },
        );
        deferred(window, cx, move || {
            picker.showRelativeToRect_ofView_preferredEdge(at, &view, NSRectEdge::MinY)
        });
        Ok(())
    }

    struct ColourIvars {
        token: Token,
        /// A change the app made (`setColor:` answering through the action) is not the person's.
        non_user_change: Cell<bool>,
        chosen: Cell<Option<parallax::gpui::Hsla>>,
        /// The panel is closing (its `windowWillClose:` ran): nothing left to unhook or close.
        closed: Cell<bool>,
    }

    /// Stops `listener` being the panel's target and observer; closes the panel unless it is closing already.
    fn unhook_colour(listener: &ColourListener) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let panel = NSColorPanel::sharedColorPanel(mtm);
        // SAFETY: clearing the panel's target and this listener's observations before it is let go.
        unsafe {
            panel.setTarget(None);
            NSNotificationCenter::defaultCenter().removeObserver(listener);
        }
        if !listener.ivars().closed.replace(true) {
            panel.close();
        }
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
                self.ivars().closed.set(true);
                unhook_colour(self);
                let chosen = self.ivars().chosen.get().map(Answer::Colour);
                pending::finish(self.ivars().token, Outcome::chosen(chosen));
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
                ivars.chosen.set(Some(from_components(r, g, b, a)));
            }
        }

        // SAFETY: NSObjectProtocol has no required methods; the class is an NSObject subclass.
        unsafe impl NSObjectProtocol for ColourListener {}
    );

    pub(crate) fn pick_colour(
        token: Token,
        _: &mut Window,
        _: &mut App,
        pick: ColourPick,
    ) -> Result<(), Error> {
        let mtm = main_thread()?;
        let listener = ColourListener::alloc(mtm).set_ivars(ColourIvars {
            token,
            non_user_change: Cell::new(false),
            chosen: Cell::new(None),
            closed: Cell::new(false),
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
        // SAFETY: the listener is held by the presentation until it ends, when `unhook_colour` stops it observing
        // and being the target; both selectors are its methods taking the notification or the panel.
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
        pending::hold(
            token,
            Kept {
                object: listener,
                detach: unhook_colour,
            },
        );
        panel.makeKeyAndOrderFront(None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_rows() {
        // (mode, NSDatePickerElementFlags)
        let rows = [
            (DateMode::Date, 0x00e0),
            (DateMode::Time, 0x000c),
            (DateMode::DateTime, 0x00ec),
        ];
        for (mode, flags) in rows {
            assert_eq!(elements(mode), flags, "{mode:?}");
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
