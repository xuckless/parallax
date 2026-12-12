// Ported from expo/expo packages/expo-video/ios/VideoPlayer.swift, VideoPlayerObserver.swift, VideoPlayerSeeker.swift
// and VideoManager.swift @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2023-present 650 Industries. MIT, see
// third_party/expo/LICENSE.

import AVFoundation
import parallax_inlay

#if canImport(UIKit)
import UIKit
#endif

/// `AVPlayer`, whoever shows its picture. What it does is read back in one place, `refresh`, whatever told it to look.
final class VideoPlayerInlay: VideoPlayerInlayBase {
  /// Why it stands still with `playing` true. Not the person's doing, so `playing` says nothing of it.
  struct Holds: OptionSet {
    let rawValue: Int
    static let background = Holds(rawValue: 1)
    /// iOS pauses a player whose controls leave the full screen.
    static let leavingFullScreen = Holds(rawValue: 2)
  }

  private enum Halt {
    case ended
    case failed
  }

  private enum Seeking {
    case idle
    /// AVPlayer can't seek while the item loads: once it is ready.
    case waiting(Double)
    /// On its way. `then`, where to go next, is the last place asked for meanwhile.
    case moving(then: Double?)
  }

  let av = AVPlayer()
  /// Its picture in picture or full screen, which lives on when its view goes to another inlay or away.
  var outside: AnyObject?
  /// The inlays with the OS's controls on it.
  let controls = NSHashTable<VideoViewWithControlsInlay>.weakObjects()
  /// When it last began to play: the media controls are the latest one's.
  private(set) var started = Date.distantPast
  private var plays = false

  private var isStale = false
  private var halt: Halt?
  private var seeking = Seeking.idle
  private var holds: Holds = []
  private var keys: ContentKeys?
  private var toldStatus: PlaybackStatus?
  private var toldSize = CGSize.zero
  private var playerObservers: [NSKeyValueObservation] = []
  private var itemObservers: [NSKeyValueObservation] = []
  private var itemNotifications: [NSObjectProtocol] = []
  private var appNotifications: [NSObjectProtocol] = []
  private var timeObserver: Any?

  override init() {
    super.init()
    // With `pause`, its pausing can arrive before the news that it ended, and look like the person's.
    av.actionAtItemEnd = .none
    playerObservers = [watch(av, \.timeControlStatus), watch(av, \.reasonForWaitingToPlay)]
    #if canImport(UIKit)
    appNotifications = [
      listen(UIApplication.didEnterBackgroundNotification) { $0.enterBackground() },
      listen(UIApplication.willEnterForegroundNotification) { $0.enterForeground() },
      // When the system resets media services all audio/video objects become invalid.
      listen(AVAudioSession.mediaServicesWereResetNotification) { $0.reload() },
    ]
    #endif
    MediaCenter.shared.join(self)
  }

  /// AVFoundation changes these on any thread.
  private func watch<O: NSObject, T>(_ object: O, _ path: KeyPath<O, T>) -> NSKeyValueObservation {
    object.observe(path) { [weak self] _, _ in DispatchQueue.main.async { self?.refresh() } }
  }

  private func listen(
    _ name: Notification.Name, from object: Any? = nil, _ act: @escaping @MainActor (VideoPlayerInlay) -> Void
  ) -> NSObjectProtocol {
    NotificationCenter.default.addObserver(forName: name, object: object, queue: .main) { [weak self] _ in
      MainActor.assumeIsolated { if let self { act(self) } }
    }
  }

  // MARK: - Props

  override func setMediaAddress(_ source: String) { isStale = true }
  override func setHttpHeaders(_ headers: [HttpHeader]) { isStale = true }
  override func setDrm(_ drm: DrmConfiguration?) { isStale = true }
  override func setMuted(_ muted: Bool) { av.isMuted = muted }
  override func setVolume(_ volume: Double) { av.volume = Float(volume) }

  override func setPlaying(_ playing: Bool) {
    if playing { restart() }
  }

  override func setPlaybackRate(_ rate: Double) {
    if #available(macOS 13.0, *) { av.defaultRate = Float(rate) }
    if plays { av.rate = Float(rate) }
  }

  override func setPlaysInBackground(_ playsInBackground: Bool) {
    #if canImport(UIKit)
    av.audiovisualBackgroundPlaybackPolicy = playsInBackground ? .continuesIfPossible : .automatic
    #endif
  }

  override func setSecondsBetweenTimeUpdates(_ timeEvery: Double) {
    stopTimeUpdates()
    guard timeEvery > 0 else { return }
    let interval = CMTime(seconds: timeEvery, preferredTimescale: 1000)
    timeObserver = av.addPeriodicTimeObserver(forInterval: interval, queue: .main) { [weak self] _ in
      MainActor.assumeIsolated { self?.tellTime() }
    }
  }

  private func stopTimeUpdates() {
    if let timeObserver { av.removeTimeObserver(timeObserver) }
    timeObserver = nil
  }

  override func propsChanged() {
    if isStale { load() }
    settle()
    MediaCenter.shared.update()
  }

  // MARK: - Source

  private func load(from start: Double? = nil) {
    isStale = false
    itemObservers = []
    for notification in itemNotifications { NotificationCenter.default.removeObserver(notification) }
    itemNotifications = []
    halt = nil
    seeking = start.map { .waiting($0) } ?? .idle
    keys = nil
    toldStatus = nil
    toldSize = .zero
    let source = props.mediaAddress
    guard !source.isEmpty else { return av.replaceCurrentItem(with: nil) }
    guard let url = source.hasPrefix("/") ? URL(fileURLWithPath: source) : URL(string: source) else {
      av.replaceCurrentItem(with: nil)
      return fail("not a path or URL: \(source)")
    }
    var options: [String: Any] = [:]
    if !props.httpHeaders.isEmpty {
      // No public key has it; every player that sends headers (expo-video, video_player) uses this one.
      options["AVURLAssetHTTPHeaderFieldsKey"] = Dictionary(
        props.httpHeaders.map { ($0.name, $0.value) }, uniquingKeysWith: { $1 })
    }
    let asset = AVURLAsset(url: url, options: options)
    if let drm = props.drm {
      guard drm.scheme == .fairPlay else {
        av.replaceCurrentItem(with: nil)
        return fail("\(drm.scheme) does not play on Apple's systems: FairPlay does")
      }
      keys = ContentKeys(drm, for: asset)
    }
    let item = AVPlayerItem(asset: asset)
    itemObservers = [watch(item, \.status), watch(item, \.presentationSize)]
    itemNotifications = [
      listen(.AVPlayerItemDidPlayToEndTime, from: item) { $0.end() },
      listen(AVPlayerItem.timeJumpedNotification, from: item) { $0.jumped() },
      listen(.AVPlayerItemFailedToPlayToEndTime, from: item) { player in
        player.fail(player.av.currentItem?.error?.localizedDescription ?? "playback stopped before the end")
      },
    ]
    av.replaceCurrentItem(with: item)
    refresh()
  }

  /// Again from where it is.
  private func reload() {
    let at = av.currentTime().seconds
    load(from: at.isFinite && at > 0 ? at : nil)
    settle()
  }

  private func fail(_ why: String) {
    guard halt != .failed else { return }
    halt = .failed
    sendPlaybackFailedEvent(why)
    stopped()
    for inlay in controls.allObjects { inlay.firstFrameDrawn() }
  }

  /// Nothing to wait for, with sound alone or an error: the OS's controls are all there is to see.
  var showsNoPicture: Bool {
    guard halt != .failed else { return true }
    guard let item = av.currentItem, item.status == .readyToPlay else { return false }
    return !item.tracks.contains { $0.assetTrack?.mediaType == .video }
  }

  // MARK: - Playing

  private func settle() {
    guard props.playing && halt == nil && holds.isEmpty else { return av.pause() }
    guard av.timeControlStatus == .paused else { return }
    av.play()
    if #unavailable(macOS 13.0) { av.rate = Float(props.playbackRate) }
  }

  /// `playing` set anew, by the app or the person: an ended video starts over, a failed one is tried again.
  private func restart() {
    switch halt {
    case .ended: seekToSeconds(0)
    // Not when another source is on its way in.
    case .failed where !isStale: reload()
    case .failed, nil: break
    }
  }

  /// The person's play, from outside the app's own controls.
  func play() {
    holds = []
    if !props.playing { sendPlayingChangedBySystemEvent(true) }
    restart()
    settle()
  }

  /// The OS is about to pause it for `hold`.
  func expect(_ hold: Holds) { holds.insert(hold) }

  func release(_ hold: Holds) {
    holds.remove(hold)
    settle()
  }

  #if canImport(UIKit)
  private func enterBackground() {
    guard !props.playsInBackground && outside == nil else { return }
    expect(.background)
    settle()
  }

  private func enterForeground() {
    release(.background)
    // While the app is backgrounded iOS can release the decode pipeline, leaving items in a `.failed` state once we
    // come back.
    if halt == .failed { reload() }
  }
  #endif

  private func end() {
    guard !props.looping else { return av.seek(to: .zero) }
    halt = .ended
    av.pause()
    tellTime()
    refresh()
    stopped()
  }

  /// It stopped by itself: the app hears so, and its next `playing` starts it again. Not while the OS holds it (in the
  /// background iOS can fail an item it only suspended), which `release` undoes by itself.
  private func stopped() {
    if props.playing && holds.isEmpty { sendPlayingChangedBySystemEvent(false) }
  }

  /// The person went back into an ended video with the OS's controls; `arrive` ends the app's own seeks.
  private func jumped() {
    if case .idle = seeking, halt == .ended, let item = av.currentItem, item.currentTime() < item.duration {
      halt = nil
    }
    refresh()
  }

  /// Everything AVPlayer says, compared with what was told last.
  private func refresh() {
    guard let item = av.currentItem else { return }
    if item.status == .failed { fail(item.error?.localizedDescription ?? "the video can't be played") }
    if item.status == .readyToPlay {
      if case .waiting(let at) = seeking { go(to: at) }
      if showsNoPicture { for inlay in controls.allObjects { inlay.firstFrameDrawn() } }
    }

    let size = item.presentationSize
    if size != toldSize && size != .zero {
      toldSize = size
      sendVideoSizeChangedEvent(VideoSize(width: size.width, height: size.height))
    }

    let wasPlaying = plays
    plays = av.timeControlStatus != .paused
    if plays && !wasPlaying { started = Date() }
    if plays != props.playing && item.status == .readyToPlay && halt == nil && holds.isEmpty {
      sendPlayingChangedBySystemEvent(plays)
    }

    if let status = status(of: item), status != toldStatus {
      if toldStatus == .loading { tellTime() }
      toldStatus = status
      sendPlaybackStatusChangedEvent(status)
    }
    MediaCenter.shared.update()
  }

  private func status(of item: AVPlayerItem) -> PlaybackStatus? {
    switch (halt, item.status) {
    case (.ended, _): return .ended
    // `failed` says it.
    case (.failed, _), (nil, .failed): return nil
    case (nil, .readyToPlay): return av.reasonForWaitingToPlay == .toMinimizeStalls ? .buffering : .ready
    case (nil, .unknown): return .loading
    @unknown default: return .loading
    }
  }

  // MARK: - Time

  /// 0 for a live stream, and until it is known.
  var duration: Double {
    let seconds = av.currentItem?.duration.seconds ?? 0
    return seconds.isFinite ? seconds : 0
  }

  private func tellTime() {
    guard let item = av.currentItem, item.status == .readyToPlay else { return }
    let at = item.currentTime().seconds
    let ranges = item.loadedTimeRanges.map(\.timeRangeValue)
    let buffered = ranges.first { $0.start.seconds <= at && $0.end.seconds >= at }?.end.seconds
    sendPlaybackTimeUpdatedEvent(
      PlaybackTime(positionSeconds: at, durationSeconds: duration, bufferedSeconds: buffered ?? at))
  }

  override func seekToSeconds(_ value: Double) {
    // Only clamp the lower limit, AVPlayer automatically clamps the upper limit.
    let at = max(0, value)
    switch seeking {
    case .moving: seeking = .moving(then: at)
    case .idle, .waiting:
      if av.currentItem?.status == .readyToPlay { go(to: at) } else { seeking = .waiting(at) }
    }
  }

  /// One seek at a time, then on to where the last one wanted: more frames show while the person scrubs. See
  /// https://developer.apple.com/library/archive/qa/qa1820/_index.html#//apple_ref/doc/uid/DTS40016828.
  private func go(to at: Double) {
    seeking = .moving(then: nil)
    let time = CMTime(seconds: at, preferredTimescale: 600)
    av.seek(to: time, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
      DispatchQueue.main.async { self?.arrive() }
    }
  }

  private func arrive() {
    guard case .moving(let next) = seeking else { return }
    if let next { return go(to: next) }
    seeking = .idle
    if halt == .ended { halt = nil }
    settle()
    refresh()
  }

  override func willBeDestroyed() {
    MediaCenter.shared.leave(self)
    stopTimeUpdates()
    playerObservers = []
    itemObservers = []
    for notification in appNotifications + itemNotifications { NotificationCenter.default.removeObserver(notification) }
    keys = nil
    outside = nil
    // If we don't do this AVPlayer doesn't get deallocated
    av.pause()
    av.replaceCurrentItem(with: nil)
  }
}
