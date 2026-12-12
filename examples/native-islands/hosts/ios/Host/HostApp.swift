// A SwiftUI app that knows nothing of Parallax but its package: a scrolling page of native rows with two islands in it.

import ParallaxNativeIslands
import SwiftUI

@main
struct HostApp: App {
  var body: some Scene {
    WindowGroup { Page() }
  }
}

private struct Page: View {
  @State private var counted = "3"
  @State private var wifi = true
  private let counter = ParallaxNativeIslandMessageSender()

  var body: some View {
    NavigationStack {
      ScrollView {
        LazyVStack(spacing: 16) {
          rows(1...6)
          ParallaxNativeIsland(
            "counter", argumentsJSON: #"{"from": 3}"#, messageSender: counter,
            onMessageFromIsland: { name, payloadJSON in if name == "count" { counted = payloadJSON } }
          ) { Waiting() }
          .frame(height: 160)
          .clipShape(RoundedRectangle(cornerRadius: 16))
          HStack {
            Text("The island counted to \(counted)")
            Spacer()
            Button("Reset it") { counter.sendMessageToIsland("reset") }
          }
          .padding(.horizontal)
          rows(7...14)
          ParallaxNativeIsland(
            "settings",
            onMessageFromIsland: { name, payloadJSON in if name == "wifi" { wifi = payloadJSON == "true" } }
          ) { Waiting() }
          .frame(height: 120)
          Text(wifi ? "The island's switch is on" : "The island's switch is off")
          rows(15...40)
        }
        .padding()
      }
      .navigationTitle("Native page")
    }
  }

  private func rows(_ numbers: ClosedRange<Int>) -> some View {
    ForEach(numbers, id: \.self) { number in
      Label("Native row \(number)", systemImage: "square.stack")
        .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
        .padding(.horizontal)
        .background(.quaternary, in: RoundedRectangle(cornerRadius: 12))
    }
  }
}

/// What shows until an island draws.
private struct Waiting: View {
  var body: some View { Color(.secondarySystemBackground).overlay(ProgressView()) }
}
