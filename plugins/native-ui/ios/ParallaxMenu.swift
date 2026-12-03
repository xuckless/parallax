// The popup menu at a point (popup_menu, and .native_context_menu after GPUI's long press or right click):
// UIEditMenuInteraction, Apple's menu at a point from code. Parallax's glue; the rows arrive as
// react-native-menu's action dictionaries (JSON from src/menu.rs) and become UIKit elements through its
// RCTMenuAction (RCTMenuItem.swift). UIKit's edit menu draws no check marks and no lifted preview.

import UIKit

// Rust's side (src/ios.rs), plain C types only.
@_silgen_name("parallax_native_ui_answer_menu")
func rustAnswerMenu(_ token: UInt64, _ id: UnsafePointer<CChar>?)

/// RCTMenuAction's dictionaries from Rust's JSON, as UIMenu children whose handler gets each action's id.
func parallaxMenuElements(_ json: String, _ handler: @escaping (String) -> Void) -> [UIMenuElement] {
    guard let data = json.data(using: .utf8),
          let actions = (try? JSONSerialization.jsonObject(with: data)) as? [NSDictionary] else {
        return []
    }
    return actions.map { details in
        RCTMenuAction(details: details).createUIMenuElement { action in handler(action.identifier.rawValue) }
    }
}

/// One popup menu, answered once through its token.
final class ParallaxPopupMenu: NSObject, UIEditMenuInteractionDelegate {
    let token: UInt64
    let json: String
    private var answered = false

    init(token: UInt64, json: String) {
        self.token = token
        self.json = json
    }

    func editMenuInteraction(_ interaction: UIEditMenuInteraction, menuFor configuration: UIEditMenuConfiguration, suggestedActions: [UIMenuElement]) -> UIMenu? {
        let children = parallaxMenuElements(json) { [weak self] id in self?.answer(id) }
        return UIMenu(title: "", identifier: nil, children: children)
    }

    func editMenuInteraction(_ interaction: UIEditMenuInteraction, willDismissMenuFor configuration: UIEditMenuConfiguration, animator: UIEditMenuInteractionAnimating) {
        // A choice runs its handler before the menu goes; otherwise it was dismissed.
        animator.addCompletion { [weak self] in
            self?.answer(nil)
            interaction.view?.removeInteraction(interaction)
            // A menu opened from this one's choice may be the one kept now: only this menu lets go of itself.
            if ParallaxPopupMenus.shown === self {
                ParallaxPopupMenus.shown = nil
            }
        }
    }

    private func answer(_ id: String?) {
        if answered { return }
        answered = true
        if let id = id {
            id.withCString { rustAnswerMenu(token, $0) }
        } else {
            rustAnswerMenu(token, nil)
        }
    }
}

/// The menu shown, kept alive here: UIEditMenuInteraction holds its delegate weakly (UIKit forces the state).
enum ParallaxPopupMenus {
    static var shown: NSObject?
}

/// Shows a menu of `json`'s actions at (x, y) in GPUI's view; the choice (or nil) goes to Rust with `token`.
@_cdecl("parallax_native_ui_popup_menu")
public func parallaxPopupMenu(_ token: UInt64, _ viewPointer: UnsafeMutableRawPointer, _ x: Double, _ y: Double, _ json: UnsafePointer<CChar>) {
    let view = Unmanaged<UIView>.fromOpaque(viewPointer).takeUnretainedValue()
    let json = String(cString: json)
    // UIKit shows no menu without rows, and then never says it closed: answer the dismissal now.
    if parallaxMenuElements(json, { _ in }).isEmpty {
        rustAnswerMenu(token, nil)
        return
    }
    let delegate = ParallaxPopupMenu(token: token, json: json)
    ParallaxPopupMenus.shown = delegate
    let interaction = UIEditMenuInteraction(delegate: delegate)
    view.addInteraction(interaction)
    interaction.presentEditMenu(with: UIEditMenuConfiguration(identifier: nil, sourcePoint: CGPoint(x: x, y: y)))
}
