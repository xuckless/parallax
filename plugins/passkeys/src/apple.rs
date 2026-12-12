// Ported from:
// - peterferguson/react-native-passkeys ios/ReactNativePasskeysModule.swift (`preparePlatformRegistrationRequest`,
//   `preparePlatformAssertionRequest`) and ios/PasskeyDelegate.swift @ v0.4.2
//   (4a95249a3870c0fae713c685918138f612ff4354). Copyright (c) 2023-present Peter Ferguson. MIT, see
//   third_party/react-native-passkeys/LICENSE.
// - f-23/react-native-passkey ios/Passkey.swift (`endRequest`, `handleErrorCode`) @ v3.7.1
//   (d10c6126d072a619816bae29189fec171698e422). Copyright (c) 2022 mtrx0. MIT, see
//   third_party/react-native-passkey/LICENSE.
//
// Dropped (the ledgers say more): security keys, extensions, the biometrics check. Changed: the sheet is anchored to
// GPUI's window, not the app's key one; Swift to Rust over objc2, one file for iOS and macOS.

//! iOS and macOS: `ASAuthorizationController` with the platform's passkey provider, over GPUI's window.

use std::cell::Cell;
use std::future::Future;

use futures_channel::oneshot;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_authentication_services::*;
use objc2_foundation::{NSArray, NSData, NSError, NSString};
use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::webauthn_json::{
    CreationOptions, CredentialDescriptor, ES256, RequestOptions, authentication_response, parse,
    registration_response,
};
use crate::{Error, Sheet};

type Answer = Result<String, Error>;

/// Every iOS and macOS Parallax runs on has the provider (iOS 15, macOS 12).
pub(crate) fn sheet_is_supported() -> bool {
    true
}

pub(crate) fn show_sheet(
    sheet: Sheet,
    options_json: &str,
    window: &Window,
) -> Result<impl Future<Output = Answer> + use<>, Error> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| Error::Failed("passkeys need the main thread".into()))?;
    let request = match sheet {
        Sheet::CreatePasskey => registration_request(parse(options_json)?)?,
        Sheet::SignIn => assertion_request(parse(options_json)?),
    };
    let (send, answer) = oneshot::channel();
    let delegate = PasskeyDelegate::new(mtm, send, os_window(window)?);
    // SAFETY: an `init` of a fresh allocation with an array of requests, as the initializer takes.
    let controller = unsafe {
        ASAuthorizationController::initWithAuthorizationRequests(
            ASAuthorizationController::alloc(),
            &NSArray::from_retained_slice(&[request]),
        )
    };
    let open = OpenSheet {
        controller,
        delegate,
    };
    // SAFETY: both are held weakly, and `open` keeps the delegate until it has taken it off the controller.
    unsafe {
        open.controller
            .setDelegate(Some(ProtocolObject::from_ref(&*open.delegate)));
        open.controller
            .setPresentationContextProvider(Some(ProtocolObject::from_ref(&*open.delegate)));
        open.controller.performRequests();
    }
    Ok(async move {
        let answer = answer.await;
        drop(open);
        answer.unwrap_or(Err(Error::CancelledByPerson))
    })
}

/// The controller and the delegate it holds only weakly, while the sheet is up.
struct OpenSheet {
    controller: Retained<ASAuthorizationController>,
    delegate: Retained<PasskeyDelegate>,
}

/// react-native-passkey's `endRequest`: "the delegate is detached first", then the sheet closes if it is still up.
impl Drop for OpenSheet {
    fn drop(&mut self) {
        // SAFETY: plain setters and a `cancel` on a live controller, on the main thread its future runs on; `cancel` is
        // missing before macOS 13, where the sheet stays until the person closes it.
        unsafe {
            self.controller.setDelegate(None);
            self.controller.setPresentationContextProvider(None);
            if self.delegate.ivars().answer.take().is_some()
                && self.controller.respondsToSelector(sel!(cancel))
            {
                self.controller.cancel();
            }
        }
    }
}

/// The `UIWindow` or `NSWindow` GPUI's view is in: the sheet's anchor.
fn os_window(window: &Window) -> Result<Retained<NSObject>, Error> {
    let no_window = || Error::Failed("the app's window is gone".into());
    let handle = HasWindowHandle::window_handle(window).map_err(|_| no_window())?;
    let view = match handle.as_raw() {
        RawWindowHandle::UiKit(handle) => handle.ui_view,
        RawWindowHandle::AppKit(handle) => handle.ns_view,
        _ => return Err(no_window()),
    };
    // SAFETY: the handle's view is GPUI's live UIView or NSView; both answer `window` with their window or nil.
    let os_window: Option<Retained<NSObject>> =
        unsafe { msg_send![view.cast::<NSObject>().as_ref(), window] };
    os_window.ok_or_else(no_window)
}

fn provider(relying_party: &str) -> Retained<ASAuthorizationPlatformPublicKeyCredentialProvider> {
    // SAFETY: an `init` of a fresh allocation with a string, as the initializer takes.
    unsafe {
        ASAuthorizationPlatformPublicKeyCredentialProvider::initWithRelyingPartyIdentifier(
            ASAuthorizationPlatformPublicKeyCredentialProvider::alloc(),
            &NSString::from_str(relying_party),
        )
    }
}

/// react-native-passkeys' `preparePlatformRegistrationRequest`.
fn registration_request(
    options: CreationOptions,
) -> Result<Retained<ASAuthorizationRequest>, Error> {
    let selection = options.authenticator_selection.unwrap_or_default();
    if selection.authenticator_attachment.as_deref() == Some("cross-platform") {
        return Err(Error::refused(
            "a security key (authenticatorAttachment \"cross-platform\") is not a passkey here",
        ));
    }
    // WebAuthn: an empty list means ES256 and RS256.
    let algorithms = options.pub_key_cred_params;
    if !algorithms.is_empty() && algorithms.iter().all(|parameters| parameters.alg != ES256) {
        return Err(Error::refused(
            "Apple's passkeys are ES256 (-7), which pubKeyCredParams doesn't have",
        ));
    }
    // SAFETY: the calls take what their signatures say; `setExcludedCredentials:` (an array of these descriptors, iOS
    // 17.4 and macOS 14.4) is asked for first.
    unsafe {
        let request = provider(&options.rp.id)
            .createCredentialRegistrationRequestWithChallenge_name_userID(
                &NSData::with_bytes(&options.challenge.0),
                &NSString::from_str(&options.user.name),
                &NSData::with_bytes(&options.user.id.0),
            );
        if let Some(preference) = user_verification(selection.user_verification.as_deref()) {
            request.setUserVerificationPreference(preference);
        }
        if let Some(kind) = attestation_kind(options.attestation.as_deref()) {
            request.setAttestationPreference(kind);
        }
        let excluded = options.exclude_credentials.unwrap_or_default();
        if !excluded.is_empty() && request.respondsToSelector(sel!(setExcludedCredentials:)) {
            let _: () = msg_send![&*request, setExcludedCredentials: &*descriptors(&excluded)];
        }
        Ok(request.into_super())
    }
}

/// react-native-passkeys' `preparePlatformAssertionRequest`.
fn assertion_request(options: RequestOptions) -> Retained<ASAuthorizationRequest> {
    // SAFETY: the calls take what their signatures say.
    unsafe {
        let request = provider(&options.rp_id).createCredentialAssertionRequestWithChallenge(
            &NSData::with_bytes(&options.challenge.0),
        );
        if let Some(preference) = user_verification(options.user_verification.as_deref()) {
            request.setUserVerificationPreference(preference);
        }
        let allowed = options.allow_credentials.unwrap_or_default();
        if !allowed.is_empty() {
            request.setAllowedCredentials(&descriptors(&allowed));
        }
        request.into_super()
    }
}

/// `UserVerificationRequirement` → Apple's; one WebAuthn doesn't know is left to the OS.
fn user_verification(requirement: Option<&str>) -> Option<&'static NSString> {
    // SAFETY: constants of the linked framework, there since iOS 15 and macOS 12.
    unsafe {
        match requirement? {
            "discouraged" => {
                ASAuthorizationPublicKeyCredentialUserVerificationPreferenceDiscouraged
            }
            "preferred" => ASAuthorizationPublicKeyCredentialUserVerificationPreferencePreferred,
            "required" => ASAuthorizationPublicKeyCredentialUserVerificationPreferenceRequired,
            _ => None,
        }
    }
}

/// `AttestationConveyancePreference` → Apple's, as [`user_verification`].
fn attestation_kind(preference: Option<&str>) -> Option<&'static NSString> {
    // SAFETY: constants of the linked framework, there since iOS 15 and macOS 12.
    unsafe {
        match preference? {
            "none" => ASAuthorizationPublicKeyCredentialAttestationKindNone,
            "indirect" => ASAuthorizationPublicKeyCredentialAttestationKindIndirect,
            "direct" => ASAuthorizationPublicKeyCredentialAttestationKindDirect,
            "enterprise" => ASAuthorizationPublicKeyCredentialAttestationKindEnterprise,
            _ => None,
        }
    }
}

fn descriptors(
    credentials: &[CredentialDescriptor],
) -> Retained<NSArray<ASAuthorizationPlatformPublicKeyCredentialDescriptor>> {
    let descriptors: Vec<_> = credentials
        .iter()
        // SAFETY: an `init` of a fresh allocation with data, as the initializer takes.
        .map(|credential| unsafe {
            ASAuthorizationPlatformPublicKeyCredentialDescriptor::initWithCredentialID(
                ASAuthorizationPlatformPublicKeyCredentialDescriptor::alloc(),
                &NSData::with_bytes(&credential.id.0),
            )
        })
        .collect();
    NSArray::from_retained_slice(&descriptors)
}

struct PasskeyDelegateIvars {
    /// Taken by the first answer, so a request has one.
    answer: Cell<Option<oneshot::Sender<Answer>>>,
    anchor: Retained<NSObject>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class has no Drop of its own.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = PasskeyDelegateIvars]
    struct PasskeyDelegate;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for PasskeyDelegate {}

    // SAFETY: the method has the protocol's signature.
    unsafe impl ASAuthorizationControllerPresentationContextProviding for PasskeyDelegate {
        #[unsafe(method_id(presentationAnchorForAuthorizationController:))]
        fn presentation_anchor(&self, _: &ASAuthorizationController) -> Retained<NSObject> {
            self.ivars().anchor.clone()
        }
    }

    // SAFETY: the methods have the protocol's signatures.
    unsafe impl ASAuthorizationControllerDelegate for PasskeyDelegate {
        #[unsafe(method(authorizationController:didCompleteWithError:))]
        fn did_complete_with_error(&self, _: &ASAuthorizationController, error: &NSError) {
            self.answer(Err(request_error(error)));
        }

        #[unsafe(method(authorizationController:didCompleteWithAuthorization:))]
        fn did_complete_with_authorization(
            &self,
            _: &ASAuthorizationController,
            authorization: &ASAuthorization,
        ) {
            self.answer(response(authorization));
        }
    }
);

impl PasskeyDelegate {
    fn new(
        mtm: MainThreadMarker,
        answer: oneshot::Sender<Answer>,
        anchor: Retained<NSObject>,
    ) -> Retained<Self> {
        let this: Allocated<Self> = Self::alloc(mtm);
        let this = this.set_ivars(PasskeyDelegateIvars {
            answer: Cell::new(Some(answer)),
            anchor,
        });
        // SAFETY: NSObject's `init`, on a fresh allocation whose ivars are set.
        unsafe { msg_send![super(this), init] }
    }

    fn answer(&self, answer: Answer) {
        if let Some(send) = self.ivars().answer.take() {
            // The request may have ended already; then nobody waits for this.
            let _ = send.send(answer);
        }
    }
}

/// react-native-passkeys' `authorizationController(controller:didCompleteWithAuthorization:)`.
fn response(authorization: &ASAuthorization) -> Answer {
    // SAFETY: plain getters on the live authorization and its credential, whose class is checked before its own.
    unsafe {
        let credential = authorization.credential();
        let credential: &AnyObject = credential.as_ref();
        if let Some(credential) =
            credential.downcast_ref::<ASAuthorizationPlatformPublicKeyCredentialRegistration>()
        {
            let attestation = credential
                .rawAttestationObject()
                .ok_or_else(|| Error::Failed("the OS gave no attestation object".into()))?;
            return registration_response(
                credential.credentialID().to_vec(),
                credential.rawClientDataJSON().to_vec(),
                attestation.to_vec(),
                // What Safari answers: a passkey works on this device, and from it on another one.
                vec!["hybrid".into(), "internal".into()],
            );
        }
        if let Some(credential) =
            credential.downcast_ref::<ASAuthorizationPlatformPublicKeyCredentialAssertion>()
        {
            return authentication_response(
                credential.credentialID().to_vec(),
                credential.rawClientDataJSON().to_vec(),
                credential.rawAuthenticatorData().to_vec(),
                credential.signature().to_vec(),
                credential.userID().to_vec(),
            );
        }
    }
    Err(Error::Failed(
        "the OS answered with another kind of credential".into(),
    ))
}

/// react-native-passkey's `handleErrorCode`. 1004 is every other failure too, so a missing domain link is told by its
/// words ("Application with identifier … is not associated with domain …"); they stay in the error either way.
fn request_error(error: &NSError) -> Error {
    /// "Your Apple app site association is not properly configured" (react-native-passkeys' `NotConfigured`).
    const NOT_CONFIGURED: isize = 4004;

    let why = error.localizedDescription().to_string();
    match ASAuthorizationError(error.code()) {
        ASAuthorizationError::Canceled => Error::CancelledByPerson,
        ASAuthorizationError::MatchedExcludedCredential => Error::OptionsRefused { why },
        // No iCloud Keychain, no passcode.
        ASAuthorizationError::DeviceNotConfiguredForPasskeyCreation => {
            Error::NotSupportedOnThisTarget
        }
        ASAuthorizationError(NOT_CONFIGURED) => Error::AppNotLinkedToDomain { why },
        _ if why.contains("not associated with domain") => Error::AppNotLinkedToDomain { why },
        _ => Error::Failed(why),
    }
}
