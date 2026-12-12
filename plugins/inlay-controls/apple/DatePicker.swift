import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIDatePicker`, `NSDatePicker`.
final class DatePickerInlay: DatePickerInlayBase {
  #if canImport(UIKit)
  private let control = UIDatePicker()
  #else
  private let control = NSDatePicker()
  #endif
  /// The date last set or sent, whoever picked it: `props` keeps the app's last one.
  private var shown = Date()

  override init() {
    super.init()
    #if !canImport(UIKit)
    control.isBezeled = true
    #endif
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func setValue(_ value: Double) { shown = Date(timeIntervalSince1970: value) }
  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  #if canImport(UIKit)
  override func setMode(_ mode: DateMode) {
    switch mode {
    case .date: control.datePickerMode = .date
    case .time: control.datePickerMode = .time
    case .dateAndTime: control.datePickerMode = .dateAndTime
    }
  }

  override func setStyle(_ style: DateStyle) {
    switch style {
    case .compact: control.preferredDatePickerStyle = .compact
    case .inline: control.preferredDatePickerStyle = .inline
    }
  }

  override func done() {
    // The range first: the control holds its date inside the range it has.
    control.minimumDate = props.min.map(Date.init(timeIntervalSince1970:))
    control.maximumDate = props.max.map(Date.init(timeIntervalSince1970:))
    if control.date != shown { control.setDate(shown, animated: isVisible) }
  }

  // UIKit lays the picker out with constraints.
  override func measure(_ limit: Constraint) -> CGSize { limit.fit(control.constrainedSize) }

  @objc private func changed() { send(control.date) }
  #else
  override func setMode(_ mode: DateMode) {
    switch mode {
    case .date: control.datePickerElements = .yearMonthDay
    case .time: control.datePickerElements = .hourMinute
    case .dateAndTime: control.datePickerElements = [.yearMonthDay, .hourMinute]
    }
  }

  override func setStyle(_ style: DateStyle) {
    switch style {
    case .compact: control.datePickerStyle = .textFieldAndStepper
    case .inline: control.datePickerStyle = .clockAndCalendar
    }
    control.presentsCalendarOverlay = style == .compact
  }

  override func done() {
    // The range first: the control holds its date inside the range it has.
    control.minDate = props.min.map(Date.init(timeIntervalSince1970:))
    control.maxDate = props.max.map(Date.init(timeIntervalSince1970:))
    if control.dateValue != shown { control.dateValue = shown }
  }

  @objc private func changed() { send(control.dateValue) }
  #endif

  private func send(_ date: Date) {
    guard date != shown else { return }
    shown = date
    emitChanged(date.timeIntervalSince1970)
  }
}
