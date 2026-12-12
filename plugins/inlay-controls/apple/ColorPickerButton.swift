import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIColorWell`, `NSColorWell`.
final class ColorPickerButtonInlay: ColorPickerButtonInlayBase {
  #if canImport(UIKit)
  private let control = UIColorWell()
  #else
  private let control = NSColorWell()
  #endif

  override init() {
    super.init()
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func setColor(_ color: PlatformColor) {
    // Compared as the wire has them: the same colour in another space is no change.
    if control.selectedColor?.rgba != color.rgba { control.selectedColor = color }
  }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  override func setAllowOpacity(_ alpha: Bool) {
    #if canImport(UIKit)
    control.supportsAlpha = alpha
    #else
    if #available(macOS 14.0, *) {
      control.supportsAlpha = alpha
    } else {
      NSColorPanel.shared.showsAlpha = alpha
    }
    #endif
  }

  @objc private func changed() {
    if let color = control.selectedColor, color.rgba != props.color.rgba { sendColorChangedEvent(color) }
  }

  #if !canImport(UIKit)
  override func measure(_ limits: SizeLimits) -> CGSize {
    let wanted = super.measure(limits)
    // A well without a size of its own (before macOS 13) takes the size later ones have.
    return control.intrinsicContentSize.width < 0 ? limits.sizeWithinLimits(CGSize(width: 44, height: 24)) : wanted
  }

  /// The shared colour panel stops changing this well.
  override func resetForNextInlay() {
    super.resetForNextInlay()
    control.deactivate()
  }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    control.deactivate()
  }
  #endif
}

#if !canImport(UIKit)
extension NSColorWell {
  fileprivate var selectedColor: NSColor? {
    get { color }
    set { if let newValue { color = newValue } }
  }
}
#endif
