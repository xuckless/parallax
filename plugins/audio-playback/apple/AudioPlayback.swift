// The player follows Parallax's parallax-inlay-video (apple/VideoPlayer.swift and MediaCenter.swift: state read back in
// one place, one seek at a time, one audio session for every player), ported from expo/expo packages/expo-video @
// 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2023-present 650 Industries. MIT, see third_party/expo/LICENSE.
// Added: AVPlayerLooper, interruptions, the output going away, short sounds, a C entry point. src/apple.rs calls this.

import AVFoundation

#if canImport(UIKit)
import UIKit
#endif

/// `(context, kind, value, text)`: something a player says. Called on the main thread only.
public typealias ParallaxAudioEvent = @convention(c) (
  UnsafeMutableRawPointer?, Int32, Double, UnsafePointer<CChar>?
) -> Void

// The numbers below are src/apple.rs's too.

/// What an event is. `released` is a player's last: the context is not used after it.
private enum Kind: Int32 {
  case released, failed, state, duration, interruptionEnded, outputLost
}

private enum State: Int32 {
  case loading, ready, playing, paused, buffering, ended, failed
}

private enum Command: Int32 {
  case play, pause, stop, seek, volume, speed, looping
}

private enum Reading: Int32 {
  case position, duration, state
}

/// What a call answers; any other number is the OS's own error code.
private enum Code {
  static let ok: Int64 = 0
  static let noOutput: Int64 = 1
  static let unknownFormat: Int64 = 2
  static let notFound: Int64 = 3
  static let network: Int64 = 4

  static func of(_ error: Error?) -> Int64 {
    guard let error = error as NSError? else { return noOutput }
    if error.domain == NSURLErrorDomain { return error.code == NSURLErrorFileDoesNotExist ? notFound : network }
    let formats: [AVError.Code] = [.fileFormatNotRecognized, .decoderNotFound, .decodeFailed]
    if error.domain == AVFoundationErrorDomain && formats.contains(where: { $0.rawValue == error.code }) {
      return unknownFormat
    }
    return Int64(error.code)
  }
}

/// What every sound of the process shares: they are found here by number, and on iOS the one audio session.
@MainActor private enum Audio {
  static var players: [UInt64: LongSound] = [:]
  static var sounds: [UInt64: ShortSound] = [:]
  #if canImport(UIKit)
  /// Whether the session is ours to give back.
  private static var active = false

  private static var isRecording: Bool {
    let category = AVAudioSession.sharedInstance().category
    return category == .playAndRecord || category == .record
  }

  private static func set(_ category: AVAudioSession.Category, _ options: AVAudioSession.CategoryOptions) throws {
    let session = AVAudioSession.sharedInstance()
    guard session.category != category || session.categoryOptions != options else { return }
    try session.setCategory(category, mode: .default, options: options)
  }
  #endif

  /// Short sounds obey the silent switch and play over other apps' sound, unless a player holds the session.
  static func prepareShort() {
    #if canImport(UIKit)
    if !active && !isRecording { try? set(.ambient, []) }
    #endif
  }

  /// The session after something began or stopped to play. Active while a long sound plays, and between the sounds of one
  /// that may play in the background, where iOS would not give it again; then given back, so that other apps' sound
  /// returns. Someone who records keeps their category.
  @discardableResult static func settle() -> Int64 {
    #if canImport(UIKit)
    let session = AVAudioSession.sharedInstance()
    let playing = players.values.filter { $0.intent == .playing }
    do {
      if !playing.isEmpty {
        if !isRecording { try set(.playback, playing.allSatisfy(\.mixes) ? [.mixWithOthers] : []) }
        try session.setActive(true)
        active = true
      } else if active, !players.values.contains(where: \.holdsSession), !sounds.values.contains(where: \.isPlaying) {
        // A short sound still playing puts this off until it has finished.
        active = false
        if !isRecording {
          try session.setActive(false, options: .notifyOthersOnDeactivation)
          try set(.ambient, [])
        }
      }
    } catch {
      return Code.of(error)
    }
    #endif
    return Code.ok
  }
}

/// One long sound.
@MainActor private final class LongSound {
  enum Intent {
    /// At the start, and not to play.
    case ready
    case playing, paused, ended, failed
  }

  private enum Seeking {
    case idle
    /// AVPlayer can't seek while the item loads: once it is ready.
    case waiting(Double)
    /// On its way. `then`, where to go next, is the last place asked for meanwhile.
    case moving(to: Double, then: Double?)
  }

  private(set) var intent = Intent.ready
  /// It may play in the background, and has played.
  private(set) var holdsSession = false
  let mixes: Bool
  private let id: UInt64
  private let background: Bool
  private let asset: AVURLAsset
  private let av = AVQueuePlayer()
  private var looper: AVPlayerLooper?
  private var looping = false
  private var speed: Float = 1
  private var seeking = Seeking.idle
  private var opened = false
  private var told = State.loading
  private var interrupted = false
  private var sink: UnsafeMutableRawPointer?
  private let event: ParallaxAudioEvent
  private var playerObservers: [NSKeyValueObservation] = []
  private var watched: AVPlayerItem?
  private var itemObserver: NSKeyValueObservation?
  private var notifications: [NSObjectProtocol] = []

  init(
    id: UInt64, url: URL, background: Bool, mixes: Bool, sink: UnsafeMutableRawPointer?,
    event: @escaping ParallaxAudioEvent
  ) {
    self.id = id
    self.background = background
    self.mixes = mixes
    self.sink = sink
    self.event = event
    asset = AVURLAsset(url: url)
    // AVPlayerLooper needs `advance`; without it the last item must stay, to be sought back and played again.
    av.actionAtItemEnd = .pause
    playerObservers = [watch(av, \.timeControlStatus), watch(av, \.reasonForWaitingToPlay), watch(av, \.currentItem)]
    notifications = [
      // From any item: the looper's copies share the asset.
      listen(.AVPlayerItemDidPlayToEndTime) { player, note in
        guard (note.object as? AVPlayerItem)?.asset === player.asset, !player.looping else { return }
        player.end()
      },
      listen(.AVPlayerItemFailedToPlayToEndTime) { player, note in
        guard (note.object as? AVPlayerItem)?.asset === player.asset else { return }
        player.fail(note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error)
      },
    ]
    #if canImport(UIKit)
    notifications += [
      listen(AVAudioSession.interruptionNotification) { player, note in player.interruption(note) },
      listen(AVAudioSession.routeChangeNotification) { player, note in player.routeChanged(note) },
      // Every audio object is invalid after this: the app opens the sound again.
      listen(AVAudioSession.mediaServicesWereResetNotification) { player, _ in
        player.fail(NSError(domain: AVFoundationErrorDomain, code: AVError.Code.mediaServicesWereReset.rawValue))
      },
      // It does not start again by itself, as on Android.
      listen(UIApplication.didEnterBackgroundNotification) { player, _ in
        if !player.background, player.intent == .playing { player.halt(.paused) }
      },
    ]
    #endif
    av.insert(AVPlayerItem(asset: asset), after: nil)
    refresh()
  }

  /// AVFoundation changes these on any thread.
  private func watch<O: NSObject, T>(_ object: O, _ path: KeyPath<O, T>) -> NSKeyValueObservation {
    object.observe(path) { [weak self] _, _ in DispatchQueue.main.async { self?.refresh() } }
  }

  private func listen(
    _ name: Notification.Name, _ act: @escaping @MainActor (LongSound, Notification) -> Void
  ) -> NSObjectProtocol {
    NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] note in
      MainActor.assumeIsolated { if let self { act(self, note) } }
    }
  }

  private func send(_ kind: Kind, _ value: Double = 0, _ words: String = "") {
    guard let sink else { return }
    words.withCString { event(sink, kind.rawValue, value, $0) }
  }

  // MARK: - State

  var state: State {
    switch intent {
    case .failed: return .failed
    case .ended: return .ended
    case _ where !opened: return .loading
    case .ready: return .ready
    case .paused: return .paused
    case .playing:
      switch av.timeControlStatus {
      case .paused: return .paused
      case .waitingToPlayAtSpecifiedRate:
        return av.reasonForWaitingToPlay == .toMinimizeStalls ? .buffering : .playing
      default: return .playing
      }
    }
  }

  private func tell() {
    let now = state
    guard now != told else { return }
    told = now
    send(.state, Double(now.rawValue))
  }

  /// Everything AVPlayer says, compared with what was told last.
  private func refresh() {
    guard intent != .failed, let item = av.currentItem else { return }
    if item !== watched {
      watched = item
      // Another speed, the same pitch.
      item.audioTimePitchAlgorithm = .spectral
      itemObserver = watch(item, \.status)
    }
    if item.status == .failed { return fail(item.error) }
    if item.status == .readyToPlay {
      if case .waiting(let at) = seeking { go(to: at) }
      if !opened {
        opened = true
        if let duration { send(.duration, duration) }
      }
    }
    tell()
  }

  private func fail(_ error: Error?) {
    guard intent != .failed else { return }
    intent = .failed
    holdsSession = false
    av.pause()
    Audio.settle()
    send(.failed, Double(Code.of(error)), error?.localizedDescription ?? "the sound can't be played")
    tell()
  }

  private func end() {
    intent = .ended
    av.pause()
    Audio.settle()
    tell()
  }

  // MARK: - Time

  /// Nil for a live stream, and until it is known.
  var duration: Double? {
    guard let seconds = av.currentItem?.duration.seconds, seconds.isFinite else { return nil }
    return seconds
  }

  /// Where it is, or where it is on its way to.
  var position: Double {
    switch seeking {
    case .waiting(let at): return at
    case .moving(let to, let next): return next ?? to
    case .idle:
      let at = av.currentTime().seconds
      return at.isFinite ? at : 0
    }
  }

  private func seek(to value: Double) {
    let at = max(0, value)
    if intent != .playing { intent = at == 0 ? .ready : .paused }
    switch seeking {
    case .moving(let to, _): seeking = .moving(to: to, then: at)
    case .idle, .waiting:
      if av.currentItem?.status == .readyToPlay { go(to: at) } else { seeking = .waiting(at) }
    }
    tell()
  }

  /// One exact seek at a time, then on to where the last one wanted.
  private func go(to at: Double) {
    seeking = .moving(to: at, then: nil)
    let time = CMTime(seconds: at, preferredTimescale: 48000)
    av.seek(to: time, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
      DispatchQueue.main.async { self?.arrive() }
    }
  }

  private func arrive() {
    guard case .moving(_, let next) = seeking else { return }
    if let next { return go(to: next) }
    seeking = .idle
    refresh()
  }

  // MARK: - Commands

  func run(_ command: Command, _ value: Double) -> Int64 {
    // A failed player does nothing more.
    guard intent != .failed else { return Code.ok }
    switch command {
    case .play: return play()
    case .pause: halt(.paused)
    case .stop:
      halt(.paused)
      seek(to: 0)
    case .seek: seek(to: value)
    case .volume: av.volume = Float(value)
    case .speed:
      speed = Float(value)
      if intent == .playing { av.rate = speed }
    case .looping: loop(value != 0)
    }
    return Code.ok
  }

  private func play() -> Int64 {
    if intent == .ended { seek(to: 0) }
    interrupted = false
    intent = .playing
    let code = Audio.settle()
    guard code == Code.ok else {
      intent = .paused
      tell()
      return code
    }
    holdsSession = background
    av.rate = speed
    tell()
    return Code.ok
  }

  private func halt(_ next: Intent) {
    intent = next
    interrupted = false
    av.pause()
    Audio.settle()
    tell()
  }

  private func loop(_ on: Bool) {
    guard on != looping else { return }
    looping = on
    guard on else {
      // The current pass plays out.
      looper?.disableLooping()
      av.actionAtItemEnd = .pause
      return
    }
    let at = intent == .ended ? 0 : position
    if intent == .ended { intent = .paused }
    av.actionAtItemEnd = .advance
    av.removeAllItems()
    looper = AVPlayerLooper(player: av, templateItem: AVPlayerItem(asset: asset))
    seeking = at > 0 ? .waiting(at) : .idle
    if intent == .playing { av.rate = speed }
    refresh()
  }

  // MARK: - The system

  #if canImport(UIKit)
  private func interruption(_ note: Notification) {
    guard let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt,
      let type = AVAudioSession.InterruptionType(rawValue: raw)
    else { return }
    switch type {
    case .began:
      guard intent == .playing else { return }
      // The session stays as iOS left it: given back now, the notice of the end might not come.
      intent = .paused
      av.pause()
      interrupted = true
      tell()
    case .ended:
      guard interrupted else { return }
      interrupted = false
      Audio.settle()
      let options = note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
      let resume = AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume)
      send(.interruptionEnded, resume ? 1 : 0)
    @unknown default: return
    }
  }

  private func routeChanged(_ note: Notification) {
    guard let raw = note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt,
      AVAudioSession.RouteChangeReason(rawValue: raw) == .oldDeviceUnavailable,
      intent == .playing
    else { return }
    halt(.paused)
    send(.outputLost)
  }
  #endif

  func close() {
    for notification in notifications { NotificationCenter.default.removeObserver(notification) }
    notifications = []
    playerObservers = []
    itemObserver = nil
    watched = nil
    looper?.disableLooping()
    looper = nil
    av.pause()
    // If we don't do this AVPlayer doesn't get deallocated
    av.removeAllItems()
    Audio.players[id] = nil
    Audio.settle()
    send(.released)
    sink = nil
  }
}

/// One short sound: a few players over the same bytes, so that it can play over itself.
@MainActor private final class ShortSound: NSObject, AVAudioPlayerDelegate {
  private static let voiceCount = 4

  private let data: Data
  private var voices: [AVAudioPlayer] = []
  /// The one to start over when all of them play.
  private var oldest = 0
  private var reset: NSObjectProtocol?

  init(data: Data) throws {
    self.data = data
    super.init()
    try makeVoices()
    #if canImport(UIKit)
    reset = NotificationCenter.default.addObserver(
      forName: AVAudioSession.mediaServicesWereResetNotification, object: nil, queue: .main
    ) { [weak self] _ in
      MainActor.assumeIsolated {
        Audio.prepareShort()
        try? self?.makeVoices()
      }
    }
    #endif
  }

  private func makeVoices() throws {
    voices = try (0..<Self.voiceCount).map { _ in
      let voice = try AVAudioPlayer(data: data)
      voice.delegate = self
      voice.prepareToPlay()
      return voice
    }
  }

  var isPlaying: Bool { voices.contains(where: \.isPlaying) }

  func play(volume: Float) -> Int64 {
    var voice = voices.first { !$0.isPlaying }
    if voice == nil {
      voice = voices[oldest]
      oldest = (oldest + 1) % voices.count
    }
    voice?.currentTime = 0
    voice?.volume = volume
    return voice?.play() == true ? Code.ok : Code.noOutput
  }

  nonisolated func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
    DispatchQueue.main.async { Audio.settle() }
  }

  func close() {
    if let reset { NotificationCenter.default.removeObserver(reset) }
    for voice in voices { voice.stop() }
    voices = []
  }
}

// MARK: - C

// Every entry is called on the main thread: neither side of src/apple.rs is `Send`.

/// `location` is a path when `isFile`, else an address: false when it is none.
@_cdecl("parallax_audio_open")
public func parallaxAudioOpen(
  _ id: UInt64, _ location: UnsafePointer<CChar>, _ isFile: Bool, _ background: Bool, _ mixes: Bool,
  _ context: UnsafeMutableRawPointer?, _ event: @escaping ParallaxAudioEvent
) -> Bool {
  let url =
    isFile
    ? URL(fileURLWithFileSystemRepresentation: location, isDirectory: false, relativeTo: nil)
    : URL(string: String(cString: location))
  return MainActor.assumeIsolated {
    guard let url else {
      event(context, Kind.released.rawValue, 0, nil)
      return false
    }
    Audio.players[id] = LongSound(
      id: id, url: url, background: background, mixes: mixes, sink: context, event: event)
    return true
  }
}

@_cdecl("parallax_audio_command")
public func parallaxAudioCommand(_ id: UInt64, _ command: Int32, _ value: Double) -> Int64 {
  MainActor.assumeIsolated {
    guard let player = Audio.players[id], let command = Command(rawValue: command) else { return Code.ok }
    return player.run(command, value)
  }
}

/// Seconds, or the state's number; -1 for a duration that is not known.
@_cdecl("parallax_audio_read")
public func parallaxAudioRead(_ id: UInt64, _ reading: Int32) -> Double {
  MainActor.assumeIsolated {
    guard let player = Audio.players[id], let reading = Reading(rawValue: reading) else { return -1 }
    switch reading {
    case .position: return player.position
    case .duration: return player.duration ?? -1
    case .state: return Double(player.state.rawValue)
    }
  }
}

@_cdecl("parallax_audio_close")
public func parallaxAudioClose(_ id: UInt64) {
  MainActor.assumeIsolated { Audio.players[id]?.close() }
}

@_cdecl("parallax_audio_sound_load")
public func parallaxAudioSoundLoad(_ id: UInt64, _ bytes: UnsafePointer<UInt8>, _ count: Int) -> Int64 {
  let data = Data(bytes: bytes, count: count)
  return MainActor.assumeIsolated {
    Audio.prepareShort()
    do {
      Audio.sounds[id] = try ShortSound(data: data)
      return Code.ok
    } catch {
      // Core Audio's codes for bytes it can't read are many; all mean this.
      return Code.unknownFormat
    }
  }
}

@_cdecl("parallax_audio_sound_play")
public func parallaxAudioSoundPlay(_ id: UInt64, _ volume: Double) -> Int64 {
  MainActor.assumeIsolated { Audio.sounds[id]?.play(volume: Float(volume)) ?? Code.noOutput }
}

@_cdecl("parallax_audio_sound_close")
public func parallaxAudioSoundClose(_ id: UInt64) {
  MainActor.assumeIsolated {
    Audio.sounds.removeValue(forKey: id)?.close()
    Audio.settle()
  }
}
