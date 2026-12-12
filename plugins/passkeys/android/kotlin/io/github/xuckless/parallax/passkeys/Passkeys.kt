// Ported from:
// - peterferguson/react-native-passkeys android/src/main/java/expo/modules/passkeys/ReactNativePasskeysModule.kt (`create`,
//   `get`) @ v0.4.2 (4a95249a3870c0fae713c685918138f612ff4354). Copyright (c) 2023-present Peter Ferguson. MIT, see
//   third_party/react-native-passkeys/LICENSE.
// - f-23/react-native-passkey android/src/main/java/com/reactnativepasskey/PasskeyModule.kt
//   (`handleRegistrationException`, `handleAuthenticationException`, `mapDomError`) @ v3.7.1
//   (d10c6126d072a619816bae29189fec171698e422). Copyright (c) 2022 mtrx0. MIT, see
//   third_party/react-native-passkey/LICENSE.
//
// Dropped (the ledgers say more): the modules' Gson round trip (the JSON passes as it is), restore credentials, the
// Signal API, the timeout. Changed: CredentialManager's callback API instead of coroutines, so the answer comes on the
// main thread and a CancellationSignal closes the sheet; errors carry WebAuthn's names (src/error.rs).

package io.github.xuckless.parallax.passkeys

import android.app.Activity
import android.os.CancellationSignal
import androidx.credentials.CreateCredentialResponse
import androidx.credentials.CreatePublicKeyCredentialRequest
import androidx.credentials.CreatePublicKeyCredentialResponse
import androidx.credentials.CredentialManager
import androidx.credentials.CredentialManagerCallback
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetCredentialResponse
import androidx.credentials.GetPublicKeyCredentialOption
import androidx.credentials.PublicKeyCredential
import androidx.credentials.exceptions.CreateCredentialCancellationException
import androidx.credentials.exceptions.CreateCredentialException
import androidx.credentials.exceptions.CreateCredentialNoCreateOptionException
import androidx.credentials.exceptions.CreateCredentialProviderConfigurationException
import androidx.credentials.exceptions.CreateCredentialUnsupportedException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import androidx.credentials.exceptions.GetCredentialUnsupportedException
import androidx.credentials.exceptions.NoCredentialException
import androidx.credentials.exceptions.domerrors.AbortError
import androidx.credentials.exceptions.domerrors.ConstraintError
import androidx.credentials.exceptions.domerrors.DataError
import androidx.credentials.exceptions.domerrors.DomError
import androidx.credentials.exceptions.domerrors.EncodingError
import androidx.credentials.exceptions.domerrors.InvalidStateError
import androidx.credentials.exceptions.domerrors.NotAllowedError
import androidx.credentials.exceptions.domerrors.NotSupportedError
import androidx.credentials.exceptions.domerrors.SecurityError
import androidx.credentials.exceptions.domerrors.TimeoutError
import androidx.credentials.exceptions.publickeycredential.CreatePublicKeyCredentialDomException
import androidx.credentials.exceptions.publickeycredential.GetPublicKeyCredentialDomException

/**
 * One passkey request. `reply` is Rust's (src/android.rs): `answer` gives it back once and zeroes it, so 0 is an
 * answered request. Main thread only.
 */
internal class PasskeyRequest(private var reply: Long) {
    private val cancellationSignal = CancellationSignal()

    fun createPasskey(activity: Activity, optionsJson: String) = guarded {
        CredentialManager.create(activity).createCredentialAsync(
            activity,
            CreatePublicKeyCredentialRequest(optionsJson),
            cancellationSignal,
            activity.mainExecutor,
            object : CredentialManagerCallback<CreateCredentialResponse, CreateCredentialException> {
                override fun onResult(result: CreateCredentialResponse) =
                    answer(null, (result as? CreatePublicKeyCredentialResponse)?.registrationResponseJson)

                override fun onError(e: CreateCredentialException) =
                    answer(registrationErrorName(e), e.errorMessage?.toString() ?: e.type)
            },
        )
    }

    fun signInWithPasskey(activity: Activity, optionsJson: String) = guarded {
        CredentialManager.create(activity).getCredentialAsync(
            activity,
            GetCredentialRequest(listOf(GetPublicKeyCredentialOption(optionsJson))),
            cancellationSignal,
            activity.mainExecutor,
            object : CredentialManagerCallback<GetCredentialResponse, GetCredentialException> {
                override fun onResult(result: GetCredentialResponse) =
                    answer(null, (result.credential as? PublicKeyCredential)?.authenticationResponseJson)

                override fun onError(e: GetCredentialException) =
                    answer(authenticationErrorName(e), e.errorMessage?.toString() ?: e.type)
            },
        )
    }

    /** Closes the sheet of a request without an answer. CredentialManager then stays silent, so the answer is ours. */
    fun cancel() {
        if (reply == 0L) return
        cancellationSignal.cancel()
        answer("AbortError", null)
    }

    /** Options the request classes refuse throw; Rust gets every end as an answer. */
    private fun guarded(show: () -> Unit) {
        try {
            show()
        } catch (e: IllegalArgumentException) {
            answer("DataError", e.message)
        } catch (e: Exception) {
            answer("UnknownError", e.toString())
        }
    }

    private fun answer(errorName: String?, text: String?) {
        if (reply == 0L) return
        val once = reply
        reply = 0
        nativeAnswer(once, errorName, text)
    }

    private external fun nativeAnswer(reply: Long, errorName: String?, text: String?)
}

/** The names are src/error.rs' table. */
private fun registrationErrorName(e: CreateCredentialException): String = when (e) {
    is CreatePublicKeyCredentialDomException -> domErrorName(e.domError)
    is CreateCredentialCancellationException -> "AbortError"
    // No credential provider offered to create a passkey: no Google account signed in, or no provider installed at all.
    is CreateCredentialNoCreateOptionException,
    is CreateCredentialProviderConfigurationException,
    is CreateCredentialUnsupportedException -> "NoProvider"
    else -> e.type
}

private fun authenticationErrorName(e: GetCredentialException): String = when (e) {
    is GetPublicKeyCredentialDomException -> domErrorName(e.domError)
    is GetCredentialCancellationException -> "AbortError"
    is NoCredentialException -> "NoCredential"
    is GetCredentialProviderConfigurationException,
    is GetCredentialUnsupportedException -> "NoProvider"
    else -> e.type
}

/** By class, not by its name: R8 renames classes. */
private fun domErrorName(domError: DomError): String = when (domError) {
    is InvalidStateError -> "InvalidStateError"
    is SecurityError -> "SecurityError"
    is ConstraintError -> "ConstraintError"
    // WebAuthn uses NotAllowedError as the (deliberately ambiguous) signal for a user-aborted/cancelled ceremony. The
    // Credential Manager / FIDO2 provider surfaces a Back-button cancel as GetPublicKeyCredentialDomException(NotAllowedError)
    // rather than GetCredentialCancellationException, so treat it as a cancellation.
    is NotAllowedError -> "NotAllowedError"
    is TimeoutError -> "TimeoutError"
    is AbortError -> "AbortError"
    is DataError -> "DataError"
    is EncodingError -> "EncodingError"
    is NotSupportedError -> "NotSupportedError"
    else -> domError.type
}
