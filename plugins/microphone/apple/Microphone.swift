// The microphone's permission (iPhone: AVAudioApplication, before iOS 17 AVAudioSession; Mac: AVCaptureDevice) and the
// iPhone's audio session while it records.

import AVFoundation
import Foundation

/// `(context, word)`: one of parallax-permissions' words.
public typealias ParallaxMicrophoneDone = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<CChar>?) -> Void

#if os(iOS)
private func word() -> String {
  if #available(iOS 17.0, *) {
    switch AVAudioApplication.shared.recordPermission {
    case .undetermined: return "not_asked"
    case .granted: return "allowed"
    default: return "blocked"
    }
  }
  switch AVAudioSession.sharedInstance().recordPermission {
  case .undetermined: return "not_asked"
  case .granted: return "allowed"
  default: return "blocked"
  }
}

private func request(_ then: @escaping () -> Void) {
  if #available(iOS 17.0, *) {
    AVAudioApplication.requestRecordPermission { _ in then() }
  } else {
    AVAudioSession.sharedInstance().requestRecordPermission { _ in then() }
  }
}
#else
private func word() -> String {
  switch AVCaptureDevice.authorizationStatus(for: .audio) {
  case .notDetermined: return "not_asked"
  case .authorized: return "allowed"
  case .restricted: return "restricted"
  default: return "blocked"
  }
}

private func request(_ then: @escaping () -> Void) {
  AVCaptureDevice.requestAccess(for: .audio) { _ in then() }
}
#endif

/// `done` is called once, on any thread.
@_cdecl("parallax_microphone_permission")
public func parallaxMicrophonePermission(
  _ ask: Bool,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxMicrophoneDone
) {
  let answer = { word().withCString { done(context, $0) } }
  if ask && word() == "not_asked" {
    request(answer)
  } else {
    answer()
  }
}

#if os(iOS)
private let lock = NSLock()
private var holders = 0
/// What the app had before the first recording, when it was changed.
private var before: (category: AVAudioSession.Category, mode: AVAudioSession.Mode, options: AVAudioSession.CategoryOptions)?

/// Sets `playAndRecord`, mixing with others, unless the app already has it. 0, or the error's code.
@_cdecl("parallax_microphone_session_begin")
public func parallaxMicrophoneSessionBegin() -> Int {
  lock.lock()
  defer { lock.unlock() }
  let session = AVAudioSession.sharedInstance()
  do {
    if holders == 0 {
      if session.category != .playAndRecord {
        let had = (category: session.category, mode: session.mode, options: session.categoryOptions)
        try session.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetooth, .mixWithOthers])
        before = had
      }
      try session.setActive(true)
    }
    holders += 1
    return 0
  } catch {
    if holders == 0, let had = before {
      try? session.setCategory(had.category, mode: had.mode, options: had.options)
      before = nil
    }
    return (error as NSError).code
  }
}

/// Gives the category back after the last recording. The session is deactivated only for an app that had never set one
/// (`soloAmbient`), so that a player's session goes on.
@_cdecl("parallax_microphone_session_end")
public func parallaxMicrophoneSessionEnd() {
  lock.lock()
  defer { lock.unlock() }
  holders -= 1
  guard holders == 0, let had = before else { return }
  before = nil
  let session = AVAudioSession.sharedInstance()
  if had.category == .soloAmbient {
    try? session.setActive(false, options: .notifyOthersOnDeactivation)
  }
  try? session.setCategory(had.category, mode: had.mode, options: had.options)
}
#endif
