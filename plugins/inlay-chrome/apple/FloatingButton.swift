import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIButton` with the prominent glass configuration, `NSButton` with the glass bezel; filled before iOS 26 and macOS 26.
final class FloatingButtonInlay: FloatingButtonInlayBase {
  override var view: PlatformView { control }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  @objc private func pressed() { emitPressed() }

  override func measure(_ limit: Constraint) -> CGSize {
    let wanted = super.measure(limit)
    guard props.title.isEmpty else { return wanted }
    // Round, where the glyph alone would make it wider than tall.
    let side = max(wanted.width, wanted.height)
    return limit.fit(CGSize(width: side, height: side))
  }

  #if canImport(UIKit)
  private let control = UIButton()

  override init() {
    super.init()
    listen(to: control, #selector(pressed), for: .touchUpInside)
    if #unavailable(iOS 26.0) {
      // Glass has its own shadow; a filled button floats only with one.
      control.layer.shadowOpacity = 0.25
      control.layer.shadowRadius = 6
      control.layer.shadowOffset = CGSize(width: 0, height: 3)
    }
  }

  override func done() {
    var configuration: UIButton.Configuration
    if #available(iOS 26.0, *) { configuration = .prominentGlass() } else { configuration = .filled() }
    configuration.title = props.title.isEmpty ? nil : props.title
    configuration.image = .symbol(props.icon.symbol)
    configuration.imagePadding = 8
    configuration.buttonSize = .large
    configuration.cornerStyle = .capsule
    configuration.baseBackgroundColor = props.tint
    if control.configuration != configuration { control.configuration = configuration }
    control.accessibilityLabel = props.label.isEmpty ? nil : props.label
  }
  #else
  private let control = NSButton()

  override init() {
    super.init()
    if #available(macOS 26.0, *) {
      control.bezelStyle = .glass
      control.tintProminence = .primary
      control.controlSize = .extraLarge
    } else {
      control.bezelStyle = .push
      control.controlSize = .large
    }
    control.imageHugsTitle = true
    listen(to: control, #selector(pressed))
  }

  override func done() {
    control.title = props.title
    control.image = .symbol(props.icon.symbol)
    control.imagePosition = props.title.isEmpty ? .imageOnly : .imageLeading
    control.bezelColor = props.tint ?? .controlAccentColor
    if #available(macOS 26.0, *) { control.borderShape = props.title.isEmpty ? .circle : .capsule }
    control.setAccessibilityLabel(props.label.isEmpty ? nil : props.label)
  }
  #endif
}
