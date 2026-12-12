// Ported from peterferguson/react-native-passkeys @ v0.4.2 (4a95249a3870c0fae713c685918138f612ff4354):
// ios/PasskeyOptions.swift, ios/Shared.swift (the options), ios/PasskeyResponses.swift (the responses),
// ios/PublicKey.swift (`getPublicKey`). Copyright (c) 2023-present Peter Ferguson. MIT, see
// third_party/react-native-passkeys/LICENSE.
//
// Dropped (the ledger says more): extensions, the CBOR decoder (ciborium's here). Changed: `publicKey` is the key as
// WebAuthn defines it (a SubjectPublicKeyInfo), not the bare point; `authenticatorData` and `publicKeyAlgorithm`,
// which WebAuthn requires, are filled.

//! WebAuthn's JSON, for the targets whose API takes and gives bytes: Apple, Windows, and browsers without
//! `parseCreationOptionsFromJSON` and `toJSON`.

use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use ciborium::Value;
#[cfg(not(target_family = "wasm"))]
use serde::de::DeserializeOwned;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Error;

/// Written without padding, as WebAuthn says; read with or without it, as servers differ.
const BASE64URL: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new()
        .with_encode_padding(false)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Bytes as WebAuthn's `Base64URLString`.
pub(crate) struct Base64Url(pub(crate) Vec<u8>);

impl<'de> Deserialize<'de> for Base64Url {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        match BASE64URL.decode(text) {
            Ok(bytes) => Ok(Self(bytes)),
            Err(_) => Err(D::Error::custom("not base64url")),
        }
    }
}

impl Serialize for Base64Url {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64URL.encode(&self.0))
    }
}

/// `PublicKeyCredentialCreationOptionsJSON`. WebAuthn has a client ignore a value it doesn't know, so its enumerations
/// stay strings here and each target looks them up.
#[cfg(not(target_family = "wasm"))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreationOptions {
    pub(crate) rp: RelyingParty,
    pub(crate) user: User,
    pub(crate) challenge: Base64Url,
    pub(crate) pub_key_cred_params: Vec<CredentialParameters>,
    pub(crate) exclude_credentials: Option<Vec<CredentialDescriptor>>,
    pub(crate) authenticator_selection: Option<AuthenticatorSelection>,
    pub(crate) attestation: Option<String>,
}

#[cfg(not(target_family = "wasm"))]
#[derive(Deserialize)]
pub(crate) struct RelyingParty {
    /// Optional only for a page, which has a domain of its own.
    pub(crate) id: String,
    #[cfg(windows)]
    pub(crate) name: String,
}

#[cfg(not(target_family = "wasm"))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct User {
    pub(crate) id: Base64Url,
    pub(crate) name: String,
    #[cfg(windows)]
    pub(crate) display_name: String,
}

#[cfg(not(target_family = "wasm"))]
#[derive(Deserialize)]
pub(crate) struct CredentialParameters {
    pub(crate) alg: i32,
}

#[cfg(not(target_family = "wasm"))]
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AuthenticatorSelection {
    pub(crate) authenticator_attachment: Option<String>,
    #[cfg(windows)]
    pub(crate) resident_key: Option<String>,
    #[cfg(windows)]
    pub(crate) require_resident_key: Option<bool>,
    pub(crate) user_verification: Option<String>,
}

#[cfg(not(target_family = "wasm"))]
#[derive(Deserialize)]
pub(crate) struct CredentialDescriptor {
    pub(crate) id: Base64Url,
    #[cfg(windows)]
    pub(crate) transports: Option<Vec<String>>,
}

/// `PublicKeyCredentialRequestOptionsJSON`.
#[cfg(not(target_family = "wasm"))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RequestOptions {
    pub(crate) challenge: Base64Url,
    /// Optional only for a page, as [`RelyingParty::id`].
    pub(crate) rp_id: String,
    pub(crate) allow_credentials: Option<Vec<CredentialDescriptor>>,
    pub(crate) user_verification: Option<String>,
}

/// Options from their JSON.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn parse<T: DeserializeOwned>(options_json: &str) -> Result<T, Error> {
    serde_json::from_str(options_json).map_err(Error::refused)
}

/// What both responses have around their `response`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicKeyCredential<R> {
    id: Base64Url,
    raw_id: Base64Url,
    response: R,
    client_extension_results: ClientExtensionResults,
    r#type: &'static str,
}

/// Always `{}`: these targets do no extensions (docs/passkeys.md).
#[derive(Serialize)]
struct ClientExtensionResults {}

impl<R: Serialize> PublicKeyCredential<R> {
    fn json(credential_id: Vec<u8>, response: R) -> Result<String, Error> {
        serde_json::to_string(&Self {
            id: Base64Url(credential_id.clone()),
            raw_id: Base64Url(credential_id),
            response,
            client_extension_results: ClientExtensionResults {},
            r#type: "public-key",
        })
        .map_err(|error| Error::Failed(error.to_string()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticatorAttestationResponse {
    #[serde(rename = "clientDataJSON")]
    client_data_json: Base64Url,
    authenticator_data: Base64Url,
    transports: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    public_key: Option<Base64Url>,
    public_key_algorithm: i64,
    attestation_object: Base64Url,
}

/// `RegistrationResponseJSON`, from what the authenticator gave.
pub(crate) fn registration_response(
    credential_id: Vec<u8>,
    client_data_json: Vec<u8>,
    attestation_object: Vec<u8>,
    transports: Vec<String>,
) -> Result<String, Error> {
    let attested = attested_credential(&attestation_object)
        .ok_or_else(|| Error::Failed("the attestation object is malformed".into()))?;
    PublicKeyCredential::json(
        credential_id,
        AuthenticatorAttestationResponse {
            client_data_json: Base64Url(client_data_json),
            authenticator_data: Base64Url(attested.authenticator_data),
            transports,
            public_key: attested.public_key.map(Base64Url),
            public_key_algorithm: attested.algorithm,
            attestation_object: Base64Url(attestation_object),
        },
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticatorAssertionResponse {
    #[serde(rename = "clientDataJSON")]
    client_data_json: Base64Url,
    authenticator_data: Base64Url,
    signature: Base64Url,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_handle: Option<Base64Url>,
}

/// `AuthenticationResponseJSON`, from what the authenticator gave. An empty `user_handle` is none.
pub(crate) fn authentication_response(
    credential_id: Vec<u8>,
    client_data_json: Vec<u8>,
    authenticator_data: Vec<u8>,
    signature: Vec<u8>,
    user_handle: Vec<u8>,
) -> Result<String, Error> {
    PublicKeyCredential::json(
        credential_id,
        AuthenticatorAssertionResponse {
            client_data_json: Base64Url(client_data_json),
            authenticator_data: Base64Url(authenticator_data),
            signature: Base64Url(signature),
            user_handle: (!user_handle.is_empty()).then_some(Base64Url(user_handle)),
        },
    )
}

struct AttestedCredential {
    authenticator_data: Vec<u8>,
    /// COSE's number for the key's algorithm.
    algorithm: i64,
    /// As a SubjectPublicKeyInfo, for ES256 only; WebAuthn lets a client leave out a key it can't write that way.
    public_key: Option<Vec<u8>>,
}

/// DER of a P-256 SubjectPublicKeyInfo up to the point's x (RFC 5480): the algorithm, the curve, "uncompressed".
const P256_KEY_HEADER: [u8; 27] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00, 0x04,
];

/// COSE's ES256 (ECDSA on P-256), the one algorithm Apple's passkeys have.
pub(crate) const ES256: i32 = -7;

/// react-native-passkeys' `getPublicKey`: the attestation object's authenticator data and the key in it. `None` when
/// malformed.
fn attested_credential(attestation_object: &[u8]) -> Option<AttestedCredential> {
    let attestation: Value = ciborium::from_reader(attestation_object).ok()?;
    let authenticator_data = map_entry(&attestation, &"authData".into())?.as_bytes()?;
    // - skip the RP ID hash (32 bytes), the flags (1), the counter (4) and the AAGUID (16)
    let (length, rest) = authenticator_data.get(53..)?.split_first_chunk::<2>()?;
    // skip reading credentialId (variable length measured above)
    let key = rest.get(usize::from(u16::from_be_bytes(*length))..)?;
    let key: Value = ciborium::from_reader(key).ok()?;
    let algorithm = i64::try_from(map_entry(&key, &3.into())?.as_integer()?).ok()?;
    let coordinate = |label: i32| map_entry(&key, &label.into())?.as_bytes();
    let public_key = match (
        algorithm == i64::from(ES256),
        coordinate(-2),
        coordinate(-3),
    ) {
        (true, Some(x), Some(y)) => Some([&P256_KEY_HEADER, x.as_slice(), y.as_slice()].concat()),
        _ => None,
    };
    Some(AttestedCredential {
        authenticator_data: authenticator_data.clone(),
        algorithm,
        public_key,
    })
}

fn map_entry<'a>(map: &'a Value, key: &Value) -> Option<&'a Value> {
    let (_, value) = map.as_map()?.iter().find(|(entry, _)| entry == key)?;
    Some(value)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    #![allow(clippy::unwrap_used)] // tests may unwrap (AGENTS.md, Errors)

    use serde_json::json;

    use super::*;

    const CREDENTIAL: [u8; 4] = [0xfb, 0xff, 0xfe, 1];

    #[test]
    fn creation_options_are_read_as_webauthn_writes_them() {
        let options = |changed: serde_json::Value| {
            let mut options = json!({
                "rp": { "id": "example.com", "name": "Example" },
                "user": { "id": "-__-AQ", "name": "ada", "displayName": "Ada" },
                "challenge": "-__-AQ",
                "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }],
            });
            for (key, value) in changed.as_object().into_iter().flatten() {
                options[key] = value.clone();
            }
            options.to_string()
        };
        // (name, the option that differs, whether it is taken). Servers differ in padding, and a client ignores an
        // enumeration's value it doesn't know.
        #[rustfmt::skip]
        let rows = [
            ("only what is required", json!({}), true),
            ("padded base64url", json!({ "challenge": "-__-AQ==" }), true),
            ("a key this client doesn't know", json!({ "extensions": { "credProps": true } }), true),
            ("a value this client doesn't know", json!({ "attestation": "someday" }), true),
            ("plain base64", json!({ "challenge": "+//+AQ" }), false),
            ("no domain", json!({ "rp": { "name": "Example" } }), false),
            ("no challenge", json!({ "challenge": null }), false),
        ];
        for (name, changed, taken) in rows {
            match parse::<CreationOptions>(&options(changed)) {
                Ok(read) => {
                    assert!(taken, "{name}");
                    assert_eq!(read.challenge.0, CREDENTIAL, "{name}");
                    assert_eq!(read.user.id.0, CREDENTIAL, "{name}");
                }
                Err(error) => {
                    assert!(!taken, "{name}: {error}");
                    assert!(
                        matches!(error, Error::OptionsRefused { .. }),
                        "{name}: {error}"
                    );
                }
            }
        }
    }

    /// An attestation object for `key`, its authenticator data laid out as WebAuthn's section 6.1 says.
    fn attestation(key: &[(i32, Value)]) -> (Vec<u8>, Vec<u8>) {
        let cbor = |value: &Value| {
            let mut bytes = Vec::new();
            ciborium::into_writer(value, &mut bytes).unwrap();
            bytes
        };
        let key = key
            .iter()
            .map(|(label, value)| ((*label).into(), value.clone()));
        let key = cbor(&Value::Map(key.collect()));
        let data = [[7; 53].as_slice(), &[0, 4], &CREDENTIAL, &key].concat();
        let object = Value::Map(vec![
            ("fmt".into(), "none".into()),
            ("attStmt".into(), Value::Map(Vec::new())),
            ("authData".into(), Value::Bytes(data.clone())),
        ]);
        (cbor(&object), data)
    }

    #[test]
    fn a_registration_carries_the_key_in_its_attestation() {
        let coordinate = |byte: u8| Value::Bytes(vec![byte; 32]);
        let p256 = [
            (1, 2.into()),
            (3, ES256.into()),
            (-1, 1.into()),
            (-2, coordinate(1)),
            (-3, coordinate(2)),
        ];
        let rsa = [(1, 3.into()), (3, (-257).into())];
        // What `openssl ec -pubout -outform DER` writes before a P-256 point, and the point.
        let spki = [
            b"\x30\x59\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01".as_slice(),
            b"\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x03\x42\x00\x04",
            &[1; 32],
            &[2; 32],
        ]
        .concat();
        // (name, the key, its algorithm, the public key given)
        let rows = [
            ("ES256", p256.as_slice(), -7, Some(spki)),
            ("another algorithm gives no key", &rsa, -257, None),
        ];
        for (name, key, algorithm, public_key) in rows {
            let (object, data) = attestation(key);
            let mut response = json!({
                "clientDataJSON": "e30",
                "authenticatorData": Base64Url(data),
                "transports": ["internal"],
                "publicKeyAlgorithm": algorithm,
                "attestationObject": Base64Url(object.clone()),
            });
            if let Some(key) = public_key {
                response["publicKey"] = json!(Base64Url(key));
            }
            let transports = vec!["internal".to_string()];
            let written =
                registration_response(CREDENTIAL.into(), b"{}".into(), object, transports).unwrap();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&written).unwrap(),
                json!({
                    "id": "-__-AQ",
                    "rawId": "-__-AQ",
                    "type": "public-key",
                    "clientExtensionResults": {},
                    "response": response,
                }),
                "{name}"
            );
        }
    }

    #[test]
    fn a_malformed_attestation_is_an_error() {
        let (whole, _) = attestation(&[(3, ES256.into())]);
        let (no_algorithm, _) = attestation(&[]);
        let rows = [
            ("nothing", Vec::new()),
            ("cut off", whole[..whole.len() / 2].to_vec()),
            ("a key without its algorithm", no_algorithm),
        ];
        for (name, object) in rows {
            let answer = registration_response(CREDENTIAL.into(), Vec::new(), object, Vec::new());
            assert!(
                matches!(answer, Err(Error::Failed(_))),
                "{name}: {answer:?}"
            );
        }
    }

    #[test]
    fn a_sign_in_names_the_person_only_when_the_authenticator_did() {
        let rows = [
            ("a user handle", CREDENTIAL.to_vec(), Some("-__-AQ")),
            ("none", Vec::new(), None),
        ];
        for (name, user_handle, written) in rows {
            let answer = authentication_response(
                CREDENTIAL.into(),
                b"{}".into(),
                vec![1],
                vec![2],
                user_handle,
            )
            .unwrap();
            let mut response =
                json!({ "clientDataJSON": "e30", "authenticatorData": "AQ", "signature": "Ag" });
            if let Some(handle) = written {
                response["userHandle"] = json!(handle);
            }
            let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
            assert_eq!(answer["response"], response, "{name}");
        }
    }
}
