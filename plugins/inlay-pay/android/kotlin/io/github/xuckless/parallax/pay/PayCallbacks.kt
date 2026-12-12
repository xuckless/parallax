package io.github.xuckless.parallax.pay

import android.os.Handler
import android.os.Looper
import com.google.android.gms.wallet.PaymentData
import com.google.android.gms.wallet.callback.BasePaymentDataCallbacks
import com.google.android.gms.wallet.callback.BasePaymentDataCallbacksService
import com.google.android.gms.wallet.callback.OnCompleteListener
import com.google.android.gms.wallet.callback.PaymentAuthorizationResult
import org.json.JSONObject

/** Google Pay binds it while its sheet is open, so that the sheet waits for the app's server: `finish_payment`'s other end. */
class PayCallbacks : BasePaymentDataCallbacksService() {
    override fun createPaymentDataCallbacks() = object : BasePaymentDataCallbacks() {
        override fun onPaymentAuthorized(data: PaymentData?, answer: OnCompleteListener<PaymentAuthorizationResult>) {
            Handler(Looper.getMainLooper()).post {
                // None when Android ended the app under the sheet: what asked for the payment is gone.
                val button = PayButtonInlay.paying
                if (button == null || data == null) answer.answer(false) else button.authorized(data, answer)
            }
        }
    }
}

internal fun OnCompleteListener<PaymentAuthorizationResult>.answer(taken: Boolean) {
    val result = JSONObject().put("transactionState", if (taken) "SUCCESS" else "ERROR")
    if (!taken) {
        result.put(
            "error",
            JSONObject()
                .put("reason", "PAYMENT_DATA_INVALID")
                .put("message", "")
                .put("intent", "PAYMENT_AUTHORIZATION"),
        )
    }
    complete(PaymentAuthorizationResult.fromJson(result.toString()))
}
