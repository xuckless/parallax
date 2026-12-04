// Ported from react-native-menu/menu ios/Shared/MenuViewImplementation.swift @ v2.4.0
// (818dd7bdce68ad1c2c4bb09accd0b190dc26efae). Copyright (c) 2020 Jesse Katsumata. MIT, see
// third_party/react-native-community/LICENSE-MENU.
// Dropped: `themeVariant`, `hitSlop` and `point(inside:with:)`, `reactSetFrame` (React Native's view props).
// Parallax's popup menu (ParallaxMenu.swift) subclasses it and opens it with `performPrimaryAction()`.
//
//  MenuViewImplementation.swift
//  react-native-menu
//
//  Created by Jesse Katsumata on 11/3/20.
//

import UIKit
@available(iOS 14.0, *)
@objc(MenuViewImplementation)
public class MenuViewImplementation: UIButton {

    @objc public var actions: [NSDictionary]? {
        didSet {
            guard let actions = self.actions else {
                return
            }
            _actions.removeAll()
            actions.forEach { menuAction in
                _actions.append(RCTMenuAction(details: menuAction).createUIMenuElement({action in self.sendButtonAction(action)}))
            }
            self.setup()
        }
    }

    private var _actions: [UIMenuElement] = [];

    private var _title: String = "";
    @objc public var title: NSString? {
        didSet {
            guard let title = self.title else {
                return
            }
            self._title = title as String
            self.setup()
        }
    }

    @objc public var shouldOpenOnLongPress: Bool = false {
        didSet {
            self.setup()
        }
    }

    // The `preferredMenuElementOrder` prop. Named apart from UIButton's own
    // `preferredMenuElementOrder`, which UIKit only applies to a configuration
    // it builds itself; this class builds its own in
    // configurationForMenuAtLocation, so it applies the order there.
    @objc public var menuElementOrder: NSString?

    override init(frame: CGRect) {
        super.init(frame: frame)
        let interaction = UIContextMenuInteraction(delegate: self)
        self.addInteraction(interaction)
        self.setup()
    }

    public override func contextMenuInteraction(_ interaction: UIContextMenuInteraction, configurationForMenuAtLocation location: CGPoint) -> UIContextMenuConfiguration? {
        sendMenuOpen()
        let configuration = UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { [weak self] _ in
            guard let self = self else { return nil }
            return self.menu
        }
        if #available(iOS 16.0, *) {
            switch menuElementOrder {
            case "fixed":
                configuration.preferredMenuElementOrder = .fixed
            case "priority":
                configuration.preferredMenuElementOrder = .priority
            default:
                configuration.preferredMenuElementOrder = .automatic
            }
        }
        return configuration
    }

    public override func contextMenuInteraction(_ interaction: UIContextMenuInteraction, willEndFor configuration: UIContextMenuConfiguration, animator: UIContextMenuInteractionAnimating?) {
        sendMenuClose()
    }

    func setup () {
        let menu = UIMenu(title: _title,
            identifier: nil,
            children: self._actions)

        self.menu = menu
        self.showsMenuAsPrimaryAction = !shouldOpenOnLongPress
    }

    required init?(coder aDecoder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    @objc func sendButtonAction(_ action: UIAction) {
        // NO-OP (should be overriden by parent)
    }

    @objc func sendMenuClose() {
        // NO-OP (should be overriden by parent)
    }

    @objc func sendMenuOpen() {
        // NO-OP (should be overriden by parent)
    }
}
