// Google Pay's button and its sheet: docs/inlay-media-android.md.
// Google's replacement for AutoResolveHelper needs an AndroidX Activity.
@file:Suppress("DEPRECATION")

package io.github.xuckless.parallax.pay

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.IntentSender
import android.content.res.Configuration
import android.view.View
import android.widget.FrameLayout
import com.google.android.gms.common.api.ApiException
import com.google.android.gms.common.api.CommonStatusCodes
import com.google.android.gms.common.api.ResolvableApiException
import com.google.android.gms.common.api.Status
import com.google.android.gms.wallet.AutoResolveHelper
import com.google.android.gms.wallet.IsReadyToPayRequest
import com.google.android.gms.wallet.PaymentData
import com.google.android.gms.wallet.PaymentDataRequest
import com.google.android.gms.wallet.PaymentsClient
import com.google.android.gms.wallet.Wallet
import com.google.android.gms.wallet.WalletConstants
import com.google.android.gms.wallet.button.ButtonConstants
import com.google.android.gms.wallet.button.ButtonOptions
import com.google.android.gms.wallet.button.PayButton
import com.google.android.gms.wallet.callback.OnCompleteListener
import com.google.android.gms.wallet.callback.PaymentAuthorizationResult
import io.github.xuckless.parallax.ParallaxActivity
import io.github.xuckless.parallax.ParallaxActivityHost
import org.json.JSONException

private val TYPES: Map<PayButtonText, Int> = mapOf(
    PayButtonText.Plain to ButtonConstants.ButtonType.PLAIN,
    PayButtonText.Buy to ButtonConstants.ButtonType.BUY,
    PayButtonText.Checkout to ButtonConstants.ButtonType.CHECKOUT,
    PayButtonText.Donate to ButtonConstants.ButtonType.DONATE,
    PayButtonText.Subscribe to ButtonConstants.ButtonType.SUBSCRIBE,
    PayButtonText.Book to ButtonConstants.ButtonType.BOOK,
)

/** Ours alone among the request codes an Activity gets back (docs/plugins-android.md). */
private const val PAY = 5211

/** Material's for a disabled control: Google's button has no such look. */
private const val DISABLED = 0.38f

/** The payment sheet. One at a time in an app, as Google's is. */
private sealed interface Sheet {
    object Closed : Sheet

    object Open : Sheet

    /** The person has paid; the sheet waits for the app's server. */
    class Authorized(val answer: OnCompleteListener<PaymentAuthorizationResult>) : Sheet

    /** The server took it; the sheet is closing. */
    object Paid : Sheet
}

class PayButtonInlay(context: Context) : PayButtonInlayBase(context), ParallaxActivity.ActivityResultListener {
    override val view = object : FrameLayout(context) {
        /** Dark mode, and the language of the button's words. */
        override fun onConfigurationChanged(configuration: Configuration) {
            super.onConfigurationChanged(configuration)
            // Before its first props there is none to draw again.
            if (childCount == 0) return
            redraws = true
            propsChanged()
        }
    }

    private var redraws = true
    private var asks = true
    private var sheet: Sheet = Sheet.Closed

    /** Where the sheet's result comes back: the Activity may be another app's. */
    private val activityHost by lazy { ParallaxActivityHost.of(context as Activity) }

    init {
        // A prototype only measures: it is never attached, so it never asks Google anything.
        view.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(view: View) = ask()

            override fun onViewDetachedFromWindow(view: View) {}
        })
    }

    // Props.

    override fun setRequest(request: PaymentRequest) {
        redraws = true
        asks = true
    }

    override fun setButtonText(buttonText: PayButtonText) {
        redraws = true
    }

    override fun setButtonColor(buttonColor: PayButtonColor) {
        redraws = true
    }

    override fun setCornerRadius(cornerRadius: Double) {
        redraws = true
    }

    override fun propsChanged() {
        if (redraws) draw()
        redraws = false
        val button = view.getChildAt(0)
        button.isEnabled = props.enabled
        button.alpha = if (props.enabled) 1f else DISABLED
        if (view.isAttachedToWindow) ask()
    }

    /** Google's button takes its options once, so others make another. */
    private fun draw() {
        val resources = context.resources
        val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        val black = when (props.buttonColor) {
            PayButtonColor.Automatic -> !night
            PayButtonColor.Black -> true
            PayButtonColor.White -> false
        }
        val button = PayButton(context)
        button.initialize(
            ButtonOptions.newBuilder()
                .setButtonType(TYPES.getValue(props.buttonText))
                .setButtonTheme(if (black) ButtonConstants.ButtonTheme.DARK else ButtonConstants.ButtonTheme.LIGHT)
                .setCornerRadius((props.cornerRadius * resources.displayMetrics.density).toInt())
                .setAllowedPaymentMethods(allowedPaymentMethods(props.request).toString())
                .build(),
        )
        button.setOnClickListener { pay() }
        view.removeAllViews()
        view.addView(button)
    }

    private fun client(): PaymentsClient {
        val environment =
            when (props.request.googlePayTestEnvironment) {
                true -> WalletConstants.ENVIRONMENT_TEST
                false -> WalletConstants.ENVIRONMENT_PRODUCTION
            }
        return Wallet.getPaymentsClient(context, Wallet.WalletOptions.Builder().setEnvironment(environment).build())
    }

    private fun ask() {
        if (!asks) return
        asks = false
        val asked = props.request
        client().isReadyToPay(IsReadyToPayRequest.fromJson(isReadyToPayRequest(asked).toString()))
            .addOnCompleteListener { task ->
                // A failure is a device without Google Play services.
                if (asked == props.request && !(task.isSuccessful && task.result)) sendWalletUnavailableEvent()
            }
    }

    // The sheet.

    private fun pay() {
        // Google's button hands the tap to a view inside it, which `isEnabled` doesn't reach.
        if (!props.enabled) return
        if (sheet != Sheet.Closed || paying != null) return
        val request = try {
            PaymentDataRequest.fromJson(paymentDataRequest(props.request).toString())
        } catch (error: JSONException) {
            return sendPaymentFailedEvent("google_pay_gateway_parameters_json is not JSON: ${error.message}")
        }
        sheet = Sheet.Open
        paying = this
        activityHost.addActivityResultListener(this)
        client().loadPaymentData(request).addOnCompleteListener { task ->
            if (paying != this) return@addOnCompleteListener
            when (val error = task.exception) {
                null -> paid(task.result)
                // The sheet itself, an Activity of Google's.
                is ResolvableApiException -> try {
                    activityHost.startIntentSenderForResult(error.resolution.intentSender, PAY)
                } catch (gone: IntentSender.SendIntentException) {
                    failed(Status(CommonStatusCodes.INTERNAL_ERROR, gone.message))
                }
                else -> failed((error as? ApiException)?.status ?: Status(CommonStatusCodes.INTERNAL_ERROR, error.message))
            }
        }
    }

    /** [PayCallbacks]'s, on the main thread. */
    internal fun authorized(data: PaymentData, answer: OnCompleteListener<PaymentAuthorizationResult>) {
        sheet = Sheet.Authorized(answer)
        sendPaymentAuthorizedEvent(data.toJson())
    }

    override fun finishPayment(value: Boolean) {
        val authorized = sheet as? Sheet.Authorized ?: return
        // After a refusal the sheet stays, for another card.
        sheet = if (value) Sheet.Paid else Sheet.Open
        authorized.answer.answer(value)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        if (requestCode != PAY) return false
        when (resultCode) {
            Activity.RESULT_OK -> paid(data?.let(PaymentData::getFromIntent))
            else -> failed(AutoResolveHelper.getStatusFromIntent(data) ?: Status(CommonStatusCodes.CANCELED))
        }
        return true
    }

    private fun paid(data: PaymentData?) {
        // Told already, through [authorized], unless this Play services does not wait for an answer.
        val untold = sheet == Sheet.Open
        close()
        if (untold && data != null) sendPaymentAuthorizedEvent(data.toJson())
    }

    private fun failed(status: Status) {
        close()
        if (status.isCanceled) return sendPaymentCancelledEvent()
        sendPaymentFailedEvent("Google Pay error ${status.statusCode}: ${status.statusMessage}")
    }

    private fun close() {
        if (sheet == Sheet.Closed) return
        (sheet as? Sheet.Authorized)?.answer?.answer(false)
        sheet = Sheet.Closed
        paying = null
        activityHost.removeActivityResultListener(this)
    }

    override fun resetForNextInlay() {
        close()
        // This inlay has not heard whether the device can pay.
        asks = true
        if (view.isAttachedToWindow) ask()
    }

    override fun willBeDestroyed() = close()

    internal companion object {
        /**
         * Whose sheet is open. A static because Google Pay binds [PayCallbacks] itself, with nothing that says who
         * asked. Main thread only.
         */
        var paying: PayButtonInlay? = null
            private set
    }
}
