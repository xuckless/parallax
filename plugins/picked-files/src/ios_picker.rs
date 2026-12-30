// The delegate ports expo/expo packages/expo-document-picker/ios/DocumentPickingDelegate.swift and the presentation
// DocumentPickerModule.swift (`createDocumentPicker`) @ 2868d361d10c (expo-document-picker@58.0.5), Copyright (c)
// 2015-present 650 Industries, Inc. (aka Expo), MIT, see LICENSE-EXPO, through this repo's Rust port of them
// (patches/0130-ios-document-picker.patch); `content_types` is its `toUTType` (patches/0128). Finding the controller to
// present on ports facebook/react-native React/Base/RCTUtils.mm (`RCTPresentedViewController`) @ v0.88.1, Copyright (c)
// Meta Platforms, Inc. and affiliates, MIT, see LICENSE-REACT-NATIVE.
//! The iPhone's document picker, opening the originals (`asCopy:NO`): GPUI's own prompt answers copies.

use std::cell::RefCell;

use futures_channel::oneshot;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString, NSURL};
use objc2_ui_kit::{
    UIAdaptivePresentationControllerDelegate, UIDocumentPickerDelegate,
    UIDocumentPickerViewController, UIPresentationController, UIView,
};
use objc2_uniform_type_identifiers::UTType;
use parallax::gpui::{PathFilter, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{Error, PickLocations};

/// The picked URLs; none when cancelled.
type Answer = oneshot::Sender<Vec<Retained<NSURL>>>;

thread_local! {
    /// The last picker and its delegate: UIKit holds delegates weakly. Main thread only.
    static PICKER: RefCell<Option<(Retained<UIDocumentPickerViewController>, Retained<Delegate>)>> =
        const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxPickedFilesDelegate"]
    #[ivars = RefCell<Option<Answer>>]
    struct Delegate;

    // SAFETY: NSObjectProtocol has no requirements of its own.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the methods have the protocol's signatures.
    unsafe impl UIDocumentPickerDelegate for Delegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn did_pick(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            self.finish(urls.to_vec());
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn was_cancelled(&self, _picker: &UIDocumentPickerViewController) {
            self.finish(Vec::new());
        }
    }

    // SAFETY: the method has the protocol's signature.
    unsafe impl UIAdaptivePresentationControllerDelegate for Delegate {
        #[unsafe(method(presentationControllerDidDismiss:))]
        fn did_dismiss(&self, _controller: &UIPresentationController) {
            self.finish(Vec::new());
        }
    }
);

impl Delegate {
    fn new(answer: Answer, mtm: MainThreadMarker) -> Retained<Self> {
        let this: Allocated<Self> = Self::alloc(mtm);
        let this = this.set_ivars(RefCell::new(Some(answer)));
        // SAFETY: NSObject's designated initializer on a freshly allocated object.
        unsafe { msg_send![super(this), init] }
    }

    fn finish(&self, urls: Vec<Retained<NSURL>>) {
        if let Some(answer) = self.ivars().borrow_mut().take() {
            // Fails only when the app dropped the task.
            answer.send(urls).ok();
        }
    }
}

/// The UTTypes the filters name (a folder pick names `public.folder` instead); any item with none, or with none the OS
/// knows (an empty list greys out every file).
fn content_types(filters: &[PathFilter]) -> Retained<NSArray<UTType>> {
    const ANY_ITEM: &str = "public.item";
    const MIME_WILDCARDS: [(&str, &str); 5] = [
        ("*/*", ANY_ITEM),
        ("image/*", "public.image"),
        ("video/*", "public.movie"),
        ("audio/*", "public.audio"),
        ("text/*", "public.text"),
    ];
    let identified = |identifier: &str| UTType::typeWithIdentifier(&NSString::from_str(identifier));
    let mut types: Vec<Retained<UTType>> = Vec::new();
    for filter in filters {
        types.extend(filter.extensions.iter().filter_map(|extension| {
            UTType::typeWithFilenameExtension(&NSString::from_str(extension))
        }));
        types.extend(filter.mime.iter().filter_map(|mime| {
            match MIME_WILDCARDS
                .iter()
                .find(|(wildcard, _)| *wildcard == mime.as_ref())
            {
                Some((_, identifier)) => identified(identifier),
                None => UTType::typeWithMIMEType(&NSString::from_str(mime)),
            }
        }));
    }
    if types.is_empty() {
        types.extend(identified(ANY_ITEM));
    }
    NSArray::from_retained_slice(&types)
}

pub(super) fn present(
    folder: bool,
    pick: &PickLocations,
    window: &Window,
) -> Result<oneshot::Receiver<Vec<Retained<NSURL>>>, Error> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| Error::Os("the picker opens from the main thread".into()))?;
    if let Some((picker, delegate)) = PICKER.take()
        && delegate.ivars().borrow().is_some()
    {
        if picker.presentingViewController().is_some() {
            PICKER.set(Some((picker, delegate)));
            return Err(Error::Os("a picker is already open".into()));
        }
        // It went with the window it was on, without a word.
        delegate.finish(Vec::new());
    }
    let handle = HasWindowHandle::window_handle(window).map_err(|_| Error::NotAvailable)?;
    let RawWindowHandle::UiKit(handle) = handle.as_raw() else {
        return Err(Error::NotAvailable);
    };
    // SAFETY: GPUI's own view, alive as long as the window borrowed here, on the main thread.
    let view: &UIView = unsafe { handle.ui_view.cast::<UIView>().as_ref() };
    let mut presenter = view
        .window()
        .and_then(|window| window.rootViewController())
        .ok_or(Error::NotAvailable)?;
    while let Some(presented) = presenter.presentedViewController() {
        if presented.isBeingDismissed() {
            break;
        }
        presenter = presented;
    }
    // UIKit refuses with only a log line, and the picker would never answer.
    if presenter.isBeingPresented() || presenter.transitionCoordinator().is_some() {
        return Err(Error::Os(
            "another sheet is still opening or closing".into(),
        ));
    }

    let types = match folder {
        true => NSArray::from_retained_slice(
            UTType::typeWithIdentifier(&NSString::from_str("public.folder")).as_slice(),
        ),
        false => content_types(&pick.filters),
    };
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
        UIDocumentPickerViewController::alloc(mtm),
        &types,
        false,
    );
    picker.setAllowsMultipleSelection(pick.multiple);
    let (send, answer) = oneshot::channel();
    let delegate = Delegate::new(send, mtm);
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    if let Some(presentation) = picker.presentationController() {
        // SAFETY: `PICKER` keeps the delegate until the next picker, longer than this presentation.
        unsafe { presentation.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
    }
    PICKER.set(Some((picker.clone(), delegate)));
    presenter.presentViewController_animated_completion(&picker, true, None);
    Ok(answer)
}
