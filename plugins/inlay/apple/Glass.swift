// Ported from expo/expo packages/expo-glass-effect/ios/GlassView.swift @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476.
// Copyright 2022-present 650 Industries. MIT, see third_party/expo/LICENSE.
// The AppKit half and the blur for older systems are Parallax's.

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// A view behind `contentView` drawn in a `GlassOrBlurMaterial`: glass where the system has it, its blur elsewhere.
public final class GlassView: PlatformView {
  /// Put subviews here, never on the view itself.
  public var contentView: PlatformView { surface }

  private let material: GlassOrBlurMaterial
  /// Its corners; nil is a capsule.
  private let cornerRadius: CGFloat?

  public var glassTintColor: PlatformColor? {
    didSet { if glassTintColor != oldValue { updateEffect() } }
  }

  #if canImport(UIKit)
  private enum Mount {
    /// Out of a window, or not laid out in it yet.
    case unmounted
    /// Laid out where nobody can see it, asking each frame whether that changed.
    case waiting(CADisplayLink)
    case mounted
  }

  private let glassEffectView = UIVisualEffectView()
  // Glass effect does not work sometimes if view has not been laid out yet
  // https://github.com/expo/expo/issues/41024#issuecomment-3867466289
  private var mount = Mount.unmounted
  private let glassIsInteractive: Bool
  private var surface: UIView { glassEffectView.contentView }

  public init(_ material: GlassOrBlurMaterial = .glass, cornerRadius: CGFloat? = nil, interactive: Bool = false) {
    self.material = material
    self.cornerRadius = cornerRadius
    glassIsInteractive = interactive
    super.init(frame: .zero)

    glassEffectView.autoresizingMask = [.flexibleWidth, .flexibleHeight]

    addSubview(glassEffectView)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }

  // UIGlassEffect initialiser is crashing for iOS 26 beta versions for some reason, so we need to check if it's available at runtime
  // https://github.com/expo/expo/issues/40911
  private static let isGlassEffectAvailable: Bool = {
    guard #available(iOS 26.0, *), let glassEffectClass = NSClassFromString("UIGlassEffect") as? NSObject.Type else {
      return false
    }
    return glassEffectClass.responds(to: #selector(UIGlassEffect.init(style:)))
  }()

  public override func layoutSubviews() {
    super.layoutSubviews()
    if !Self.isGlassEffectAvailable {
      glassEffectView.layer.cornerRadius = cornerRadius ?? bounds.height / 2
      glassEffectView.layer.cornerCurve = .continuous
      glassEffectView.clipsToBounds = true
    }
    switch mount {
    case .mounted: break
    case .unmounted, .waiting: if isEffectRenderable { installEffect() } else { waitForVisibility() }
    }
  }

  // UIKit silently skips the glass effect when the view's opacity is low,
  // and never installs it again.
  private var isEffectRenderable: Bool {
    guard window != nil else {
      return false
    }
    var opacity: CGFloat = 1
    var view: UIView? = self
    while let current = view {
      if current.isHidden {
        return false
      }
      opacity *= current.alpha
      view = current.superview
    }

    // This number was chosen through trial and error.
    // If adjusting it, be sure to test on various real devices.
    return opacity > 0.02
  }

  private func installEffect() {
    stopWaitingForVisibility()
    mount = .mounted
    // Clear the stale effect before re-applying so UIKit fully tears down
    // the old UIGlassEffect, otherwise re-assigning does not render GlassView correctly.
    // https://github.com/expo/expo/issues/43732
    glassEffectView.effect = UIVisualEffect()
    updateEffect()
  }

  private func waitForVisibility() {
    guard window != nil, case .unmounted = mount else {
      return
    }
    let link = CADisplayLink(target: WeakDisplayLinkProxy(self), selector: #selector(WeakDisplayLinkProxy.tick))
    link.add(to: .main, forMode: .common)
    mount = .waiting(link)
  }

  fileprivate func onVisibilityTick() {
    if isEffectRenderable {
      // UIGlassEffect must be created in layoutSubviews
      setNeedsLayout()
    }
  }

  private func stopWaitingForVisibility() {
    if case .waiting(let link) = mount { link.invalidate() }
    mount = .unmounted
  }

  public override func willMove(toWindow newWindow: UIWindow?) {
    super.willMove(toWindow: newWindow)
    // A glass removed while its effect is live leaves state on its superview that stops
    // a later glass from rendering when that view is recycled into its content.
    if newWindow == nil {
      glassEffectView.effect = UIVisualEffect()
    }
  }

  public override func didMoveToWindow() {
    super.didMoveToWindow()
    if window == nil {
      stopWaitingForVisibility()
    } else {
      // https://github.com/expo/expo/issues/43732
      // UIGlassEffect must be created during layoutSubviews
      // creating it in didMoveToWindow does not render correctly.
      // layoutSubviews may not fire on re-entry if the geometry hasn't changed,
      // so explicitly request a layout pass to re-apply the glass effect.
      setNeedsLayout()
    }
  }

  private func updateEffect() {
    guard case .mounted = mount else {
      return
    }
    if #available(iOS 26.0, *), Self.isGlassEffectAvailable, let glass = material.glass {
      let effect = UIGlassEffect(style: glass == .clear ? .clear : .regular)
      effect.tintColor = glassTintColor
      effect.isInteractive = glassIsInteractive
      // we need to set the effect again or it has no effect!
      glassEffectView.effect = effect
      glassEffectView.cornerConfiguration = cornerRadius.map { .corners(radius: .fixed($0)) } ?? .capsule()
    } else {
      glassEffectView.effect = UIBlurEffect(style: UIBlurEffect.Style(rawValue: material.ios.rawValue) ?? .regular)
      surface.backgroundColor = glassTintColor
    }
  }
  #else
  private let surface = NSView()
  private let effectView: NSView

  public init(_ material: GlassOrBlurMaterial = .glass, cornerRadius: CGFloat? = nil, interactive: Bool = false) {
    self.material = material
    self.cornerRadius = cornerRadius
    if #available(macOS 26.0, *), let style = material.glass {
      let glass = NSGlassEffectView()
      glass.style = style == .clear ? .clear : .regular
      // Xcode 26's SDK has no such property (Swift 6.4 came with Xcode 27): built there, the glass doesn't react.
      #if compiler(>=6.4)
      if #available(macOS 27.0, *) { glass.effectIsInteractive = interactive }
      #endif
      glass.contentView = surface
      effectView = glass
    } else {
      let blur = NSVisualEffectView()
      blur.material = NSVisualEffectView.Material(rawValue: material.mac.rawValue) ?? .popover
      // Over the app's own content, not the desktop.
      blur.blendingMode = .withinWindow
      blur.state = .followsWindowActiveState
      blur.wantsLayer = true
      blur.layer?.masksToBounds = true
      surface.wantsLayer = true
      surface.autoresizingMask = [.width, .height]
      blur.addSubview(surface)
      effectView = blur
    }
    super.init(frame: .zero)
    effectView.autoresizingMask = [.width, .height]
    addSubview(effectView)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }

  public override func layout() {
    super.layout()
    let corner = cornerRadius ?? bounds.height / 2
    if #available(macOS 26.0, *), let glass = effectView as? NSGlassEffectView {
      glass.cornerRadius = corner
    } else {
      effectView.layer?.cornerRadius = corner
    }
  }

  private func updateEffect() {
    if #available(macOS 26.0, *), let glass = effectView as? NSGlassEffectView {
      glass.tintColor = glassTintColor
    } else {
      surface.layer?.backgroundColor = glassTintColor?.cgColor
    }
  }
  #endif
}

#if canImport(UIKit)
// Use a weak proxy so CADisplayLink does not retain the view
private final class WeakDisplayLinkProxy: NSObject {
  private weak var view: GlassView?

  init(_ view: GlassView) {
    self.view = view
  }

  @objc func tick(_ link: CADisplayLink) {
    guard let view else { return link.invalidate() }
    view.onVisibilityTick()
  }
}
#endif
