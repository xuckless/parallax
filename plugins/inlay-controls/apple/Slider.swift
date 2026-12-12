import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UISlider`, `NSSlider`.
final class SliderInlay: SliderInlayBase {
  #if canImport(UIKit)
  private let control = UISlider()
  /// Between a touch's start and end; a change outside one (VoiceOver's swipe) is whole by itself.
  private var dragging = false
  #else
  private let control = NSSlider()
  #endif

  override init() {
    super.init()
    #if canImport(UIKit)
    listen(to: control, #selector(grabbed), for: .touchDown)
    listen(to: control, #selector(moved))
    listen(to: control, #selector(released), for: [.touchUpInside, .touchUpOutside, .touchCancel])
    #else
    control.isContinuous = true
    listen(to: control, #selector(moved))
    #endif
  }

  override var view: PlatformView { control }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  override func setTintColor(_ tint: PlatformColor?) {
    #if canImport(UIKit)
    control.minimumTrackTintColor = tint
    #else
    control.trackFillColor = tint
    #endif
  }

  override func propsChanged() {
    // The range first: the control holds its value inside the range it has.
    control.setRange(props.minValue, props.maxValue)
    control.move(to: props.value, animated: isVisible)
  }

  /// The slider's position on the app's steps.
  private func stepped() -> Double {
    guard props.step > 0 else { return control.position }
    let steps = ((control.position - props.minValue) / props.step).rounded()
    return min(max(props.minValue + steps * props.step, props.minValue), props.maxValue)
  }

  @objc private func moved() {
    let value = stepped()
    control.move(to: value, animated: false)
    // UIKit's positions are `Float`: a value that only lost digits has not moved.
    if Float(value) != Float(props.value) { sendValueChangedEvent(value) }
    #if canImport(UIKit)
    if !dragging { sendValueChangeFinishedEvent(props.value) }
    #else
    // The action's own event: a drag goes on until the button is up; a key or VoiceOver's step is whole by itself.
    switch NSApp.currentEvent?.type {
    case .leftMouseDown, .leftMouseDragged: break
    default: sendValueChangeFinishedEvent(props.value)
    }
    #endif
  }

  #if canImport(UIKit)
  @objc private func grabbed() { dragging = true }

  @objc private func released() {
    dragging = false
    sendValueChangeFinishedEvent(props.value)
  }

  override func resetForNextInlay() {
    super.resetForNextInlay()
    dragging = false
  }
  #endif
}

#if canImport(UIKit)
extension UISlider {
  fileprivate var position: Double { Double(value) }

  fileprivate func setRange(_ min: Double, _ max: Double) {
    minimumValue = Float(min)
    maximumValue = Float(max)
  }

  fileprivate func move(to position: Double, animated: Bool) {
    if value != Float(position) { setValue(Float(position), animated: animated) }
  }
}
#else
extension NSSlider {
  fileprivate var position: Double { doubleValue }

  fileprivate func setRange(_ min: Double, _ max: Double) {
    minValue = min
    maxValue = max
  }

  fileprivate func move(to position: Double, animated: Bool) {
    if doubleValue != position { (animated ? animator() : self).doubleValue = position }
  }
}
#endif
