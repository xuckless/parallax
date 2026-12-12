import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIButton` and its configurations, `NSButton` and its bezels.
final class ButtonInlay: ButtonInlayBase {
  #if canImport(UIKit)
  private let control = UIButton()
  #else
  private let control = SpinnerButton()
  #endif

  override init() {
    super.init()
    #if canImport(UIKit)
    listen(to: control, #selector(pressed), for: .touchUpInside)
    #else
    listen(to: control, #selector(pressed))
    #endif
  }

  override var view: PlatformView { control }

  @objc private func pressed() {
    if !props.showSpinner { sendPressedEvent() }
  }

  #if canImport(UIKit)
  override func propsChanged() {
    let look = Self.look(props.style)
    var configuration = look.configuration
    configuration.title = props.title.isEmpty ? nil : props.title
    configuration.image = props.icon?.image
    configuration.imagePadding = 6
    configuration.showsActivityIndicator = props.showSpinner
    // UIKit's own destructive role draws nothing: a filled button takes its colour as the fill, the others as ink.
    let tint = props.tintColor ?? (props.role == .destructive ? .systemRed : nil)
    if look.isFilled {
      configuration.baseBackgroundColor = tint
    } else {
      configuration.baseForegroundColor = tint
    }
    if control.configuration != configuration { control.configuration = configuration }
    control.isEnabled = props.enabled
  }

  /// To add a style, add its row; `isFilled` is whether its tint is its fill.
  private static func look(_ style: ButtonStyle) -> (configuration: UIButton.Configuration, isFilled: Bool) {
    switch style {
    case .filled: return (.filled(), true)
    case .tonal: return (.tinted(), false)
    case .bordered: return (.gray(), false)
    case .plain: return (.plain(), false)
    case .glass:
      if #available(iOS 26.0, *) { return (.glass(), false) }
      return (.tinted(), false)
    }
  }
  #else
  override func propsChanged() {
    let look = Self.look(props.style)
    let destructive: NSColor? = props.role == .destructive ? .systemRed : nil
    let tint = props.tintColor ?? destructive
    control.bezelStyle = look.bezel
    control.isBordered = props.style != .plain
    control.bezelColor = tint ?? (look.isFilled ? .controlAccentColor : nil)
    control.contentTintColor = props.style == .plain ? tint ?? .controlAccentColor : nil
    if #available(macOS 26.0, *) { control.tintProminence = look.isFilled ? .primary : .secondary }
    control.hasDestructiveAction = props.role == .destructive
    control.title = props.title
    control.show(props.icon?.image, isBusy: props.showSpinner)
    control.isEnabled = props.enabled
  }

  /// To add a style, add its row; `isFilled` is whether it has the accent when the app names no tint.
  private static func look(_ style: ButtonStyle) -> (bezel: NSButton.BezelStyle, isFilled: Bool) {
    switch style {
    case .filled: return (.push, true)
    case .tonal, .bordered, .plain: return (.push, false)
    case .glass:
      if #available(macOS 26.0, *) { return (.glass, false) }
      return (.push, false)
    }
  }
  #endif
}

#if !canImport(UIKit)
/// A button whose image makes way for a spinner, as `UIButton`'s `showsActivityIndicator` does.
private final class SpinnerButton: NSButton {
  private var spinner: NSProgressIndicator?

  func show(_ image: NSImage?, isBusy: Bool) {
    spinner?.removeFromSuperview()
    spinner = nil
    // An empty image keeps the spinner's room.
    self.image = isBusy ? NSImage(size: NSSize(width: 16, height: 16)) : image
    imagePosition = title.isEmpty ? .imageOnly : .imageLeading
    imageHugsTitle = true
    guard isBusy else { return }
    let spinner = NSProgressIndicator()
    spinner.style = .spinning
    spinner.controlSize = .small
    spinner.startAnimation(nil)
    addSubview(spinner)
    self.spinner = spinner
    needsLayout = true
  }

  override func layout() {
    super.layout()
    if let spinner, let cell { spinner.frame = cell.imageRect(forBounds: bounds) }
  }
}
#endif
