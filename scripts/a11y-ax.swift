// The macOS side of scripts/a11y-checks.sh (docs/desktop-a11y.md): what VoiceOver reads from an app, through the AX
// API (AXUIElement). Needs Accessibility access for the terminal that runs it (System Settings → Privacy & Security
// → Accessibility); without it every call fails with kAXErrorAPIDisabled.
//
// Usage:
//   swift a11y-ax.swift dump <pid>              print the app's windows, one element a line
//   swift a11y-ax.swift do <pid> <name> <verb>  perform <verb> (a `verbs` row) on the first element named <name>
//   swift a11y-ax.swift listen <pid> <seconds>  print the app's announcements for <seconds>, one a line
//   swift a11y-ax.swift nodes <pid>             the app's windows as JSON nodes (widgets-checks.py's `Ax`)
//   swift a11y-ax.swift os <pid>                the app's sheets, popovers, menus and windows as JSON (its OS UI)
//   swift a11y-ax.swift press <pid> <title>     AXPress the first element titled <title>, menus included
//   swift a11y-ax.swift click <pid> <x> <y>     a left click at window point x,y (CGEvent); right-click: a right one
//   swift a11y-ax.swift key <pid> <code>…       press virtual key codes together, modifiers first (CGEvent)
//
// Dump line: two spaces of indent per depth, then `role "name" [states] {actions} value=… @ x,y wxh`, with only the
// parts an element has; the name is AXTitle, else AXDescription (where AccessKit puts a label). Bounds come last,
// after ` @ `, relative to the window: a11y-checks.sh compares the text before it, and the dump marks an element
// whose bounds are empty or leave the window with `BAD-BOUNDS` before the ` @ `. Same format as a11y-atspi.py's.
// Event line: `announcement <priority> "text"`: AXAnnouncementRequested, which VoiceOver speaks, raised by
// accesskit_macos for a live region whose text changed and for `Window::announce` (patch 0074).
import AppKit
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

// Everything the app shows: its windows and, while open, its menus (AXMenu children of the application, as
// appium-mac2-driver searches the whole XCUIApplication); the menu bar's own items are left out.
func appElements(_ pid: pid_t) -> [AXUIElement] {
    children(AXUIElementCreateApplication(pid)).filter { string($0, kAXRoleAttribute) != kAXMenuBarRole }
}

func titled(_ element: AXUIElement, _ title: String) -> AXUIElement? {
    if string(element, kAXTitleAttribute) == title { return element }
    for child in children(element) { if let hit = titled(child, title) { return hit } }
    return nil
}

func json(_ value: Any) {
    let data = (try? JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])) ?? Data("[]".utf8)
    print(String(decoding: data, as: UTF8.self))
}

// One node of `nodes`: widgets-checks.py's node shape (id, role, name, value, toggled, focused, bounds).
func node(_ element: AXUIElement, _ window: CGRect) -> [String: Any] {
    let role = string(element, kAXRoleAttribute) ?? "?"
    let value = attribute(element, kAXValueAttribute)
    var out: [String: Any] = ["role": role, "focused": flag(element, kAXFocusedAttribute) ?? false]
    out["id"] = string(element, kAXIdentifierAttribute)
    out["name"] = string(element, kAXTitleAttribute) ?? string(element, kAXDescriptionAttribute)
    if let text = value as? String { out["value"] = text }
    if role == kAXCheckBoxRole, let number = value as? NSNumber { out["toggled"] = number.intValue == 1 }
    if let box = frame(element) {
        out["bounds"] = [box.minX - window.minX, box.minY - window.minY, box.width, box.height]
    }
    return out
}

func collect(_ element: AXUIElement, _ window: CGRect, _ into: inout [[String: Any]]) {
    into.append(node(element, window))
    for child in children(element) { collect(child, window, &into) }
}

// The OS UI's containers (appium-mac2-driver's element types, as XCTest maps them from AX roles), each with the text
// and buttons inside it in tree order: widgets-checks.py's `Ax.os_up` and `os_button` choose among them.
let osRoles: Set<String> = [kAXSheetRole, "AXPopover", kAXMenuRole, kAXWindowRole]

func osElements(_ element: AXUIElement, _ into: inout [[String: Any]]) {
    let role = string(element, kAXRoleAttribute) ?? ""
    if osRoles.contains(role) {
        var texts: [String] = [], buttons: [[String: Any]] = []
        func gather(_ e: AXUIElement) {
            let r = string(e, kAXRoleAttribute) ?? ""
            for text in [string(e, kAXTitleAttribute), attribute(e, kAXValueAttribute) as? String] {
                if let text, !text.isEmpty { texts.append(text) }
            }
            if r == kAXButtonRole || r == kAXMenuItemRole, let title = string(e, kAXTitleAttribute) {
                buttons.append(["title": title, "role": r])
            }
            for child in children(e) { gather(child) }
        }
        gather(element)
        var out: [String: Any] = ["role": role, "texts": texts, "buttons": buttons]
        out["subrole"] = string(element, kAXSubroleAttribute)
        out["title"] = string(element, kAXTitleAttribute)
        into.append(out)
    }
    for child in children(element) { osElements(child, &into) }
}

// Modifier key codes → the flag their key-down sets. To add one: a row.
let modifiers: [CGKeyCode: CGEventFlags] = [56: .maskShift, 58: .maskAlternate, 59: .maskControl, 55: .maskCommand]

func post(_ events: [CGEvent?]) {
    for event in events {
        event?.post(tap: .cghidEventTap)
        usleep(20_000)
    }
}

func activate(_ pid: pid_t) {
    NSRunningApplication(processIdentifier: pid)?.activate()
    usleep(100_000)
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(("a11y-ax: " + message + "\n").data(using: .utf8)!)
    exit(1)
}

// The clicks at a window point: verb → the button's down and up events. `right-click` is appium-mac2-driver's
// rightClick at a coordinate (WebDriverAgentMac FBElementCommands.m `handleRightClickCoordinate` @
// cd3b05be232bb16e8dc121133c66248e6e9f9c3c, Apache-2.0, third_party/appium/PORTED.md) as the CGEvents XCTest posts
// for it. To add a button: a row.
let clicks: [String: (CGEventType, CGEventType, CGMouseButton)] = [
    "click": (.leftMouseDown, .leftMouseUp, .left),
    "right-click": (.rightMouseDown, .rightMouseUp, .right),
]

// The verbs `do` performs, each through the AX call VoiceOver makes for it. `set-value=N` sets AXValue. To add a
// verb, add a row.
let verbs: [String: (AXUIElement) -> AXError] = [
    "click": { AXUIElementPerformAction($0, kAXPressAction as CFString) },
    "focus": { AXUIElementSetAttributeValue($0, kAXFocusedAttribute as CFString, kCFBooleanTrue) },
    "increment": { AXUIElementPerformAction($0, kAXIncrementAction as CFString) },
    "decrement": { AXUIElementPerformAction($0, kAXDecrementAction as CFString) },
    "scroll-into-view": { AXUIElementPerformAction($0, "AXScrollToVisible" as CFString) },
]

// NSAccessibilityPriorityLevel (the announcement's AXPriority), as event lines name it.
let priorities: [Int: String] = [10: "low", 50: "polite", 90: "assertive"]

func listen(_ pid: pid_t, _ seconds: Double) {
    var observer: AXObserver?
    let heard: AXObserverCallbackWithInfo = { _, _, _, info, _ in
        let fields = info as? [String: Any] ?? [:]
        let text = fields["AXAnnouncementKey"] as? String ?? ""
        let priority = (fields["AXPriorityKey"] as? NSNumber).map { priorities[$0.intValue] ?? "\($0)" } ?? "polite"
        print("announcement \(priority) \"\(text)\"")
        fflush(stdout)
    }
    guard AXObserverCreateWithInfoCallback(pid, heard, &observer) == .success, let observer else {
        fail("cannot observe pid \(pid) (is Accessibility access granted to this terminal?)")
    }
    let app = AXUIElementCreateApplication(pid)
    let added = AXObserverAddNotification(observer, app, "AXAnnouncementRequested" as CFString, nil)
    if added != .success { fail("cannot listen for announcements: AXError \(added.rawValue)") }
    CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer), .defaultMode)
    CFRunLoopRunInMode(.defaultMode, seconds, false)
}

let args = CommandLine.arguments
guard args.count >= 3, let pid = pid_t(args[2]) else { fail("usage: a11y-ax.swift dump <pid> | do <pid> <name> <verb> | listen <pid> <seconds>") }
switch (args[1], args.count) {
case ("dump", 3):
    for window in windows(pid) { walk(window, 0, frame(window)) }
case ("listen", 4):
    listen(pid, Double(args[3]) ?? 10)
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
case ("nodes", 3):
    var found: [[String: Any]] = []
    for window in windows(pid) { collect(window, frame(window) ?? .zero, &found) }
    json(found)
case ("os", 3):
    var found: [[String: Any]] = []
    for element in appElements(pid) { osElements(element, &found) }
    json(found)
case ("press", 4):
    guard let element = appElements(pid).lazy.compactMap({ titled($0, args[3]) }).first else {
        fail("no element titled \"\(args[3])\"")
    }
    let result = AXUIElementPerformAction(element, kAXPressAction as CFString)
    if result != .success { fail("\"\(args[3])\" refused AXPress: AXError \(result.rawValue)") }
case (let verb, 5) where clicks[verb] != nil:
    guard let window = windows(pid).first.flatMap(frame), let x = Double(args[3]), let y = Double(args[4]),
          let click = clicks[verb] else {
        fail("\(verb): no window, or x and y are not numbers")
    }
    activate(pid)
    let at = CGPoint(x: window.minX + x, y: window.minY + y)
    post([CGEvent(mouseEventSource: nil, mouseType: click.0, mouseCursorPosition: at, mouseButton: click.2),
          CGEvent(mouseEventSource: nil, mouseType: click.1, mouseCursorPosition: at, mouseButton: click.2)])
case ("key", 4...):
    let codes = args[3...].compactMap { CGKeyCode($0) }
    let flags = codes.compactMap { modifiers[$0] }.reduce(CGEventFlags()) { $0.union($1) }
    activate(pid)
    let downs = codes.map { code -> CGEvent? in
        let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: true)
        event?.flags = flags
        return event
    }
    let ups = codes.reversed().map { code -> CGEvent? in
        let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: false)
        event?.flags = flags
        return event
    }
    post(downs + ups)
default:
    fail("usage: a11y-ax.swift dump|nodes|os <pid> | do <pid> <name> <verb> | press <pid> <title> | click|right-click <pid> <x> <y> | key <pid> <code>… | listen <pid> <seconds>")
}
