import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIButton` with the prominent glass configuration, `NSButton` with the glass bezel; filled before iOS 26 and macOS 26.
final class FloatingActionButtonInlay: FloatingActionButtonInlayBase {
  override var view: PlatformView { control }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  @objc private func pressed() { sendPressedEvent() }

  override func measure(_ limits: SizeLimits) -> CGSize {
    let wanted = super.measure(limits)
    guard props.title.isEmpty else { return wanted }
    // Round, where the glyph alone would make it wider than tall.
    let side = max(wanted.width, wanted.height)
    return limits.sizeWithinLimits(CGSize(width: side, height: side))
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

  override func propsChanged() {
    var configuration: UIButton.Configuration
    if #available(iOS 26.0, *) { configuration = .prominentGlass() } else { configuration = .filled() }
    configuration.title = props.title.isEmpty ? nil : props.title
    configuration.image = props.icon.image
    configuration.imagePadding = 8
    configuration.buttonSize = .large
    configuration.cornerStyle = .capsule
    configuration.baseBackgroundColor = props.tintColor
    if control.configuration != configuration { control.configuration = configuration }
    control.accessibilityLabel = props.accessibilityLabel.isEmpty ? nil : props.accessibilityLabel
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

  override func propsChanged() {
    control.title = props.title
    control.image = props.icon.image
    control.imagePosition = props.title.isEmpty ? .imageOnly : .imageLeading
    control.bezelColor = props.tintColor ?? .controlAccentColor
    if #available(macOS 26.0, *) { control.borderShape = props.title.isEmpty ? .circle : .capsule }
    control.setAccessibilityLabel(props.accessibilityLabel.isEmpty ? nil : props.accessibilityLabel)
  }
  #endif
}
