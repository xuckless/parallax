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
  override func setIcon(_ icon: Icon?) { control.configuration?.image = icon.flatMap { .symbol($0.symbol) } }

  override func setItems(_ items: [MenuItem]) {
    control.menu = UIMenu(
      children: items.map { item in
        var attributes: UIMenuElement.Attributes = []
        if item.destructive { attributes.insert(.destructive) }
        if !item.enabled { attributes.insert(.disabled) }
        return UIAction(
          title: item.title, image: item.icon.flatMap { .symbol($0.symbol) }, attributes: attributes,
          state: item.checked ? .on : .off
        ) { [weak self] _ in self?.emitChosen(item.id) }
      })
  }

  override func renew() {
    super.renew()
    control.contextMenuInteraction?.dismissMenu()
  }

  override func disconnect() {
    super.disconnect()
    control.menu = nil
  }
  #else
  private let control = NSPopUpButton(frame: .zero, pullsDown: true)

  override init() {
    super.init()
    control.autoenablesItems = false
    listen(to: control, #selector(chosen))
  }

  override func done() {
    // A pull-down shows its first item as itself.
    let face = NSMenuItem(title: props.title, action: nil, keyEquivalent: "")
    face.image = props.icon.flatMap { .symbol($0.symbol) }
    control.menu?.items = [face] + props.items.map { item in
      let row = NSMenuItem(title: item.title, action: nil, keyEquivalent: "")
      row.image = item.icon.flatMap { .symbol($0.symbol) }
      row.state = item.checked ? .on : .off
      row.isEnabled = item.enabled
      row.representedObject = item.id
      return row
    }
    // AppKit's menus have no destructive look, so `destructive` shows nothing here.
  }

  @objc private func chosen() {
    if let id = control.selectedItem?.representedObject as? String { emitChosen(id) }
  }

  override func renew() {
    super.renew()
    control.menu?.cancelTracking()
  }
  #endif

  override var view: PlatformView { control }

  override func setEnabled(_ enabled: Bool) { control.isEnabled = enabled }
}
