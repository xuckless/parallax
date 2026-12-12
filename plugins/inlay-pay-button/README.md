# parallax-inlay-pay-button

Apple Pay and Google Pay buttons in a Parallax app. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

Apple Pay needs the app's own merchant ID: the `com.apple.developer.in-app-payments` entitlement, with that ID, in the
app's provisioning profile (on macOS too, where a build without it says `wallet_unavailable`). The last item of a
request is the total, and Apple's sheet shows `merchant_name` as its label.

Google Pay needs `google_pay_gateway_parameters_json`, the parameters the app's payment provider gives out
(`{"gateway": "…", "gatewayMerchantId": "…"}`), and, outside Google's test environment (`google_pay_test_environment`), the merchant ID Google gives an approved app.
