// The macOS side of scripts/a11y-checks.sh (docs/desktop-a11y.md): what VoiceOver reads from an app, through the AX
// API (AXUIElement). Needs Accessibility access for the terminal that runs it (System Settings → Privacy & Security
// → Accessibility); without it every call fails with kAXErrorAPIDisabled.
//
// Usage:
//   swift a11y-ax.swift dump <pid>              print the app's windows, one element a line
//   swift a11y-ax.swift do <pid> <name> <verb>  perform <verb> (a `verbs` row) on the first element named <name>
//
// Dump line: two spaces of indent per depth, then `role "name" [states] {actions} value=… @ x,y wxh`, with only the
// parts an element has; the name is AXTitle, else AXDescription (where AccessKit puts a label). Bounds come last,
// after ` @ `, relative to the window: a11y-checks.sh compares the text before it, and the dump marks an element
// whose bounds are empty or leave the window with `BAD-BOUNDS` before the ` @ `. Same format as a11y-atspi.py's.
import ApplicationServices
import Foundation

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func string(_ element: AXUIElement, _ name: String) -> String? {
    (attribute(element, name) as? String).flatMap { $0.isEmpty ? nil : $0 }
}

func flag(_ element: AXUIElement, _ name: String) -> Bool? {
    (attribute(element, name) as? NSNumber)?.boolValue
}

func frame(_ element: AXUIElement) -> CGRect? {
    guard let position = attribute(element, kAXPositionAttribute), let size = attribute(element, kAXSizeAttribute)
    else { return nil }
    var origin = CGPoint.zero
    var extent = CGSize.zero
    // SAFETY of the casts: AX returns AXValue for these two attributes.
    AXValueGetValue(position as! AXValue, .cgPoint, &origin)
    AXValueGetValue(size as! AXValue, .cgSize, &extent)
    return CGRect(origin: origin, size: extent)
}

// The states a dump shows, in this order: attribute → word when true. To show another, add a row.
let states: [(String, String)] = [
    (kAXFocusedAttribute, "focused"),
    (kAXSelectedAttribute, "selected"),
    (kAXExpandedAttribute, "expanded"),
    ("AXRequired", "required"),
]

func line(_ element: AXUIElement, _ window: CGRect?) -> String {
    var parts = [string(element, kAXRoleAttribute) ?? "?"]
    if let subrole = string(element, kAXSubroleAttribute) { parts[0] += "/" + subrole }
    if let name = string(element, kAXTitleAttribute) ?? string(element, kAXDescriptionAttribute) {
        parts.append("\"\(name)\"")
    }
    var shown = states.filter { flag(element, $0.0) == true }.map { $0.1 }
    if flag(element, kAXEnabledAttribute) == false { shown.append("disabled") }
    if !shown.isEmpty { parts.append("[" + shown.joined(separator: " ") + "]") }
    var names: CFArray?
    if AXUIElementCopyActionNames(element, &names) == .success, let actions = names as? [String], !actions.isEmpty {
        parts.append("{" + actions.joined(separator: " ") + "}")
    }
    if let value = attribute(element, kAXValueAttribute) {
        if let number = value as? NSNumber {
            let range = [kAXMinValueAttribute, kAXMaxValueAttribute].compactMap { attribute(element, $0) as? NSNumber }
            parts.append("value=\(number)" + (range.count == 2 ? " [\(range[0])..\(range[1])]" : ""))
        } else if let text = value as? String, !text.isEmpty {
            parts.append("value=\"\(text)\"")
        }
    }
    if let box = frame(element) {
        let inside = window.map { $0.contains(box) } ?? true
        if box.width <= 0 || box.height <= 0 || !inside { parts.append("BAD-BOUNDS") }
        let origin = window?.origin ?? .zero
        parts.append("@ \(Int(box.minX - origin.x)),\(Int(box.minY - origin.y)) \(Int(box.width))x\(Int(box.height))")
    }
    return parts.joined(separator: " ")
}

func children(_ element: AXUIElement) -> [AXUIElement] {
    (attribute(element, kAXChildrenAttribute) as? [AXUIElement]) ?? []
}

func walk(_ element: AXUIElement, _ depth: Int, _ window: CGRect?) {
    print(String(repeating: "  ", count: depth) + line(element, window))
    for child in children(element) { walk(child, depth + 1, window) }
}

func windows(_ pid: pid_t) -> [AXUIElement] {
    let app = AXUIElementCreateApplication(pid)
    guard let windows = attribute(app, kAXWindowsAttribute) as? [AXUIElement] else {
        fail("no AX windows for pid \(pid) (is Accessibility access granted to this terminal?)")
    }
    return windows
}

func find(_ element: AXUIElement, _ name: String) -> AXUIElement? {
    if string(element, kAXTitleAttribute) == name || string(element, kAXDescriptionAttribute) == name { return element }
    for child in children(element) { if let hit = find(child, name) { return hit } }
    return nil
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(("a11y-ax: " + message + "\n").data(using: .utf8)!)
    exit(1)
}

// The verbs `do` performs, each through the AX call VoiceOver makes for it. `set-value=N` sets AXValue. To add a
// verb, add a row.
let verbs: [String: (AXUIElement) -> AXError] = [
    "click": { AXUIElementPerformAction($0, kAXPressAction as CFString) },
    "focus": { AXUIElementSetAttributeValue($0, kAXFocusedAttribute as CFString, kCFBooleanTrue) },
    "increment": { AXUIElementPerformAction($0, kAXIncrementAction as CFString) },
    "decrement": { AXUIElementPerformAction($0, kAXDecrementAction as CFString) },
    "scroll-into-view": { AXUIElementPerformAction($0, "AXScrollToVisible" as CFString) },
]

let args = CommandLine.arguments
guard args.count >= 3, let pid = pid_t(args[2]) else { fail("usage: a11y-ax.swift dump <pid> | do <pid> <name> <verb>") }
switch (args[1], args.count) {
case ("dump", 3):
    for window in windows(pid) { walk(window, 0, frame(window)) }
case ("do", 5):
    guard let element = windows(pid).lazy.compactMap({ find($0, args[3]) }).first else {
        fail("no element named \"\(args[3])\"")
    }
    let verb = args[4]
    let result: AXError
    if verb.hasPrefix("set-value="), let value = Double(verb.dropFirst("set-value=".count)) {
        result = AXUIElementSetAttributeValue(element, kAXValueAttribute as CFString, value as CFNumber)
    } else if let perform = verbs[verb] {
        result = perform(element)
    } else {
        fail("unknown verb \(verb); one of \(verbs.keys.sorted().joined(separator: ", ")) or set-value=N")
    }
    if result != .success { fail("\"\(args[3])\" refused \(verb): AXError \(result.rawValue)") }
default:
    fail("usage: a11y-ax.swift dump <pid> | do <pid> <name> <verb>")
}
