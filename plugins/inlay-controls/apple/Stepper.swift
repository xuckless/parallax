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

  override init() {
    super.init()
    #if !canImport(UIKit)
    control.valueWraps = false
    #endif
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func propsChanged() {
    // UIKit throws when the minimum reaches the maximum, so an empty range only disables the control, and the old
    // maximum makes way before the new minimum comes.
    let isRange = props.minValue < props.maxValue
    if isRange {
      control.maximumValue = .greatestFiniteMagnitude
      control.minimumValue = props.minValue
      control.maximumValue = props.maxValue
    }
    // UIKit throws on a step that isn't positive.
    control.stepValue = props.step > 0 ? props.step : 1
    control.value = props.value
    control.isEnabled = props.enabled && isRange
  }

  @objc private func changed() {
    if control.value != props.value { sendValueChangedEvent(control.value) }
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
