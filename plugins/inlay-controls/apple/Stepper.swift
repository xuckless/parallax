import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIStepper`, `NSStepper`.
final class StepperInlay: StepperInlayBase {
  #if canImport(UIKit)
  private let control = UIStepper()
  #else
  private let control = NSStepper()
  #endif
  /// The value last set or sent, whoever stepped: `props` keeps the app's last one.
  private var shown = 0.0

  override init() {
    super.init()
    #if !canImport(UIKit)
    control.valueWraps = false
    #endif
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func setValue(_ value: Double) { shown = value }

  override func done() {
    // UIKit throws when the minimum reaches the maximum, so an empty range only disables the control, and the old
    // maximum makes way before the new minimum comes.
    let isRange = props.min < props.max
    if isRange {
      control.maximumValue = .greatestFiniteMagnitude
      control.minimumValue = props.min
      control.maximumValue = props.max
    }
    // UIKit throws on a step that isn't positive.
    control.stepValue = props.step > 0 ? props.step : 1
    control.value = shown
    control.isEnabled = props.enabled && isRange
  }

  @objc private func changed() {
    guard control.value != shown else { return }
    shown = control.value
    emitChanged(shown)
  }
}

#if !canImport(UIKit)
/// UIKit's names.
extension NSStepper {
  fileprivate var value: Double {
    get { doubleValue }
    set { doubleValue = newValue }
  }
  fileprivate var minimumValue: Double {
    get { minValue }
    set { minValue = newValue }
  }
  fileprivate var maximumValue: Double {
    get { maxValue }
    set { maxValue = newValue }
  }
  fileprivate var stepValue: Double {
    get { increment }
    set { increment = newValue }
  }
}
#endif
