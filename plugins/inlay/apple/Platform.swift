// One source for UIKit and AppKit: the names both sides of a kind share.

#if canImport(UIKit)
import UIKit

public typealias PlatformView = UIView
public typealias PlatformControl = UIControl
public typealias PlatformColor = UIColor
public typealias PlatformImage = UIImage
public typealias PlatformInsets = UIEdgeInsets
#else
import AppKit

public typealias PlatformView = NSView
public typealias PlatformControl = NSControl
public typealias PlatformColor = NSColor
public typealias PlatformImage = NSImage
public typealias PlatformInsets = NSEdgeInsets
#endif

extension PlatformColor {
  /// The wire's colour: sRGB, 0xRRGGBBAA.
  public convenience init(rgba: UInt32) {
    let part = { (shift: UInt32) in CGFloat((rgba >> shift) & 0xff) / 255 }
    #if canImport(UIKit)
    self.init(red: part(24), green: part(16), blue: part(8), alpha: part(0))
    #else
    self.init(srgbRed: part(24), green: part(16), blue: part(8), alpha: part(0))
    #endif
  }

  public var rgba: UInt32 {
    var (red, green, blue, alpha) = (CGFloat(0), CGFloat(0), CGFloat(0), CGFloat(0))
    #if canImport(UIKit)
    getRed(&red, green: &green, blue: &blue, alpha: &alpha)
    #else
    // AppKit throws when a colour of another space (a pattern, a catalogue colour) is asked for its parts.
    usingColorSpace(.sRGB)?.getRed(&red, green: &green, blue: &blue, alpha: &alpha)
    #endif
    // A wide-gamut colour has parts outside 0...1.
    return [red, green, blue, alpha].reduce(0) { $0 << 8 | UInt32((min(max($1, 0), 1) * 255).rounded()) }
  }
}

extension PlatformImage {
  /// A system symbol by name; nil when this OS has none of that name.
  public static func symbol(_ name: String) -> PlatformImage? {
    #if canImport(UIKit)
    return UIImage(systemName: name)
    #else
    return NSImage(systemSymbolName: name, accessibilityDescription: nil)
    #endif
  }
}

extension PlatformView {
  /// Adds `child` over all of this view, at any size it takes.
  public func fill(with child: PlatformView) {
    child.frame = bounds
    #if canImport(UIKit)
    child.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    #else
    child.autoresizingMask = [.width, .height]
    #endif
    addSubview(child)
  }

  /// The size a view laid out with constraints wants, for those whose `intrinsicContentSize` doesn't say.
  public var constrainedSize: CGSize {
    #if canImport(UIKit)
    return systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
    #else
    return fittingSize
    #endif
  }
}
