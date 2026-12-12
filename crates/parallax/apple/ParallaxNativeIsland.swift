// An island of a Parallax app in a SwiftUI or UIKit page: `ParallaxNativeIsland("feed")`, or `ParallaxNativeIslandView`
// where views are made by hand. Parallax decides when an island's window opens, rests and closes
// (crates/parallax/src/native_island.rs); this says where the view is and places what it is given.
// docs/native-islands.md.

import ParallaxNativeIslandsRust
import SwiftUI
import UIKit

/// Who gets the pointer (fingers, mouse, trackpad) over an island. The same three policies as everywhere in Parallax;
/// docs/native-islands.md says what iOS does not settle yet.
public enum ParallaxNativeIslandPointerInput: Sendable {
  /// The page alone: the island only shows.
  case pageOnly
  /// Both: taps and presses are the island's, and a drag the page can scroll with is the page's.
  case sharedWithPage
  /// The island alone: the page does not scroll for a touch that starts on it (a map, a canvas, a list inside).
  case islandOnly
}

/// What an island's place in the page shows.
public enum ParallaxNativeIslandDisplayState: Equatable, Sendable {
  /// The placeholder: the island has no window, or none that has drawn.
  case placeholder
  case island
  /// The placeholder, for `reason`, which is also in the log. Scrolling away and back tries again.
  case placeholderAfterFailure(reason: String)
}

/// Sends messages to an island that `ParallaxNativeIsland` shows: hold one in the page's state and pass it in.
@MainActor
public final class ParallaxNativeIslandMessageSender {
  fileprivate weak var view: ParallaxNativeIslandView? {
    didSet {
      guard let view else { return }
      for (name, payloadJSON) in waiting { view.sendMessageToIsland(name, payloadJSON: payloadJSON) }
      waiting = []
    }
  }
  /// Sent before the island was on the page.
  private var waiting: [(String, String)] = []

  public init() {}

  /// `payloadJSON` is text the two apps agree on.
  public func sendMessageToIsland(_ name: String, payloadJSON: String = "") {
    guard let view else { return waiting.append((name, payloadJSON)) }
    view.sendMessageToIsland(name, payloadJSON: payloadJSON)
  }
}

/// The island `name` of the Parallax app. Give it a size, as any view without one of its own; `placeholder` shows until
/// the island draws. Another `name` or `argumentsJSON` is another island.
public struct ParallaxNativeIsland<Placeholder: View>: View {
  let name: String
  let argumentsJSON: String
  let pointerInput: ParallaxNativeIslandPointerInput
  let messageSender: ParallaxNativeIslandMessageSender?
  let onMessageFromIsland: (_ name: String, _ payloadJSON: String) -> Void
  let placeholder: Placeholder

  public init(
    _ name: String, argumentsJSON: String = "", pointerInput: ParallaxNativeIslandPointerInput = .sharedWithPage,
    messageSender: ParallaxNativeIslandMessageSender? = nil,
    onMessageFromIsland: @escaping (_ name: String, _ payloadJSON: String) -> Void = { _, _ in },
    @ViewBuilder placeholder: () -> Placeholder
  ) {
    self.name = name
    self.argumentsJSON = argumentsJSON
    self.pointerInput = pointerInput
    self.messageSender = messageSender
    self.onMessageFromIsland = onMessageFromIsland
    self.placeholder = placeholder()
  }

  public var body: some View {
    Shown(island: self).id([name, argumentsJSON])
  }
}

extension ParallaxNativeIsland where Placeholder == Color {
  public init(
    _ name: String, argumentsJSON: String = "", pointerInput: ParallaxNativeIslandPointerInput = .sharedWithPage,
    messageSender: ParallaxNativeIslandMessageSender? = nil,
    onMessageFromIsland: @escaping (_ name: String, _ payloadJSON: String) -> Void = { _, _ in }
  ) {
    self.init(
      name, argumentsJSON: argumentsJSON, pointerInput: pointerInput, messageSender: messageSender,
      onMessageFromIsland: onMessageFromIsland
    ) { Color.clear }
  }
}

private struct Shown<Placeholder: View>: View {
  let island: ParallaxNativeIsland<Placeholder>
  @State private var state = ParallaxNativeIslandDisplayState.placeholder

  var body: some View {
    ZStack {
      Represented(island: island, state: $state)
      if state != .island { island.placeholder }
    }
  }
}

private struct Represented<Placeholder: View>: UIViewRepresentable {
  let island: ParallaxNativeIsland<Placeholder>
  @Binding var state: ParallaxNativeIslandDisplayState

  func makeUIView(context: Context) -> ParallaxNativeIslandView {
    ParallaxNativeIslandView(island.name, argumentsJSON: island.argumentsJSON)
  }

  func updateUIView(_ view: ParallaxNativeIslandView, context: Context) {
    view.pointerInput = island.pointerInput
    view.onMessageFromIsland = island.onMessageFromIsland
    view.onDisplayStateChange = { state = $0 }
    if let sender = island.messageSender, sender.view !== view { sender.view = view }
  }

  static func dismantleUIView(_ view: ParallaxNativeIslandView, coordinator: ()) {
    view.closeIsland()
  }
}

/// The island `name` in a UIKit page. Parallax's view controller goes into the nearest one above this view; the island
/// closes with the view.
public final class ParallaxNativeIslandView: UIView {
  public var onMessageFromIsland: (_ name: String, _ payloadJSON: String) -> Void = { _, _ in }
  public var onDisplayStateChange: (ParallaxNativeIslandDisplayState) -> Void = { _ in }
  /// Shows until the island draws.
  public var placeholder: UIView? {
    didSet {
      oldValue?.removeFromSuperview()
      if let placeholder { insertSubview(placeholder, at: 0) }
    }
  }
  public var pointerInput = ParallaxNativeIslandPointerInput.sharedWithPage {
    didSet {
      hold.isEnabled = pointerInput == .islandOnly
      controller?.view.isUserInteractionEnabled = pointerInput != .pageOnly
    }
  }

  private let hold = HoldTouches()
  private var controller: UIViewController?
  /// 0: none, or closed.
  private var island: Int32 = 0

  public init(_ name: String, argumentsJSON: String = "") {
    super.init(frame: .zero)
    hold.isEnabled = false
    addGestureRecognizer(hold)
    let relay = Unmanaged.passRetained(Relay(self)).toOpaque()
    island = calls.open(name, argumentsJSON, relay, hear)
    if island == 0 {
      Unmanaged<Relay>.fromOpaque(relay).release()
      let failed = { [weak self] in
        self?.onDisplayStateChange(.placeholderAfterFailure(reason: "no island named \(name)"))
      }
      DispatchQueue.main.async { failed() }
    } else {
      relays[island] = relay
      Watch.start()
      watched.add(self)
    }
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }

  deinit {
    let island = island
    MainActor.assumeIsolated { closeInRust(island) }
  }

  /// `payloadJSON` is text the two apps agree on.
  public func sendMessageToIsland(_ name: String, payloadJSON: String = "") {
    calls.send(island, name, payloadJSON)
  }

  /// Ends the island before its view goes.
  public func closeIsland() {
    closeInRust(island)
    island = 0
    take()
  }

  public override func layoutSubviews() {
    super.layoutSubviews()
    placeholder?.frame = bounds
    controller?.view.frame = bounds
  }

  public override func didMoveToWindow() {
    super.didMoveToWindow()
    adopt()
    report()
  }

  fileprivate func told(_ told: ParallaxNativeIslandTold, _ controller: UIViewController?, _ name: String, _ json: String) {
    switch told {
    case .waiting:
      take()
      placeholder?.isHidden = false
      onDisplayStateChange(.placeholder)
    case .place:
      self.controller = controller
      adopt()
    case .live:
      placeholder?.isHidden = true
      onDisplayStateChange(.island)
    case .failed:
      onDisplayStateChange(.placeholderAfterFailure(reason: json))
    case .message:
      onMessageFromIsland(name, json)
    }
  }

  /// Parallax's view controller, in the one this view is in now: a child, as UIKit's containers ask, so it hears of
  /// the page's appearance, size and traits.
  private func adopt() {
    guard let controller, window != nil else { return }
    var responder: UIResponder? = self
    while let next = responder, !(next is UIViewController) { responder = next.next }
    let parent = responder as? UIViewController
    if controller.parent !== parent {
      controller.willMove(toParent: nil)
      controller.removeFromParent()
      parent?.addChild(controller)
    }
    controller.view.frame = bounds
    controller.view.isUserInteractionEnabled = pointerInput != .pageOnly
    controller.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    if controller.view.superview !== self { addSubview(controller.view) }
    if let parent { controller.didMove(toParent: parent) }
  }

  private func take() {
    // Parallax took it out of the page as its window closed.
    controller = nil
  }

  /// Tells Parallax where the view is: nowhere while it is in no window or hidden.
  fileprivate func report() {
    guard island != 0 else { return }
    let nowhere = ParallaxNativeIslandRect(.zero)
    guard let window else { return calls.moved(island, nowhere, nowhere) }
    var seen = window.bounds
    var above: UIView? = self
    while let view = above {
      if view.isHidden { return calls.moved(island, nowhere, nowhere) }
      if view !== self, view.clipsToBounds { seen = seen.intersection(view.convert(view.bounds, to: nil)) }
      above = view.superview
    }
    guard !seen.isNull else { return calls.moved(island, nowhere, nowhere) }
    calls.moved(island, ParallaxNativeIslandRect(convert(bounds, to: nil)), ParallaxNativeIslandRect(seen))
  }
}

extension ParallaxNativeIslandRect {
  fileprivate init(_ rect: CGRect) {
    self.init(x: rect.minX, y: rect.minY, width: rect.width, height: rect.height)
  }
}

/// What Rust holds for an island, so a view that goes first leaves nothing behind.
private final class Relay {
  weak var view: ParallaxNativeIslandView?
  init(_ view: ParallaxNativeIslandView) { self.view = view }
}

@MainActor private let calls = parallax_native_islands().pointee
@MainActor private var relays: [Int32: UnsafeMutableRawPointer] = [:]
@MainActor private let watched = NSHashTable<ParallaxNativeIslandView>.weakObjects()

@MainActor private func closeInRust(_ island: Int32) {
  guard let relay = relays.removeValue(forKey: island) else { return }
  calls.close(island)
  Unmanaged<Relay>.fromOpaque(relay).release()
}

private let hear: ParallaxNativeIslandHear = { context, told, controller, name, json in
  guard let context, let name, let json, let told = ParallaxNativeIslandTold(rawValue: told) else { return }
  let relay = Unmanaged<Relay>.fromOpaque(context).takeUnretainedValue()
  let controller = controller.map { Unmanaged<UIViewController>.fromOpaque($0).takeUnretainedValue() }
  let (about, text) = (String(cString: name), String(cString: json))
  DispatchQueue.main.async { relay.view?.told(told, controller, about, text) }
}

/// Looks where the islands are as each turn of the main run loop ends, after UIKit laid the page out: every scroll,
/// animation and layout passes there, whichever framework made it, and an idle app has no turns.
@MainActor private enum Watch {
  private static var observer: CFRunLoopObserver?

  static func start() {
    guard observer == nil else { return }
    // Past Core Animation's commit, which runs at 2000000.
    let order = 2_000_001
    let look = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, order) { _, _ in
      MainActor.assumeIsolated {
        for island in watched.allObjects { island.report() }
      }
    }
    CFRunLoopAddObserver(CFRunLoopGetMain(), look, .commonModes)
    observer = look
  }
}

/// Fails only once its touches end, and the scroll views around it wait for that: the page stays still under a touch
/// the island has.
private final class HoldTouches: UIGestureRecognizer, UIGestureRecognizerDelegate {
  private var down: Set<UITouch> = []

  init() {
    super.init(target: nil, action: nil)
    cancelsTouchesInView = false
    delaysTouchesEnded = false
    delegate = self
  }

  override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) { down.formUnion(touches) }
  override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { lift(touches) }
  override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { lift(touches) }
  override func reset() { down = [] }

  private func lift(_ touches: Set<UITouch>) {
    down.subtract(touches)
    if down.isEmpty { state = .failed }
  }

  func gestureRecognizer(
    _ recognizer: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer
  ) -> Bool {
    guard let scroller = other.view as? UIScrollView, let view else { return false }
    return other === scroller.panGestureRecognizer && view.isDescendant(of: scroller)
  }
}
