import QuartzCore

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// A view that one Core Animation layer fills: a video's picture, a camera's preview. The layer may move to another.
public final class CoreAnimationLayerView: PlatformView {
  public var hostedLayer: CALayer? {
    didSet {
      guard hostedLayer !== oldValue else { return }
      // Not one another view has taken since.
      if let oldValue, oldValue.superlayer === backing { oldValue.removeFromSuperlayer() }
      if let hostedLayer { backing?.addSublayer(hostedLayer) }
      fit()
    }
  }

  #if canImport(UIKit)
  private var backing: CALayer? { layer }

  public override func layoutSubviews() {
    super.layoutSubviews()
    fit()
  }
  #else
  private var backing: CALayer? {
    wantsLayer = true
    return layer
  }

  public override func layout() {
    super.layout()
    fit()
  }
  #endif

  /// Without Core Animation's implicit animation: the layer would trail its element.
  private func fit() {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    hostedLayer?.frame = bounds
    CATransaction.commit()
  }
}
