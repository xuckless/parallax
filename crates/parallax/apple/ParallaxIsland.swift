// An island of a Parallax app in a SwiftUI or UIKit page: `ParallaxIsland("feed")`, or `ParallaxIslandView` where views
// are made by hand. Parallax decides when an island's window opens, rests and closes (crates/parallax/src/island.rs);
// this says where the view is and places what it is given. docs/native-islands.md.

import ParallaxCore
import SwiftUI
import UIKit

/// Who a finger on an island moves first.
public enum ParallaxIslandTouch: Sendable {
  /// The page: a drag across the island scrolls the page it is in. What the island does with taps stays its own.
  case page
  /// The island: the page does not scroll for a touch that starts on it (a map, a canvas, a list inside).
  case island
}

public enum ParallaxIslandPhase: Equatable, Sendable {
  /// No window, or none that has drawn: the poster shows.
  case waiting
  case live
  /// Why; also in the log. The poster stays, and scrolling away and back tries again.
  case failed(String)
}

/// Sends messages to an island that `ParallaxIsland` shows: hold one in the page's state and pass it in.
@MainActor
public final class ParallaxIslandLink {
  fileprivate weak var view: ParallaxIslandView? {
    didSet {
      guard let view else { return }
      for (name, json) in waiting { view.send(name, json) }
      waiting = []
    }
  }
  /// Sent before the island was on the page.
  private var waiting: [(String, String)] = []

  public init() {}

  public func send(_ name: String, _ json: String = "") {
    guard let view else { return waiting.append((name, json)) }
    view.send(name, json)
  }
}

/// The island `name` of the Parallax app. Give it a size, as any view without one of its own; `poster` shows until the
/// island draws. Another `name` or `args` is another island.
public struct ParallaxIsland<Poster: View>: View {
  let name: String
  let args: String
  let touch: ParallaxIslandTouch
  let link: ParallaxIslandLink?
  let onMessage: (String, String) -> Void
  let poster: Poster

  public init(
    _ name: String, args: String = "", touch: ParallaxIslandTouch = .page, link: ParallaxIslandLink? = nil,
    onMessage: @escaping (String, String) -> Void = { _, _ in }, @ViewBuilder poster: () -> Poster
  ) {
    self.name = name
    self.args = args
    self.touch = touch
    self.link = link
    self.onMessage = onMessage
    self.poster = poster()
  }

  public var body: some View {
    Shown(island: self).id([name, args])
  }
}

extension ParallaxIsland where Poster == Color {
  public init(
    _ name: String, args: String = "", touch: ParallaxIslandTouch = .page, link: ParallaxIslandLink? = nil,
    onMessage: @escaping (String, String) -> Void = { _, _ in }
  ) {
    self.init(name, args: args, touch: touch, link: link, onMessage: onMessage) { Color.clear }
  }
}

private struct Shown<Poster: View>: View {
  let island: ParallaxIsland<Poster>
  @State private var phase = ParallaxIslandPhase.waiting

  var body: some View {
    ZStack {
      Represented(island: island, phase: $phase)
      if phase != .live { island.poster }
    }
  }
}

private struct Represented<Poster: View>: UIViewRepresentable {
  let island: ParallaxIsland<Poster>
  @Binding var phase: ParallaxIslandPhase

  func makeUIView(context: Context) -> ParallaxIslandView {
    ParallaxIslandView(island.name, args: island.args)
  }

  func updateUIView(_ view: ParallaxIslandView, context: Context) {
    view.touch = island.touch
    view.onMessage = island.onMessage
    view.onPhase = { phase = $0 }
    if let link = island.link, link.view !== view { link.view = view }
  }

  static func dismantleUIView(_ view: ParallaxIslandView, coordinator: ()) {
    view.close()
  }
}

/// The island `name` in a UIKit page. Parallax's view controller goes into the nearest one above this view; the island
/// closes with the view.
public final class ParallaxIslandView: UIView {
  public var onMessage: (String, String) -> Void = { _, _ in }
  public var onPhase: (ParallaxIslandPhase) -> Void = { _ in }
  /// Shows until the island draws.
  public var poster: UIView? {
    didSet {
      oldValue?.removeFromSuperview()
      if let poster { insertSubview(poster, at: 0) }
    }
  }
  public var touch = ParallaxIslandTouch.page {
    didSet { hold.isEnabled = touch == .island }
  }

  private let hold = HoldTouches()
  private var controller: UIViewController?
  /// 0: none, or closed.
  private var island: Int32 = 0

  public init(_ name: String, args: String = "") {
    super.init(frame: .zero)
    hold.isEnabled = false
    addGestureRecognizer(hold)
    let relay = Unmanaged.passRetained(Relay(self)).toOpaque()
    island = calls.open(name, args, relay, hear)
    if island == 0 {
      Unmanaged<Relay>.fromOpaque(relay).release()
      let onPhase = { [weak self] in self?.onPhase(.failed("no island named \(name)")) }
      DispatchQueue.main.async { onPhase() }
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
    MainActor.assumeIsolated { closeIsland(island) }
  }

  /// Sends the island a message: `json` is text the two apps agree on.
  public func send(_ name: String, _ json: String = "") {
    calls.send(island, name, json)
  }

  /// Ends the island before its view goes.
  public func close() {
    closeIsland(island)
    island = 0
    take()
  }

  public override func layoutSubviews() {
    super.layoutSubviews()
    poster?.frame = bounds
    controller?.view.frame = bounds
  }

  public override func didMoveToWindow() {
    super.didMoveToWindow()
    adopt()
    report()
  }

  fileprivate func told(_ told: ParallaxIslandTold, _ controller: UIViewController?, _ name: String, _ json: String) {
    switch told {
    case .waiting:
      take()
      poster?.isHidden = false
      onPhase(.waiting)
    case .place:
      self.controller = controller
      adopt()
    case .live:
      poster?.isHidden = true
      onPhase(.live)
    case .failed:
      onPhase(.failed(json))
    case .message:
      onMessage(name, json)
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
    let nowhere = ParallaxIslandRect(.zero)
    guard let window else { return calls.moved(island, nowhere, nowhere) }
    var seen = window.bounds
    var above: UIView? = self
    while let view = above {
      if view.isHidden { return calls.moved(island, nowhere, nowhere) }
      if view !== self, view.clipsToBounds { seen = seen.intersection(view.convert(view.bounds, to: nil)) }
      above = view.superview
    }
    guard !seen.isNull else { return calls.moved(island, nowhere, nowhere) }
    calls.moved(island, ParallaxIslandRect(convert(bounds, to: nil)), ParallaxIslandRect(seen))
  }
}

extension ParallaxIslandRect {
  fileprivate init(_ rect: CGRect) {
    self.init(x: rect.minX, y: rect.minY, width: rect.width, height: rect.height)
  }
}

/// What Rust holds for an island, so a view that goes first leaves nothing behind.
private final class Relay {
  weak var view: ParallaxIslandView?
  init(_ view: ParallaxIslandView) { self.view = view }
}

@MainActor private let calls = parallax_islands().pointee
@MainActor private var relays: [Int32: UnsafeMutableRawPointer] = [:]
@MainActor private let watched = NSHashTable<ParallaxIslandView>.weakObjects()

@MainActor private func closeIsland(_ island: Int32) {
  guard let relay = relays.removeValue(forKey: island) else { return }
  calls.close(island)
  Unmanaged<Relay>.fromOpaque(relay).release()
}

private let hear: ParallaxIslandHear = { context, told, controller, name, json in
  guard let context, let name, let json, let told = ParallaxIslandTold(rawValue: told) else { return }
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
