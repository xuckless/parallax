import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Glass capsules of buttons side by side, as iOS 26 groups a bar's items (`UIGlassEffect`, `NSGlassEffectView`).
/// `UIToolbar` is not used: it spans its window's width, and an inlay takes the touches of all it covers.
final class ToolbarInlay: ToolbarInlayBase {
  private let bar = row(spacing: 8)
  private var capsules: [Capsule] = []

  private struct Capsule {
    let glass: GlassView
    let buttons: [BarButton]
  }

  override var view: PlatformView { bar }

  override func setItemGroups(_ groups: [BarItemGroup]) {
    // The same items keep their buttons, so a new badge doesn't make the glass again.
    if capsules.map({ $0.buttons.map(\.id) }) != groups.map({ $0.items.map(\.id) }) { rebuild(groups) }
  }

  override func propsChanged() {
    for (group, capsule) in zip(props.itemGroups, capsules) {
      #if canImport(UIKit)
      let (accent, label) = (UIColor.tintColor, UIColor.label)
      #else
      let (accent, label) = (NSColor.controlAccentColor, NSColor.labelColor)
      #endif
      capsule.glass.glassTintColor = group.accentFilled ? props.tintColor ?? accent : nil
      for (item, button) in zip(group.items, capsule.buttons) {
        button.show(item, ink: group.accentFilled ? .white : props.tintColor ?? label)
      }
    }
  }

  private func rebuild(_ groups: [BarItemGroup]) {
    for capsule in capsules {
      for button in capsule.buttons { stopListening(to: button) }
      capsule.glass.removeFromSuperview()
    }
    capsules = groups.map { group in
      let glass = GlassView(interactive: true)
      let items = row(spacing: 0)
      let buttons = group.items.map { BarButton(id: $0.id) }
      for button in buttons {
        #if canImport(UIKit)
        listen(to: button, #selector(pressed), for: .touchUpInside)
        #else
        listen(to: button, #selector(pressed))
        #endif
        items.addArrangedSubview(button)
      }
      items.translatesAutoresizingMaskIntoConstraints = false
      glass.contentView.addSubview(items)
      bar.addArrangedSubview(glass)
      // To the glass itself: the effect view between them is placed by frame, and would not pass the size on.
      NSLayoutConstraint.activate([
        items.leadingAnchor.constraint(equalTo: glass.leadingAnchor),
        items.trailingAnchor.constraint(equalTo: glass.trailingAnchor),
        items.topAnchor.constraint(equalTo: glass.topAnchor),
        items.bottomAnchor.constraint(equalTo: glass.bottomAnchor),
      ])
      return Capsule(glass: glass, buttons: buttons)
    }
  }

  @objc private func pressed(_ button: BarButton) { sendItemPressedEvent(button.id) }

  override func measure(_ limits: SizeLimits) -> CGSize { limits.sizeWithinLimits(bar.constrainedSize) }
}

#if canImport(UIKit)
private typealias Row = UIStackView
#else
private typealias Row = NSStackView
#endif

@MainActor private func row(spacing: CGFloat) -> Row {
  let row = Row()
  #if canImport(UIKit)
  row.axis = .horizontal
  #else
  row.orientation = .horizontal
  #endif
  row.spacing = spacing
  // Given more room than its groups need, it keeps them at their size, apart.
  row.distribution = .equalSpacing
  return row
}

#if canImport(UIKit)
/// The least a finger hits.
private let side: CGFloat = 44

private final class BarButton: UIButton {
  let id: String
  private let badge = Badge()

  init(id: String) {
    self.id = id
    super.init(frame: .zero)
    setUp(badge)
  }

  func show(_ item: BarItem, ink: UIColor) {
    var configuration = UIButton.Configuration.plain()
    configuration.image = item.icon?.image
    configuration.title = item.icon == nil ? item.title : nil
    configuration.baseForegroundColor = ink
    if self.configuration != configuration { self.configuration = configuration }
    isEnabled = item.enabled
    accessibilityLabel = item.title
    accessibilityValue = item.badgeText
    badge.text = item.badgeText
    badge.isHidden = item.badgeText == nil
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }
}

private final class Badge: UILabel {
  init() {
    super.init(frame: .zero)
    font = .systemFont(ofSize: 11, weight: .semibold)
    textColor = .white
    textAlignment = .center
    backgroundColor = .systemRed
    clipsToBounds = true
    isAccessibilityElement = false
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    layer.cornerRadius = bounds.height / 2
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }
}
#else
/// A large toolbar item's height.
private let side: CGFloat = 36

private final class BarButton: NSButton {
  let id: String
  private let badge = Badge()

  init(id: String) {
    self.id = id
    super.init(frame: .zero)
    isBordered = false
    setUp(badge)
  }

  func show(_ item: BarItem, ink: NSColor) {
    image = item.icon?.image
    title = item.title
    imagePosition = image == nil ? .noImage : .imageOnly
    contentTintColor = ink
    isEnabled = item.enabled
    toolTip = item.title
    setAccessibilityLabel(item.title)
    setAccessibilityValue(item.badgeText)
    badge.stringValue = item.badgeText ?? ""
    badge.isHidden = item.badgeText == nil
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }
}

private final class Badge: NSTextField {
  init() {
    super.init(frame: .zero)
    font = .systemFont(ofSize: 10, weight: .semibold)
    textColor = .white
    alignment = .center
    isEditable = false
    isBordered = false
    drawsBackground = false
    wantsLayer = true
    layer?.backgroundColor = NSColor.systemRed.cgColor
    setAccessibilityElement(false)
  }

  override func layout() {
    super.layout()
    layer?.cornerRadius = bounds.height / 2
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }
}
#endif

extension PlatformControl {
  /// A bar button's least size, and its badge at the top trailing corner.
  fileprivate func setUp(_ badge: Badge) {
    badge.translatesAutoresizingMaskIntoConstraints = false
    addSubview(badge)
    NSLayoutConstraint.activate([
      widthAnchor.constraint(greaterThanOrEqualToConstant: side),
      heightAnchor.constraint(greaterThanOrEqualToConstant: side),
      badge.topAnchor.constraint(equalTo: topAnchor, constant: 4),
      badge.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
      badge.widthAnchor.constraint(greaterThanOrEqualTo: badge.heightAnchor),
    ])
  }
}
