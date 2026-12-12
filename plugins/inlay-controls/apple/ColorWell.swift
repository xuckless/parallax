import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIColorWell`, `NSColorWell`.
final class ColorWellInlay: ColorWellInlayBase {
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

  /// The colour last set or sent, whoever picked it, as the wire has it: the same colour in another space is no change.
  private var shown: UInt32?

  override func setColor(_ color: PlatformColor) {
    guard shown != color.rgba else { return }
    shown = color.rgba
    control.selectedColor = color
  }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  override func setAlpha(_ alpha: Bool) {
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
    guard let color = control.selectedColor, color.rgba != shown else { return }
    shown = color.rgba
    emitChanged(color)
  }

  #if !canImport(UIKit)
  override func measure(_ limit: Constraint) -> CGSize {
    let wanted = super.measure(limit)
    // A well without a size of its own (before macOS 13) takes the size later ones have.
    return control.intrinsicContentSize.width < 0 ? limit.fit(CGSize(width: 44, height: 24)) : wanted
  }

  /// The shared colour panel stops changing this well.
  override func renew() {
    super.renew()
    control.deactivate()
  }

  override func disconnect() {
    super.disconnect()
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
