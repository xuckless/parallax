import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UISegmentedControl`, `NSSegmentedControl`.
final class SegmentedInlay: SegmentedInlayBase {
  #if canImport(UIKit)
  private let control = UISegmentedControl()
  #else
  private let control = NSSegmentedControl()
  #endif
  /// The segment last set or sent, whoever chose it: `props` keeps the app's last one.
  private var shown = 0

  override init() {
    super.init()
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func setItems(_ items: [String]) { control.setTitles(items) }
  override func setSelected(_ selected: Int) { shown = selected }
  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  override func setTint(_ tint: PlatformColor?) {
    #if canImport(UIKit)
    control.selectedSegmentTintColor = tint
    #else
    control.selectedSegmentBezelColor = tint
    #endif
  }

  override func done() {
    // Both throw on an index past the last segment; -1 is none.
    let index = props.items.indices.contains(shown) ? shown : -1
    if control.selectedSegmentIndex != index { control.selectedSegmentIndex = index }
  }

  @objc private func changed() {
    guard control.selectedSegmentIndex != shown else { return }
    shown = control.selectedSegmentIndex
    emitChanged(shown)
  }
}

#if canImport(UIKit)
extension UISegmentedControl {
  fileprivate func setTitles(_ titles: [String]) {
    removeAllSegments()
    for (index, title) in titles.enumerated() { insertSegment(withTitle: title, at: index, animated: false) }
  }
}
#else
extension NSSegmentedControl {
  fileprivate var selectedSegmentIndex: Int {
    get { selectedSegment }
    set { selectedSegment = newValue }
  }

  fileprivate func setTitles(_ titles: [String]) {
    segmentCount = titles.count
    for (index, title) in titles.enumerated() { setLabel(title, forSegment: index) }
  }
}
#endif
