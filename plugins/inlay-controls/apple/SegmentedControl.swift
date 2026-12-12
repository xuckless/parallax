import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UISegmentedControl`, `NSSegmentedControl`.
final class SegmentedControlInlay: SegmentedControlInlayBase {
  #if canImport(UIKit)
  private let control = UISegmentedControl()
  #else
  private let control = NSSegmentedControl()
  #endif

  override init() {
    super.init()
    listen(to: control, #selector(changed))
  }

  override var view: PlatformView { control }

  override func setSegments(_ items: [Segment]) {
    #if canImport(UIKit)
    control.removeAllSegments()
    for (index, item) in items.enumerated() {
      // UIKit's own rule: a title or an image.
      if let image = item.icon?.image {
        image.accessibilityLabel = item.title
        control.insertSegment(with: image, at: index, animated: false)
      } else {
        control.insertSegment(withTitle: item.title, at: index, animated: false)
      }
    }
    #else
    control.segmentCount = items.count
    for (index, item) in items.enumerated() {
      control.setLabel(item.title, forSegment: index)
      control.setImage(item.icon?.image, forSegment: index)
    }
    #endif
  }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }

  override func setTintColor(_ tint: PlatformColor?) {
    #if canImport(UIKit)
    control.selectedSegmentTintColor = tint
    #else
    control.selectedSegmentBezelColor = tint
    #endif
  }

  override func propsChanged() {
    // Both throw on an index past the last segment; -1 is none.
    let index = props.segments.indices.contains(props.selectedIndex) ? props.selectedIndex : -1
    if control.selectedSegmentIndex != index { control.selectedSegmentIndex = index }
  }

  @objc private func changed() {
    if control.selectedSegmentIndex != props.selectedIndex {
      sendSelectedIndexChangedEvent(control.selectedSegmentIndex)
    }
  }
}

#if !canImport(UIKit)
extension NSSegmentedControl {
  fileprivate var selectedSegmentIndex: Int {
    get { selectedSegment }
    set { selectedSegment = newValue }
  }
}
#endif
