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
  /// The value last set or sent, whoever moved the slider: `props` keeps the app's last one.
  private var shown = 0.0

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

  override func setValue(_ value: Double) { shown = value }
  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  override func setTint(_ tint: PlatformColor?) {
    #if canImport(UIKit)
    control.minimumTrackTintColor = tint
    #else
    control.trackFillColor = tint
    #endif
  }

  override func done() {
    // The range first: the control holds its value inside the range it has.
    control.setRange(props.min, props.max)
    control.move(to: shown, animated: isVisible)
  }

  /// The slider's position on the app's steps.
  private func stepped() -> Double {
    guard props.step > 0 else { return control.position }
    let steps = ((control.position - props.min) / props.step).rounded()
    return min(max(props.min + steps * props.step, props.min), props.max)
  }

  @objc private func moved() {
    let value = stepped()
    control.move(to: value, animated: false)
    // UIKit's positions are `Float`: a value that only lost digits has not moved.
    if Float(value) != Float(shown) {
      shown = value
      emitChanged(value)
    }
    #if canImport(UIKit)
    if !dragging { emitReleased(shown) }
    #else
    // The action's own event: a drag goes on until the button is up; a key or VoiceOver's step is whole by itself.
    switch NSApp.currentEvent?.type {
    case .leftMouseDown, .leftMouseDragged: break
    default: emitReleased(shown)
    }
    #endif
  }

  #if canImport(UIKit)
  @objc private func grabbed() { dragging = true }

  @objc private func released() {
    dragging = false
    emitReleased(shown)
  }

  override func renew() {
    super.renew()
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
