// Ported from expo/expo packages/expo-modules-core/ios/ExpoModulesCore/Core/Views/SwiftUI/SwiftUIHostingView.swift and
// packages/expo-ui/ios/HostView.swift @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476.
// Copyright 2015-present 650 Industries. MIT, see third_party/expo/LICENSE.

import Combine
import SwiftUI

#if canImport(UIKit)
private typealias PlatformHostingController = UIHostingController
#else
private typealias PlatformHostingController = NSHostingController
#endif

/// An inlay drawn by SwiftUI: give `body`, which runs again after every props change.
open class SwiftUIInlayView: InlayView {
  open var body: AnyView { preconditionFailure("\(type(of: self)) does not override `body`") }

  /// The axes on which content that changes by itself (a row unfolding) resizes its inlay. The other axis is offered
  /// what layout gave it, so text wraps there.
  open var axesSizedByContent: Axis.Set { .vertical }

  private let props = Props()
  private lazy var hostingView = HostingView(
    rootView: AnyView(Root(props: props, axesSizedByContent: axesSizedByContent)))

  public override init() {
    super.init()
    props.inlay = self
  }

  open override var view: PlatformView { hostingView }

  override func applied() {
    props.reported = nil
    // Notify subscribed views about the change to re-render them.
    props.objectWillChange.send()
  }

  /// By a controller of its own: what shows in the inlay fills whatever it is offered (`Root`).
  open override func measure(_ limits: SizeLimits) -> CGSize {
    let content = body.fixedSize(
      horizontal: axesSizedByContent.contains(.horizontal), vertical: axesSizedByContent.contains(.vertical))
    return limits.sizeWithinLimits(
      PlatformHostingController(rootView: content).sizeThatFits(
        in: CGSize(
          width: limits.width ?? .greatestFiniteMagnitude, height: limits.height ?? .greatestFiniteMagnitude)))
  }

  /// The content laid itself out at `size`. Only a size layout doesn't have already, and hasn't been told of, goes out:
  /// layout answers with a new offer, which would come back here for ever.
  fileprivate func settled(_ size: CGSize) {
    let now = hostingView.bounds.size
    let wanted = CGSize(
      width: axesSizedByContent.contains(.horizontal) ? size.width : now.width,
      height: axesSizedByContent.contains(.vertical) ? size.height : now.height)
    let moved = abs(wanted.width - now.width) >= 1 || abs(wanted.height - now.height) >= 1
    guard now.width > 0, moved, wanted != props.reported else { return }
    props.reported = wanted
    requestSize(wanted)
  }
}

/// What the content observes: the inlay whose `body` it shows.
private final class Props: ObservableObject {
  // Stored so `objectWillChange` is a plain property read instead of Combine's O(live objects) side-table lookup.
  let objectWillChange = ObservableObjectPublisher()
  weak var inlay: SwiftUIInlayView?
  /// The size last sent for these props.
  var reported: CGSize?
}

private struct Root: View {
  @ObservedObject var props: Props
  let axesSizedByContent: Axis.Set

  var body: some View {
    props.inlay?.body
      .fixedSize(horizontal: axesSizedByContent.contains(.horizontal), vertical: axesSizedByContent.contains(.vertical))
      .modifier(GeometryChangeModifier(props: props))
      // When the content is larger than the proposal (the inlay still has the previous content size), the `0` minimums
      // keep the frame at the proposed size. Otherwise the frame grows to the content, and the hosting controller
      // centers it instead of keeping it at `alignment`.
      .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
  }
}

/**
 A ViewModifier that listens for view size changes and dispatches them
 */
private struct GeometryChangeModifier: ViewModifier {
  let props: Props

  func body(content: Content) -> some View {
    if #available(iOS 16.0, macOS 13.0, *) {
      content.onGeometryChange(for: CGSize.self, of: { proxy in proxy.size }, action: { props.inlay?.settled($0) })
    } else {
      content.overlay {
        GeometryReader { geometry in
          Color.clear
            .hidden()
            .onAppear { props.inlay?.settled(geometry.size) }
            .onChange(of: geometry.size) { props.inlay?.settled($0) }
        }
      }
    }
  }
}

/**
 A hosting view that renders a SwiftUI view inside the UIKit view hierarchy.
 */
private final class HostingView: PlatformView {
  /**
   View controller that embeds the content view into the UIKit view hierarchy.
   */
  let hostingController: PlatformHostingController<AnyView>

  init(rootView: AnyView) {
    #if canImport(UIKit)
    hostingController = AppearanceTrackingHostingController(rootView: rootView)
    #else
    hostingController = NSHostingController(rootView: rootView)
    #endif
    super.init(frame: .zero)
    if #available(iOS 16.0, macOS 13.0, *) {
      hostingController.sizingOptions = [.intrinsicContentSize]
    }
    // GPUI insets content itself: the safe area must not push an inlay's content again.
    if #available(iOS 16.4, macOS 13.3, *) {
      hostingController.safeAreaRegions = []
    }
    #if canImport(UIKit)
    // Hosting controller has white background by default,
    // but we always want it to be transparent.
    hostingController.view.backgroundColor = .clear
    #endif
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }

  /**
   Setups the frame of the hosting controller view to match the one GPUI set.
   */
  private func setupHostingViewConstraints() {
    // NSView is not optional in NSViewController in macOS
    guard let view = hostingController.view as PlatformView? else {
      return
    }
    view.frame = bounds
    #if canImport(UIKit)
    view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    #else
    view.autoresizingMask = [.width, .height]
    #endif
  }

  /// The controller the view is under, by the responder chain.
  private var parentController: PlatformViewController? {
    var current: PlatformResponder? = self
    while let responder = current {
      if let controller = responder as? PlatformViewController { return controller }
      #if canImport(UIKit)
      current = responder.next
      #else
      current = responder.nextResponder
      #endif
    }
    return nil
  }

  #if canImport(UIKit)
  override func layoutSubviews() {
    super.layoutSubviews()
    setupHostingViewConstraints()
  }

  override func didMoveToWindow() {
    super.didMoveToWindow()

    guard window != nil else {
      hostingController.view.removeFromSuperview()
      hostingController.removeFromParent()
      return
    }

    // The responder chain may not match the view hierarchy: UIKit throws when a child controller's view is outside its
    // parent's view, so skip containment in that case, and where there is no controller.
    guard let parentController, let parentView = parentController.viewIfLoaded, isDescendant(of: parentView) else {
      hostingController.removeFromParent()
      addSubview(hostingController.view)
      setupHostingViewConstraints()
      return
    }
    parentController.addChild(hostingController)
    addSubview(hostingController.view)
    hostingController.didMove(toParent: parentController)
    forwardAppearanceIfMissed(parentController: parentController)
    setupHostingViewConstraints()
  }

  // A child added during a transition after its parent appeared never appears, so it gets no safe area (#51288).
  private func forwardAppearanceIfMissed(parentController: UIViewController) {
    guard
      parentController.transitionCoordinator != nil,
      let controller = hostingController as? AppearanceTrackingHostingController,
      !controller.isAppearing
    else {
      return
    }
    controller.beginAppearanceTransition(true, animated: false)
    controller.endAppearanceTransition()
  }
  #else
  override func layout() {
    super.layout()
    setupHostingViewConstraints()
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()

    guard window != nil else {
      hostingController.view.removeFromSuperview()
      hostingController.removeFromParent()
      return
    }

    // An `NSHostingController` view renders without a parent controller, so don't require one.
    (parentController ?? window?.contentViewController)?.addChild(hostingController)
    addSubview(hostingController.view)
    setupHostingViewConstraints()
  }
  #endif
}

#if canImport(UIKit)
private typealias PlatformViewController = UIViewController
private typealias PlatformResponder = UIResponder

// Records whether UIKit forwarded appearance, so `HostingView` can forward it when UIKit misses it.
private final class AppearanceTrackingHostingController: UIHostingController<AnyView> {
  private(set) var isAppearing = false

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    isAppearing = true
  }

  override func viewDidDisappear(_ animated: Bool) {
    super.viewDidDisappear(animated)
    isAppearing = false
  }
}
#else
private typealias PlatformViewController = NSViewController
private typealias PlatformResponder = NSResponder
#endif
