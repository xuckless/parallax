import parallax_inlay

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `UIButton` with a `UIMenu`, `NSPopUpButton` as a pull-down.
final class MenuButtonInlay: MenuButtonInlayBase {
  #if canImport(UIKit)
  private let control = UIButton(configuration: .gray())

  override init() {
    super.init()
    control.showsMenuAsPrimaryAction = true
    control.configuration?.imagePadding = 6
  }

  override func setTitle(_ title: String) { control.configuration?.title = title.isEmpty ? nil : title }
  override func setIcon(_ icon: InlayIcon?) { control.configuration?.image = icon?.image }

  override func setItems(_ items: [MenuItem]) {
    control.menu = UIMenu(
      children: items.map { item in
        var attributes: UIMenuElement.Attributes = []
        if item.destructive { attributes.insert(.destructive) }
        if !item.enabled { attributes.insert(.disabled) }
        return UIAction(
          title: item.title, image: item.icon?.image, attributes: attributes,
          state: item.checked ? .on : .off
        ) { [weak self] _ in self?.sendItemChosenEvent(item.id) }
      })
  }

  override func resetForNextInlay() {
    super.resetForNextInlay()
    control.contextMenuInteraction?.dismissMenu()
  }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    control.menu = nil
  }
  #else
  private let control = NSPopUpButton(frame: .zero, pullsDown: true)

  override init() {
    super.init()
    control.autoenablesItems = false
    listen(to: control, #selector(chosen))
  }

  override func propsChanged() {
    // A pull-down shows its first item as itself.
    let face = NSMenuItem(title: props.title, action: nil, keyEquivalent: "")
    face.image = props.icon?.image
    control.menu?.items = [face] + props.items.map { item in
      let row = NSMenuItem(title: item.title, action: nil, keyEquivalent: "")
      row.image = item.icon?.image
      row.state = item.checked ? .on : .off
      row.isEnabled = item.enabled
      row.representedObject = item.id
      return row
    }
    // AppKit's menus have no destructive look, so `destructive` shows nothing here.
  }

  @objc private func chosen() {
    if let id = control.selectedItem?.representedObject as? String { sendItemChosenEvent(id) }
  }

  override func resetForNextInlay() {
    super.resetForNextInlay()
    control.menu?.cancelTracking()
  }
  #endif

  override var view: PlatformView { control }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }
}
