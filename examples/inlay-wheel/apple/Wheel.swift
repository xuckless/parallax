import SwiftUI
import parallax_inlay

/// SwiftUI's `Picker`: the wheel on iOS, a pop-up menu on macOS, which has no wheel.
final class WheelInlay: WheelInlayBase {
  override var body: AnyView {
    let selection = Binding(get: { self.props.selectedIndex }, set: { self.sendSelectedIndexChangedEvent($0) })
    let picker = Picker("", selection: selection) {
      ForEach(Array(props.items.enumerated()), id: \.offset) { Text($0.element).tag($0.offset) }
    }
    #if os(iOS)
    return AnyView(picker.pickerStyle(.wheel))
    #else
    return AnyView(picker.labelsHidden())
    #endif
  }
}
