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
  /// The tab last set or sent, whoever chose it: `props` keeps the app's last one.
  private var shown = ""
  /// The minimized bar's one item: the selected tab's icon alone, as iOS draws it.
  private let minimized = UITabBarItem()

  override init() {
    super.init()
    bar.delegate = self
  }

  override var view: PlatformView { bar }

  override func setSelected(_ selected: String) { shown = selected }
  override func setTint(_ tint: PlatformColor?) { bar.tintColor = tint }

  override func setItems(_ items: [BarItem]) {
    // The same tabs keep their items, so a new badge doesn't lay the bar out again.
    if tabs.map(\.id) != items.map(\.id) { tabs = items.map { ($0.id, UITabBarItem()) } }
    for (item, (_, tab)) in zip(items, tabs) {
      tab.title = item.title
      tab.image = item.icon.flatMap { .symbol($0.symbol) }
      tab.badgeValue = item.badge
      tab.isEnabled = item.enabled
    }
  }

  override func done() {
    let selected = tabs.first { $0.id == shown }?.tab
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

  override func measure(_ limit: Constraint) -> CGSize {
    let offered = CGSize(width: limit.width ?? 0, height: limit.height ?? 0)
    let height = bar.sizeThatFits(offered).height
    return limit.fit(CGSize(width: isMinimized ? height : -1, height: height + props.bottomInset))
  }

  // Called for the person's taps only.
  func tabBar(_ tabBar: UITabBar, didSelect item: UITabBarItem) {
    guard let id = tabs.first(where: { $0.tab === item })?.id, id != shown else { return emitReselected(shown) }
    shown = id
    emitSelected(id)
  }

  override func disconnect() {
    super.disconnect()
    bar.delegate = nil
  }
}
#else
/// macOS has no bottom tab bar: an `NSSegmentedControl`, the OS's tabs. `minimized` and `bottom_inset` are iOS's and
/// change nothing; a badge follows its tab's title.
final class TabBarInlay: TabBarInlayBase {
  private let bar = NSSegmentedControl()
  /// The tab last set or sent, whoever chose it: `props` keeps the app's last one.
  private var shown = ""

  override init() {
    super.init()
    bar.controlSize = .large
    bar.segmentDistribution = .fillEqually
    if #available(macOS 26.0, *) { bar.borderShape = .capsule }
    if #available(macOS 27.0, *) { bar.role = .tabs }
    listen(to: bar, #selector(chosen))
  }

  override var view: PlatformView { bar }

  override func setSelected(_ selected: String) { shown = selected }
  override func setTint(_ tint: PlatformColor?) { bar.selectedSegmentBezelColor = tint }

  override func setItems(_ items: [BarItem]) {
    bar.segmentCount = items.count
    for (index, item) in items.enumerated() {
      bar.setLabel([item.title, item.badge].compactMap { $0 }.joined(separator: " "), forSegment: index)
      bar.setImage(item.icon.flatMap { .symbol($0.symbol) }, forSegment: index)
      bar.setEnabled(item.enabled, forSegment: index)
    }
  }

  override func done() {
    let index = props.items.firstIndex { $0.id == shown } ?? -1
    if bar.selectedSegment != index { bar.selectedSegment = index }
  }

  @objc private func chosen() {
    guard props.items.indices.contains(bar.selectedSegment) else { return }
    let id = props.items[bar.selectedSegment].id
    guard id != shown else { return emitReselected(id) }
    shown = id
    emitSelected(id)
  }
}
#endif
