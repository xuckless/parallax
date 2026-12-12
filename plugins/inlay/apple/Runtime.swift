// What a kind's Swift class is built on. Its generated base (docs/inlay-specs.md) decodes props and commands; a kind
// overrides what it needs. Everything runs on the main thread except `emit`.

import Foundation

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Makes one kind. The generated class is named `PLXMake_<kind>` in Objective-C, which is how Rust finds it.
@MainActor @objc public protocol InlayFactory {
  static func make() -> InlayObject
}

/// A width or height limit per axis; nil is unbounded.
public struct Constraint {
  public let width: CGFloat?
  public let height: CGFloat?

  /// `wanted` within the limits. An axis with no size of its own (`noIntrinsicMetric`, or as much as it was offered)
  /// takes what there is: the limit, or nothing where there is none.
  public func fit(_ wanted: CGSize) -> CGSize {
    func axis(_ wanted: CGFloat, _ limit: CGFloat?) -> CGFloat {
      wanted < 0 || wanted >= CGFloat.greatestFiniteMagnitude ? limit ?? 0 : min(wanted, limit ?? wanted)
    }
    return CGSize(width: axis(wanted.width, width), height: axis(wanted.height, height))
  }
}

/// Where an inlay is against the part of the window that can be seen (parallax::visibility_lifecycle).
public enum Sight: UInt8 {
  case far = 0
  case near = 1
  case visible = 2
}

/// The event indexes every kind has, above its own (src/wire.rs `event`).
private enum CommonEvent {
  static let drawn: UInt16 = 0xff00
  static let resized: UInt16 = 0xff01
  static let broke: UInt16 = 0xff02
}

/// State the OS keeps: a view's, or an object's that outlives views (a player, a web session).
@MainActor open class InlayObject: NSObject {
  /// Where its events go. Empty for the instance that only measures, and once destroyed.
  nonisolated let address = Address()
  weak var host: InlayHost?
  /// In sight now: a change may animate. A view still to be shown takes its props at once.
  public internal(set) var isVisible = false

  public override init() {
    super.init()
  }

  /// The set bits' values follow in `reader`, in the spec's order; the generated override reads exactly those.
  open func apply(mask: UInt64, from reader: inout Reader) {}
  open func command(_ index: UInt16, from reader: inout Reader) {}
  open func sight(_ sight: Sight) {}
  /// From the pool to another inlay: forget what the last one left (scroll, focus, highlights).
  open func renew() {}
  /// It is going: release every listener.
  open func disconnect() {}

  /// After a props op, whatever the kind does with it.
  func applied() {}

  /// Sends event `index` with the values `write` puts, from any thread. It belongs to the inlay that holds the view
  /// now: should the view change hands before the event arrives, it is dropped.
  nonisolated public func emit(_ index: UInt16, _ write: (inout Writer) -> Void = { _ in }) {
    guard let route = address.route else { return }
    var writer = Writer()
    write(&writer)
    route.send(index, writer.bytes)
  }

  /// The live view or object a handle prop names.
  public func peer(_ id: UInt32) -> InlayObject? { host?.live[id] }
}

/// The Rust function every event goes to, and what it is called with. The context lives as long as the app.
struct Sink: @unchecked Sendable {
  typealias Hear = @convention(c) (
    _ context: UnsafeMutableRawPointer?, _ id: UInt32, _ generation: UInt32, _ index: UInt16,
    _ bytes: UnsafeRawPointer?, _ length: Int
  ) -> Void
  let hear: Hear
  let context: UnsafeMutableRawPointer?
}

struct Route: Sendable {
  let sink: Sink
  let id: UInt32
  var generation: UInt32

  func send(_ index: UInt16, _ bytes: [UInt8]) {
    bytes.withUnsafeBytes { sink.hear(sink.context, id, generation, index, $0.baseAddress, $0.count) }
  }
}

/// A route the main thread changes and any thread reads.
final class Address: @unchecked Sendable {
  private let lock = NSLock()
  private var held: Route?

  var route: Route? {
    get { lock.withLock { held } }
    set { lock.withLock { held = newValue } }
  }
}

/// An inlay with a view.
open class InlayView: InlayObject {
  /// What GPUI places: its frame is set from outside. The same one for the object's life.
  open var view: PlatformView { preconditionFailure("\(type(of: self)) does not override `view`") }

  /// The colour of what the app shows behind it, for whatever the view leaves see-through; clear is none.
  open func setBackground(_ color: PlatformColor) {
    #if canImport(UIKit)
    view.backgroundColor = color
    #else
    view.wantsLayer = true
    view.layer?.backgroundColor = color.cgColor
    #endif
  }

  /// The app's light or dark, which may not be the OS's.
  final func setAppearance(dark: Bool) {
    #if canImport(UIKit)
    view.overrideUserInterfaceStyle = dark ? .dark : .light
    #else
    view.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
    #endif
  }

  /// The size it wants with the props it has, called on an instance that is never shown.
  open func measure(_ limit: Constraint) -> CGSize {
    let intrinsic = view.intrinsicContentSize
    // Intrinsic sizes are the alignment rectangle's; AppKit's bezels reach past it.
    let frame = view.frame(forAlignmentRect: CGRect(origin: .zero, size: intrinsic)).size
    return limit.fit(
      CGSize(
        width: intrinsic.width < 0 ? intrinsic.width : frame.width,
        height: intrinsic.height < 0 ? intrinsic.height : frame.height))
  }

  /// Its first frame is on screen (a kind whose spec says `first_frame`).
  nonisolated public func drawn() { emit(CommonEvent.drawn) }

  /// It wants another size than its props measured.
  nonisolated public func resized(_ size: CGSize) {
    emit(CommonEvent.resized) {
      $0.f64(size.width)
      $0.f64(size.height)
    }
  }

  /// It cannot go on; its inlay shows its poster again.
  nonisolated public func broke(_ why: String) { emit(CommonEvent.broke) { $0.string(why) } }

  private var heard: [PlatformControl] = []

  #if canImport(UIKit)
  /// Calls `action` on this object for `control`'s events, until `disconnect`.
  public func listen(to control: PlatformControl, _ action: Selector, for events: UIControl.Event = .valueChanged) {
    control.addTarget(self, action: action, for: events)
    heard.append(control)
  }

  public func forget(_ control: PlatformControl) {
    control.removeTarget(self, action: nil, for: .allEvents)
    heard.removeAll { $0 === control }
  }

  open override func renew() {
    view.endEditing(true)
    for control in heard { control.isHighlighted = false }
  }
  #else
  /// Calls `action` on this object when `control` acts, until `disconnect`.
  public func listen(to control: PlatformControl, _ action: Selector) {
    control.target = self
    control.action = action
    heard.append(control)
  }

  public func forget(_ control: PlatformControl) {
    control.target = nil
    control.action = nil
    heard.removeAll { $0 === control }
  }

  open override func renew() {
    if let window = view.window, let focused = window.firstResponder as? NSView, focused.isDescendant(of: view) {
      window.makeFirstResponder(nil)
    }
  }
  #endif

  open override func disconnect() {
    for control in heard { forget(control) }
  }
}
