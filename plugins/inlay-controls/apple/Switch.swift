import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UISwitch`, `NSSwitch`.
final class SwitchInlay: SwitchInlayBase {
  #if canImport(UIKit)
  private let control = UISwitch()
  #else
  private let control = NSSwitch()
  #endif

  override init() {
    super.init()
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func setIsOn(_ on: Bool) {
    if control.isOn != on { control.setOn(on, animated: isVisible) }
  }

  override func setTintColor(_ tint: PlatformColor?) {
    // AppKit's switch has no colour of its own: it is the person's accent.
    #if canImport(UIKit)
    control.onTintColor = tint
    #endif
  }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  @objc private func changed() { sendToggledEvent(control.isOn) }
}

#if !canImport(UIKit)
extension NSSwitch {
  fileprivate var isOn: Bool { state == .on }

  fileprivate func setOn(_ on: Bool, animated: Bool) {
    (animated ? animator() : self).state = on ? .on : .off
  }
}
#endif
