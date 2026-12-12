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

  override init() {
    super.init()
    #if !canImport(UIKit)
    control.isBezeled = true
    #endif
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  #if canImport(UIKit)
  override func setDisplayedComponents(_ mode: DatePickerComponents) {
    switch mode {
    case .date: control.datePickerMode = .date
    case .time: control.datePickerMode = .time
    case .dateAndTime: control.datePickerMode = .dateAndTime
    }
  }

  override func setStyle(_ style: DatePickerStyle) {
    switch style {
    case .compact: control.preferredDatePickerStyle = .compact
    case .inline: control.preferredDatePickerStyle = .inline
    }
  }

  override func propsChanged() {
    // The range first: the control holds its date inside the range it has.
    control.minimumDate = props.minUnixSeconds.map(Date.init(timeIntervalSince1970:))
    control.maximumDate = props.maxUnixSeconds.map(Date.init(timeIntervalSince1970:))
    let date = Date(timeIntervalSince1970: props.unixSeconds)
    if control.date != date { control.setDate(date, animated: isVisible) }
  }

  // UIKit lays the picker out with constraints.
  override func measure(_ limits: SizeLimits) -> CGSize { limits.sizeWithinLimits(control.constrainedSize) }

  @objc private func changed() { send(control.date) }
  #else
  override func setDisplayedComponents(_ mode: DatePickerComponents) {
    switch mode {
    case .date: control.datePickerElements = .yearMonthDay
    case .time: control.datePickerElements = .hourMinute
    case .dateAndTime: control.datePickerElements = [.yearMonthDay, .hourMinute]
    }
  }

  override func setStyle(_ style: DatePickerStyle) {
    switch style {
    case .compact: control.datePickerStyle = .textFieldAndStepper
    case .inline: control.datePickerStyle = .clockAndCalendar
    }
    control.presentsCalendarOverlay = style == .compact
  }

  override func propsChanged() {
    // The range first: the control holds its date inside the range it has.
    control.minDate = props.minUnixSeconds.map(Date.init(timeIntervalSince1970:))
    control.maxDate = props.maxUnixSeconds.map(Date.init(timeIntervalSince1970:))
    let date = Date(timeIntervalSince1970: props.unixSeconds)
    if control.dateValue != date { control.dateValue = date }
  }

  @objc private func changed() { send(control.dateValue) }
  #endif

  private func send(_ date: Date) {
    if date.timeIntervalSince1970 != props.unixSeconds { sendDateChangedEvent(date.timeIntervalSince1970) }
  }
}
