// The JSON Google Pay takes.
//
// Ported from google-pay/android-quickstart
// kotlin/app/src/main/java/com/google/android/gms/samples/pay/util/PaymentsUtil.kt @ fd898fe. Copyright 2024 Google
// Inc. Apache-2.0, see third_party/google-pay/LICENSE. Parallax changes: its constants are a [PaymentRequest]; line
// items, the callback that keeps the sheet open, and a card already there are asked for; addresses are not.
package io.github.xuckless.parallax.pay

import org.json.JSONArray
import org.json.JSONObject

private fun baseRequest() = JSONObject().put("apiVersion", 2).put("apiVersionMinor", 0)

/** A card saved with Google, or a device token with a 3-D Secure cryptogram. */
private fun baseCardPaymentMethod(request: PaymentRequest): JSONObject =
    JSONObject()
        .put("type", "CARD")
        .put(
            "parameters",
            JSONObject()
                .put("allowedAuthMethods", JSONArray(listOf("PAN_ONLY", "CRYPTOGRAM_3DS")))
                .put("allowedCardNetworks", JSONArray(request.cardNetworks.map { it.name.uppercase() })),
        )

internal fun allowedPaymentMethods(request: PaymentRequest): JSONArray = JSONArray().put(baseCardPaymentMethod(request))

internal fun isReadyToPayRequest(request: PaymentRequest): JSONObject =
    baseRequest()
        .put("allowedPaymentMethods", allowedPaymentMethods(request))
        .put("existingPaymentMethodRequired", true)

/** Throws JSONException when `google_pay_gateway_parameters_json` is not an object. */
internal fun paymentDataRequest(request: PaymentRequest): JSONObject {
    val cardPaymentMethod = baseCardPaymentMethod(request).put(
        "tokenizationSpecification",
        JSONObject().put("type", "PAYMENT_GATEWAY")
            .put("parameters", JSONObject(request.googlePayGatewayParametersJson)),
    )
    val merchantInfo = JSONObject().put("merchantName", request.merchantName)
    // Google gives one out for production only.
    if (request.merchantId.isNotEmpty()) merchantInfo.put("merchantId", request.merchantId)
    return baseRequest()
        .put("allowedPaymentMethods", JSONArray().put(cardPaymentMethod))
        .put("transactionInfo", transactionInfo(request))
        .put("merchantInfo", merchantInfo)
        .put("callbackIntents", JSONArray(listOf("PAYMENT_AUTHORIZATION")))
}

private fun transactionInfo(request: PaymentRequest): JSONObject {
    val total = request.lineItems.lastOrNull() ?: PaymentLineItem()
    val lines = request.lineItems.dropLast(1).map {
        JSONObject().put("label", it.label).put("type", "LINE_ITEM").put("price", it.amount)
    }
    return JSONObject()
        .put("displayItems", JSONArray(lines))
        .put("totalPrice", total.amount)
        .put("totalPriceLabel", total.label)
        .put("totalPriceStatus", "FINAL")
        .put("countryCode", request.countryCode)
        .put("currencyCode", request.currencyCode)
}
