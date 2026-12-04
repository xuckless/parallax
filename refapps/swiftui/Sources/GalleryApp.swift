// The SwiftUI reference app's Gallery (docs/refapps.md): SwiftUI's stock widgets in the rows of examples/widgets'
// Gallery (src/gallery.rs), each under the same id as its accessibilityIdentifier, so scripts/presets-checks.py
// crops both apps the same way. One source for the iOS and macOS targets (the twins for liquid27 and
// laptop-liquid27). Our own code, Apache-2.0. Light or dark by the launch argument `-appearance dark`
// (`xcrun simctl launch <udid> <bundle> -appearance dark`; UserDefaults reads it on both systems).
import SwiftUI

@main
struct GalleryApp: App {
    /// `-appearance light|dark`; nil follows the system.
    private let scheme: ColorScheme? = {
        switch UserDefaults.standard.string(forKey: "appearance") {
        case "dark": return .dark
        case "light": return .light
        default: return nil
        }
    }()

    var body: some Scene {
        WindowGroup {
            Gallery().preferredColorScheme(scheme)
        }
        #if os(macOS)
        .defaultSize(width: 420, height: 720)
        #endif
    }
}

/// The three states of a check box.
enum CheckState {
    case unchecked, checked, mixed

    /// SwiftUI has no check box on iOS and none with a mixed state on macOS: SF Symbols draw them on both, so the
    /// two targets show one control.
    var symbol: String {
        switch self {
        case .unchecked: return "square"
        case .checked: return "checkmark.square.fill"
        case .mixed: return "minus.square.fill"
        }
    }
}

/// The Gallery's rows, in its order and with its ids (examples/widgets/src/gallery.rs). To add a row: here and in
/// examples/widgets/a11y/gallery.json.
struct Gallery: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            FlowRow {
                Button("Primary") {}
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("gallery-button-primary")
                Button("Secondary") {}
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier("gallery-button-secondary")
                Button("Outline") {}
                    .buttonStyle(.bordered)
                    .overlay(Capsule().stroke(Color.accentColor, lineWidth: 1))
                    .accessibilityIdentifier("gallery-button-outline")
                Button("Ghost") {}
                    .buttonStyle(.borderless)
                    .accessibilityIdentifier("gallery-button-ghost")
                Button("Danger", role: .destructive) {}
                    .buttonStyle(.borderedProminent)
                    .tint(.red)
                    .accessibilityIdentifier("gallery-button-danger")
                Button("Disabled") {}
                    .buttonStyle(.borderedProminent)
                    .disabled(true)
                    .accessibilityIdentifier("gallery-button-disabled")
            }
            FlowRow {
                SwitchRow(id: "gallery-switch-off", label: "Off", on: false, enabled: true)
                SwitchRow(id: "gallery-switch-on", label: "On", on: true, enabled: true)
                SwitchRow(id: "gallery-switch-disabled", label: "Disabled", on: true, enabled: false)
            }
            FlowRow {
                CheckRow(id: "gallery-checkbox-unchecked", label: "Unchecked", state: .unchecked, enabled: true)
                CheckRow(id: "gallery-checkbox-checked", label: "Checked", state: .checked, enabled: true)
                CheckRow(id: "gallery-checkbox-mixed", label: "Mixed", state: .mixed, enabled: true)
                CheckRow(id: "gallery-checkbox-disabled", label: "Disabled", state: .checked, enabled: false)
            }
            VStack(alignment: .leading, spacing: 16) {
                RadioRow(id: "gallery-radio-a", label: "First", selected: true)
                RadioRow(id: "gallery-radio-b", label: "Second", selected: false)
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("gallery-radio")
            Slider(value: .constant(0.4))
                .accessibilityIdentifier("gallery-slider")
            ProgressView(value: 0.6)
                .accessibilityIdentifier("gallery-progress")
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("screen-gallery")
    }
}

/// A row of controls that wraps like the Gallery's `flex_wrap`.
struct FlowRow<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        // ViewThatFits is not a wrap; the Gallery's rows fit one line at its 420 pt width except the buttons, which
        // wrap in a Layout.
        WrapLayout(spacing: 16) { content }
    }
}

/// A flow layout: children left to right, a new line when one does not fit.
struct WrapLayout: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        arrange(width: proposal.width ?? .infinity, subviews: subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let placed = arrange(width: bounds.width, subviews: subviews)
        for (subview, frame) in zip(subviews, placed.frames) {
            subview.place(at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY), proposal: .unspecified)
        }
    }

    private func arrange(width: CGFloat, subviews: Subviews) -> (size: CGSize, frames: [CGRect]) {
        var frames: [CGRect] = []
        var x: CGFloat = 0, y: CGFloat = 0, line: CGFloat = 0, widest: CGFloat = 0
        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > 0 && x + size.width > width {
                x = 0
                y += line + spacing
                line = 0
            }
            frames.append(CGRect(origin: CGPoint(x: x, y: y), size: size))
            x += size.width + spacing
            line = max(line, size.height)
            widest = max(widest, x - spacing)
        }
        return (CGSize(width: widest, height: y + line), frames)
    }
}

/// A switch with its label after it, the whole row one element (as the Gallery's).
struct SwitchRow: View {
    let id: String, label: String, on: Bool, enabled: Bool

    var body: some View {
        Toggle(label, isOn: .constant(on))
            .toggleStyle(.switch)
            .fixedSize()
            .disabled(!enabled)
            .accessibilityIdentifier(id)
    }
}

/// A check box with its label after it.
struct CheckRow: View {
    let id: String, label: String, state: CheckState, enabled: Bool

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: state.symbol)
                .foregroundStyle(state == .unchecked ? Color.secondary : Color.accentColor)
            Text(label)
        }
        .opacity(enabled ? 1 : 0.4)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityValue(state == .mixed ? "mixed" : state == .checked ? "1" : "0")
        .accessibilityIdentifier(id)
    }
}

/// A radio button with its label after it (SwiftUI has none on iOS).
struct RadioRow: View {
    let id: String, label: String, selected: Bool

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: selected ? "largecircle.fill.circle" : "circle")
                .foregroundStyle(selected ? Color.accentColor : Color.secondary)
            Text(label)
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
        .accessibilityIdentifier(id)
    }
}
