// The fallback (`decode_fields`, `response_json`) is ported from peterferguson/react-native-passkeys
// src/ReactNativePasskeysModule.web.ts @ v0.4.2 (4a95249a3870c0fae713c685918138f612ff4354). Copyright (c) 2023-present
// Peter Ferguson. MIT, see third_party/react-native-passkeys/LICENSE. Dropped: extensions, which only browsers with
// WebAuthn's own JSON functions get.

//! The web: `navigator.credentials`, with the browser's own JSON functions where it has them (Chrome 129, Firefox 119,
//! Safari 18.4) and WebAuthn's JSON by hand elsewhere.

use std::future::Future;

use js_sys::{Array, Function, JSON, Object, Promise, Reflect, Uint8Array};
use parallax::gpui::Window;
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as ValueError, StringDeserializer};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::AbortController;

use crate::webauthn_json::{Base64Url, authentication_response, registration_response};
use crate::{Error, Sheet};

pub(crate) fn sheet_is_supported() -> bool {
    credential_class().is_some()
}

/// The page's `PublicKeyCredential`, missing without WebAuthn (or off https).
fn credential_class() -> Option<Function> {
    let class = Reflect::get(web_sys::window()?.as_ref(), &"PublicKeyCredential".into());
    class.ok()?.dyn_into().ok()
}

pub(crate) fn show_sheet(
    sheet: Sheet,
    options_json: &str,
    _window: &Window,
) -> Result<impl Future<Output = Result<String, Error>> + use<>, Error> {
    let (Some(class), Some(window)) = (credential_class(), web_sys::window()) else {
        return Err(Error::NotSupportedOnThisTarget);
    };
    let open = OpenSheet(AbortController::new().map_err(js_error)?);
    // Called here and not in the future: the browser wants the person's click still on the stack.
    let promise = request(sheet, options_json, &class, &window, &open).map_err(js_error)?;
    Ok(async move {
        let _open = open;
        let credential = JsFuture::from(promise).await.map_err(js_error)?;
        response_json(sheet, &credential)
    })
}

/// The browser's sheet while it is up.
struct OpenSheet(AbortController);

impl Drop for OpenSheet {
    fn drop(&mut self) {
        // Does nothing to a request that has its answer.
        self.0.abort();
    }
}

fn request(
    sheet: Sheet,
    options_json: &str,
    class: &Function,
    window: &web_sys::Window,
    open: &OpenSheet,
) -> Result<Promise, JsValue> {
    let parser = match sheet {
        Sheet::CreatePasskey => "parseCreationOptionsFromJSON",
        Sheet::SignIn => "parseRequestOptionsFromJSON",
    };
    let options = JSON::parse(options_json)?;
    let options = match Reflect::get(class, &parser.into())?.dyn_into::<Function>() {
        Ok(parse) => parse.call1(class, &options)?,
        Err(_) => decode_fields(options)?,
    };
    let container = Object::new();
    Reflect::set(&container, &"publicKey".into(), &options)?;
    Reflect::set(&container, &"signal".into(), &open.0.signal())?;
    let credentials = window.navigator().credentials();
    match sheet {
        Sheet::CreatePasskey => credentials.create_with_options(container.unchecked_ref()),
        Sheet::SignIn => credentials.get_with_options(container.unchecked_ref()),
    }
}

/// WebAuthn's options with each base64url field as bytes, in a browser without `parse…OptionsFromJSON`.
fn decode_fields(options: JsValue) -> Result<JsValue, JsValue> {
    let decode = |owner: &JsValue, field: &str| -> Result<(), JsValue> {
        let Some(text) = Reflect::get(owner, &field.into())?.as_string() else {
            // The browser names the missing field.
            return Ok(());
        };
        let text: StringDeserializer<ValueError> = text.into_deserializer();
        let bytes = Base64Url::deserialize(text)
            .map_err(|error| js_sys::TypeError::new(&format!("{field}: {error}")))?;
        Reflect::set(owner, &field.into(), &Uint8Array::from(&*bytes.0))?;
        Ok(())
    };
    decode(&options, "challenge")?;
    let user = Reflect::get(&options, &"user".into())?;
    if user.is_object() {
        decode(&user, "id")?;
    }
    for list in ["excludeCredentials", "allowCredentials"] {
        let list = Reflect::get(&options, &list.into())?;
        for credential in list.dyn_into::<Array>().unwrap_or_default() {
            decode(&credential, "id")?;
        }
    }
    Ok(options)
}

/// The credential's own `toJSON`, or the same JSON by hand.
fn response_json(sheet: Sheet, credential: &JsValue) -> Result<String, Error> {
    let get = |owner: &JsValue, field: &str| Reflect::get(owner, &field.into()).map_err(js_error);
    if !credential.is_object() {
        return Err(Error::Failed("the browser gave no credential".into()));
    }
    if let Ok(to_json) = get(credential, "toJSON")?.dyn_into::<Function>() {
        let json = to_json.call0(credential).map_err(js_error)?;
        return Ok(JSON::stringify(&json).map_err(js_error)?.into());
    }
    let response = get(credential, "response")?;
    // `null` (a sign-in without a user handle) is an empty buffer.
    let bytes = |owner: &JsValue, field: &str| -> Result<Vec<u8>, Error> {
        Ok(Uint8Array::new(&get(owner, field)?).to_vec())
    };
    let credential_id = bytes(credential, "rawId")?;
    let client_data_json = bytes(&response, "clientDataJSON")?;
    match sheet {
        Sheet::CreatePasskey => {
            let transports = match get(&response, "getTransports")?.dyn_into::<Function>() {
                Ok(transports) => transports.call0(&response).map_err(js_error)?,
                Err(_) => JsValue::NULL,
            };
            let transports = transports.dyn_into::<Array>().unwrap_or_default();
            registration_response(
                credential_id,
                client_data_json,
                bytes(&response, "attestationObject")?,
                transports
                    .iter()
                    .filter_map(|one| one.as_string())
                    .collect(),
            )
        }
        Sheet::SignIn => authentication_response(
            credential_id,
            client_data_json,
            bytes(&response, "authenticatorData")?,
            bytes(&response, "signature")?,
            bytes(&response, "userHandle")?,
        ),
    }
}

/// A `DOMException` or a JavaScript error: both have a `name` and a `message`.
fn js_error(error: JsValue) -> Error {
    let error: js_sys::Error = error.unchecked_into();
    Error::from_webauthn_name(&String::from(error.name()), error.message().into())
}
