// Ported from expo/exact packages/payments/apple/PaymentButton.swift and Payments.swift @
// dab971559dfb6d46160f9fb068a512146c95b8cc. Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see
// third_party/exact/LICENSE.

import PassKit
import parallax_inlay

extension PayLabel {
  fileprivate var type: PKPaymentButtonType {
    switch self {
    case .plain: return .plain
    case .buy: return .buy
    case .checkout: return .checkout
    case .donate: return .donate
    case .subscribe: return .subscribe
    case .book: return .book
    }
  }
}

extension PayLook {
  fileprivate var style: PKPaymentButtonStyle {
    switch self {
    case .automatic: return .automatic
    case .black: return .black
    case .white: return .white
    }
  }
}

extension PayNetwork {
  fileprivate var network: PKPaymentNetwork {
    switch self {
    case .visa: return .visa
    case .mastercard: return .masterCard
    case .amex: return .amex
    case .discover: return .discover
    }
  }
}

/// PassKit's own button, whose look Apple's guidelines fix, and the sheet it opens.
final class PayButtonInlay: PayButtonInlayBase {
  /// The sheet, from the press to its closing.
  private enum Sheet {
    case closed
    case open(PKPaymentAuthorizationController)
    /// The person authorized; PassKit waits for what the app's server says.
    case authorized(PKPaymentAuthorizationController, (PKPaymentAuthorizationResult) -> Void)
    /// After a refusal the sheet stays, for another card.
    case answered(PKPaymentAuthorizationController, taken: Bool)
  }

  private static let capabilities = PKMerchantCapability.threeDSecure

  private let place = PlatformView()
  private var button: PKPaymentButton?
  private var label = PayLabel.plain
  private var look = PayLook.automatic
  private var sheet = Sheet.closed
  private var isAvailabilityDue = false

  override var view: PlatformView { place }

  override func measure(_ limit: Constraint) -> CGSize { limit.fit(button?.intrinsicContentSize ?? .zero) }

  // MARK: - Button

  override func setRequest(_ request: PayRequest) { isAvailabilityDue = true }

  private func tellAvailability() {
    let networks = props.request.networks.map(\.network)
    let hasCard = PKPaymentAuthorizationController.canMakePayments(
      usingNetworks: networks, capabilities: Self.capabilities)
    if !Self.isEntitled || !hasCard { emitUnavailable() }
  }

  override func done() {
    if isAvailabilityDue {
      isAvailabilityDue = false
      tellAvailability()
    }
    if button == nil || (label, look) != (props.label, props.look) { make() }
    button?.cornerRadius = props.cornerRadius
    button?.isEnabled = props.enabled
  }

  /// PassKit fixes a button's type and style when it is made.
  private func make() {
    if let button {
      forget(button)
      button.removeFromSuperview()
    }
    let next = PKPaymentButton(paymentButtonType: props.label.type, paymentButtonStyle: props.look.style)
    #if canImport(UIKit)
    listen(to: next, #selector(press), for: .touchUpInside)
    #else
    listen(to: next, #selector(press))
    #endif
    place.fill(with: next)
    button = next
    (label, look) = (props.label, props.look)
  }

  // MARK: - Sheet

  /// Whether this build was signed with a merchant ID: a Mac app reads its own entitlement.
  private static var isEntitled: Bool {
    #if canImport(UIKit)
    return true
    #else
    guard let task = SecTaskCreateFromSelf(nil) else { return false }
    return SecTaskCopyValueForEntitlement(task, "com.apple.developer.in-app-payments" as CFString, nil) != nil
    #endif
  }

  @objc private func press() {
    guard case .closed = sheet else { return }
    let order = props.request
    let request = PKPaymentRequest()
    request.merchantIdentifier = order.merchant
    request.countryCode = order.country
    request.currencyCode = order.currency
    request.supportedNetworks = order.networks.map(\.network)
    request.merchantCapabilities = Self.capabilities
    for item in order.items {
      guard let amount = Self.decimal(item.amount) else {
        return emitFailed("the amount of \(item.label) is not a decimal number: \(item.amount)")
      }
      request.paymentSummaryItems.append(PKPaymentSummaryItem(label: item.label, amount: amount))
    }
    // The sheet reads "Pay" and the total's label, which Apple wants to be the merchant.
    if !order.merchantName.isEmpty { request.paymentSummaryItems.last?.label = order.merchantName }
    let controller = PKPaymentAuthorizationController(paymentRequest: request)
    controller.delegate = self
    sheet = .open(controller)
    controller.present { [weak self] presented in
      DispatchQueue.main.async {
        guard !presented, let self, case .open(controller) = self.sheet else { return }
        self.sheet = .closed
        self.emitFailed("Apple Pay did not present its sheet")
      }
    }
  }

  private static func decimal(_ amount: String) -> NSDecimalNumber? {
    guard amount.range(of: #"\A-?[0-9]+(\.[0-9]+)?\z"#, options: .regularExpression) != nil else { return nil }
    let number = NSDecimalNumber(string: amount, locale: Locale(identifier: "en_US_POSIX"))
    return number == .notANumber ? nil : number
  }

  private static let methodTypes: [PKPaymentMethodType: String] = [
    .debit: "debit", .credit: "credit", .prepaid: "prepaid", .store: "store", .eMoney: "eMoney",
  ]

  /// The token as Apple Pay on the web gives it, which payment servers read.
  private static func json(_ token: PKPaymentToken) -> String? {
    let method = token.paymentMethod
    let object: [String: Any] = [
      // Empty in the simulator.
      "paymentData": (try? JSONSerialization.jsonObject(with: token.paymentData)) ?? [String: Any](),
      "paymentMethod": [
        "displayName": method.displayName ?? "", "network": method.network?.rawValue ?? "",
        "type": methodTypes[method.type] ?? "unknown",
      ],
      "transactionIdentifier": token.transactionIdentifier,
    ]
    return (try? JSONSerialization.data(withJSONObject: object)).map { String(decoding: $0, as: UTF8.self) }
  }

  override func complete(_ value: Bool) {
    guard case .authorized(let controller, let answer) = sheet else { return }
    sheet = .answered(controller, taken: value)
    answer(PKPaymentAuthorizationResult(status: value ? .success : .failure, errors: nil))
  }

  private func close() {
    switch sheet {
    case .closed: return
    case .authorized(let controller, let answer):
      answer(PKPaymentAuthorizationResult(status: .failure, errors: nil))
      controller.dismiss()
    case .open(let controller), .answered(let controller, _): controller.dismiss()
    }
    sheet = .closed
  }

  override func renew() {
    super.renew()
    close()
    // This inlay has not heard whether the device can pay: told once its own request is here.
    isAvailabilityDue = true
  }

  override func disconnect() {
    super.disconnect()
    close()
  }
}

extension PayButtonInlay: @preconcurrency PKPaymentAuthorizationControllerDelegate {
  func paymentAuthorizationController(
    _ controller: PKPaymentAuthorizationController, didAuthorizePayment payment: PKPayment,
    handler completion: @escaping (PKPaymentAuthorizationResult) -> Void
  ) {
    guard let token = Self.json(payment.token) else {
      return completion(PKPaymentAuthorizationResult(status: .failure, errors: nil))
    }
    sheet = .authorized(controller, completion)
    emitAuthorized(token)
  }

  func paymentAuthorizationControllerDidFinish(_ controller: PKPaymentAuthorizationController) {
    controller.dismiss()
    switch sheet {
    case .closed, .answered(_, taken: true): break
    case .open, .answered(_, taken: false): emitCancelled()
    case .authorized: emitFailed("the sheet closed before `complete` was called")
    }
    sheet = .closed
  }

  #if canImport(UIKit)
  func presentationWindow(for controller: PKPaymentAuthorizationController) -> UIWindow? { place.window }
  #else
  func presentationWindow(for controller: PKPaymentAuthorizationController) -> NSWindow? { place.window }
  #endif
}
