import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

#if canImport(UIKit)
/// A `UITabBar` of its own, in the look the OS gives it: the floating glass capsule on iOS 26 and later.
final class TabBarInlay: TabBarInlayBase, UITabBarDelegate {
  private let bar = UITabBar()
  private var tabs: [(id: String, tab: UITabBarItem)] = []
  /// The minimized bar's one item: the selected tab's icon alone, as iOS draws it.
  private let minimized = UITabBarItem()

  override init() {
    super.init()
    bar.delegate = self
  }

  override var view: PlatformView { bar }

  override func setTintColor(_ tint: PlatformColor?) { bar.tintColor = tint }

  override func setItems(_ items: [BarItem]) {
    // The same tabs keep their items, so a new badge doesn't lay the bar out again.
    if tabs.map(\.id) != items.map(\.id) { tabs = items.map { ($0.id, UITabBarItem()) } }
    for (item, (_, tab)) in zip(items, tabs) {
      tab.title = item.title
      tab.image = item.icon?.image
      tab.badgeValue = item.badgeText
      tab.isEnabled = item.enabled
    }
  }

  override func propsChanged() {
    let selected = tabs.first { $0.id == props.selectedItemId }?.tab
    var wanted = tabs.map(\.tab)
    var current = selected
    if isMinimized, let selected {
      minimized.image = selected.image
      minimized.badgeValue = selected.badgeValue
      minimized.accessibilityLabel = selected.title
      wanted = [minimized]
      current = minimized
    }
    if bar.items ?? [] != wanted { bar.setItems(wanted, animated: isVisible) }
    if bar.selectedItem !== current { bar.selectedItem = current }
  }

  /// Bars before iOS 26's never shrink. UIKit minimizes only a `UITabBarController`'s bar, after its own scroll views,
  /// so this bar drops its other items instead.
  private var isMinimized: Bool {
    if #available(iOS 26.0, *) { return props.minimized }
    return false
  }

  override func measure(_ limits: SizeLimits) -> CGSize {
    let offered = CGSize(width: limits.width ?? 0, height: limits.height ?? 0)
    let height = bar.sizeThatFits(offered).height
    return limits.sizeWithinLimits(CGSize(width: isMinimized ? height : -1, height: height + props.bottomInset))
  }

  // Called for the person's taps only.
  func tabBar(_ tabBar: UITabBar, didSelect item: UITabBarItem) {
    guard let id = tabs.first(where: { $0.tab === item })?.id, id != props.selectedItemId else {
      return sendSelectedItemPressedAgainEvent(props.selectedItemId)
    }
    sendItemSelectedEvent(id)
  }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    bar.delegate = nil
  }
}
#else
/// macOS has no bottom tab bar: an `NSSegmentedControl`, the OS's tabs. `minimized` and `bottom_inset` are iOS's and
/// change nothing; a badge follows its tab's title.
final class TabBarInlay: TabBarInlayBase {
  private let bar = NSSegmentedControl()

  override init() {
    super.init()
    bar.controlSize = .large
    bar.segmentDistribution = .fillEqually
    if #available(macOS 26.0, *) { bar.borderShape = .capsule }
    // Xcode 26's SDK has no such property (Swift 6.4 came with Xcode 27): built there, the bar keeps the default role.
    #if compiler(>=6.4)
    if #available(macOS 27.0, *) { bar.role = .tabs }
    #endif
    listen(to: bar, #selector(chosen))
  }

  override var view: PlatformView { bar }

  override func setTintColor(_ tint: PlatformColor?) { bar.selectedSegmentBezelColor = tint }

  override func setItems(_ items: [BarItem]) {
    bar.segmentCount = items.count
    for (index, item) in items.enumerated() {
      bar.setLabel([item.title, item.badgeText].compactMap { $0 }.joined(separator: " "), forSegment: index)
      bar.setImage(item.icon?.image, forSegment: index)
      bar.setEnabled(item.enabled, forSegment: index)
    }
  }

  override func propsChanged() {
    let index = props.items.firstIndex { $0.id == props.selectedItemId } ?? -1
    if bar.selectedSegment != index { bar.selectedSegment = index }
  }

  @objc private func chosen() {
    guard props.items.indices.contains(bar.selectedSegment) else { return }
    let id = props.items[bar.selectedSegment].id
    guard id != props.selectedItemId else { return sendSelectedItemPressedAgainEvent(id) }
    sendItemSelectedEvent(id)
  }
}
#endif
