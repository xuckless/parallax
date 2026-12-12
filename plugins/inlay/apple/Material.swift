// Ported from expo/exact kernel/tables/schema.json (`materials`) @ dab971559dfb6d46160f9fb068a512146c95b8cc.
// Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.

/// The glasses and blurs of both systems by one name. A row is what iOS draws and what macOS draws; `glass` replaces
/// both on iOS 26, macOS 26 and later. A material only one system has draws the other's nearest. To add one, add its row.
public struct Material: Sendable {
  enum Glass { case regular, clear }

  let ios: BlurStyle
  let mac: EffectMaterial
  let glass: Glass?

  private init(_ ios: BlurStyle, _ mac: EffectMaterial, glass: Glass? = nil) {
    self.ios = ios
    self.mac = mac
    self.glass = glass
  }

  public static let ultraThin = Material(.systemUltraThinMaterial, .popover)
  public static let thin = Material(.systemThinMaterial, .popover)
  public static let material = Material(.systemMaterial, .menu)
  public static let thick = Material(.systemThickMaterial, .sheet)
  public static let chrome = Material(.systemChromeMaterial, .titlebar)
  public static let ultraThinLight = Material(.systemUltraThinMaterialLight, .popover)
  public static let thinLight = Material(.systemThinMaterialLight, .popover)
  public static let materialLight = Material(.systemMaterialLight, .menu)
  public static let thickLight = Material(.systemThickMaterialLight, .sheet)
  public static let chromeLight = Material(.systemChromeMaterialLight, .titlebar)
  public static let ultraThinDark = Material(.systemUltraThinMaterialDark, .hudWindow)
  public static let thinDark = Material(.systemThinMaterialDark, .hudWindow)
  public static let materialDark = Material(.systemMaterialDark, .hudWindow)
  public static let thickDark = Material(.systemThickMaterialDark, .hudWindow)
  public static let chromeDark = Material(.systemChromeMaterialDark, .hudWindow)
  public static let regular = Material(.regular, .popover)
  public static let prominent = Material(.prominent, .menu)
  public static let light = Material(.light, .popover)
  public static let extraLight = Material(.extraLight, .menu)
  public static let dark = Material(.dark, .hudWindow)
  public static let glass = Material(.systemUltraThinMaterial, .popover, glass: .regular)
  public static let glassClear = Material(.systemUltraThinMaterial, .popover, glass: .clear)
  public static let titlebar = Material(.systemChromeMaterial, .titlebar)
  public static let selection = Material(.systemThinMaterial, .selection)
  public static let menu = Material(.systemMaterial, .menu)
  public static let popover = Material(.systemThinMaterial, .popover)
  public static let sidebar = Material(.systemThinMaterial, .sidebar)
  public static let headerView = Material(.systemChromeMaterial, .headerView)
  public static let sheet = Material(.systemThickMaterial, .sheet)
  public static let windowBackground = Material(.systemThickMaterial, .windowBackground)
  public static let hudWindow = Material(.systemChromeMaterialDark, .hudWindow)
  public static let fullScreenUI = Material(.systemThickMaterial, .fullScreenUI)
  public static let toolTip = Material(.systemChromeMaterial, .toolTip)
  public static let contentBackground = Material(.systemThickMaterial, .contentBackground)
  public static let underWindowBackground = Material(.systemMaterial, .underWindowBackground)
  public static let underPageBackground = Material(.systemMaterial, .underPageBackground)
}

/// `UIBlurEffect.Style`'s names and raw values, so the one table compiles where UIKit is missing.
enum BlurStyle: Int {
  case extraLight = 0
  case light = 1
  case dark = 2
  case regular = 4
  case prominent = 5
  case systemUltraThinMaterial = 6
  case systemThinMaterial = 7
  case systemMaterial = 8
  case systemThickMaterial = 9
  case systemChromeMaterial = 10
  case systemUltraThinMaterialLight = 11
  case systemThinMaterialLight = 12
  case systemMaterialLight = 13
  case systemThickMaterialLight = 14
  case systemChromeMaterialLight = 15
  case systemUltraThinMaterialDark = 16
  case systemThinMaterialDark = 17
  case systemMaterialDark = 18
  case systemThickMaterialDark = 19
  case systemChromeMaterialDark = 20
}

/// `NSVisualEffectView.Material`'s names and raw values, so the one table compiles where AppKit is missing.
enum EffectMaterial: Int {
  case titlebar = 3
  case selection = 4
  case menu = 5
  case popover = 6
  case sidebar = 7
  case headerView = 10
  case sheet = 11
  case windowBackground = 12
  case hudWindow = 13
  case fullScreenUI = 15
  case toolTip = 17
  case contentBackground = 18
  case underWindowBackground = 21
  case underPageBackground = 22
}
