// Ported from expo/expo packages/expo-video/ios/NowPlayingManager.swift, AudioSessionPolicy.swift and
// VideoManager.swift @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2024-present 650 Industries. MIT, see
// third_party/expo/LICENSE.

import AVFoundation
import MediaPlayer

/// What the app's players share: the audio session, and the lock screen's and Control Center's media controls. One per
/// process because the OS has one of each per process.
@MainActor final class MediaCenter {
  static let shared = MediaCenter()

  private static let skipTimeInterval = 10.0
  private var players: [VideoPlayerInlay] = []
  /// The player the controls are for: the one that began to play last, of those with a title or an artist.
  private var current: VideoPlayerInlay?
  private var targets: [(command: MPRemoteCommand, target: Any)] = []

  func join(_ player: VideoPlayerInlay) { players.append(player) }

  func leave(_ player: VideoPlayerInlay) {
    players.removeAll { $0 === player }
    update()
  }

  /// A player began or stopped to play, was muted, titled or moved.
  func update() {
    #if canImport(UIKit)
    updateAudioSession()
    #endif
    updateNowPlaying()
  }

  // MARK: - Now playing

  private func updateNowPlaying() {
    let titled = players.filter(\.isTitled)
    let playing = titled.filter { $0.av.timeControlStatus != .paused }.max { $0.started < $1.started }
    current = playing ?? titled.first { $0 === current } ?? titled.first
    let center = MPNowPlayingInfoCenter.default()
    guard let current else {
      guard !targets.isEmpty else { return }
      for (command, target) in targets { command.removeTarget(target) }
      targets = []
      center.nowPlayingInfo = nil
      center.playbackState = .stopped
      return
    }
    if targets.isEmpty { addTargets() }
    center.nowPlayingInfo = [
      MPMediaItemPropertyTitle: current.props.nowPlayingTitle,
      MPMediaItemPropertyArtist: current.props.nowPlayingArtist,
      MPMediaItemPropertyPlaybackDuration: current.duration,
      // The OS counts on from here by itself, at the rate below.
      MPNowPlayingInfoPropertyElapsedPlaybackTime: current.elapsed,
      MPNowPlayingInfoPropertyPlaybackRate: current.av.timeControlStatus == .playing ? current.av.rate : 0,
      MPNowPlayingInfoPropertyIsLiveStream: current.av.currentItem?.duration.isIndefinite ?? false,
      MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.video.rawValue,
    ]
    // macOS goes by this; iOS by the audio session.
    center.playbackState = playing == nil ? .paused : .playing
  }

  /// Every control there is: a row adds one.
  private func addTargets() {
    let commands = MPRemoteCommandCenter.shared()
    let skip = Self.skipTimeInterval
    commands.skipForwardCommand.preferredIntervals = [NSNumber(value: skip)]
    commands.skipBackwardCommand.preferredIntervals = [NSNumber(value: skip)]
    let rows: [(MPRemoteCommand, @MainActor (VideoPlayerInlay, MPRemoteCommandEvent) -> Void)] = [
      (commands.playCommand, { player, _ in player.play() }),
      (commands.pauseCommand, { player, _ in player.av.pause() }),
      // Headphones with one button.
      (
        commands.togglePlayPauseCommand,
        { player, _ in if player.av.timeControlStatus == .paused { player.play() } else { player.av.pause() } }
      ),
      (commands.skipForwardCommand, { player, _ in player.seekToSeconds(player.elapsed + skip) }),
      (commands.skipBackwardCommand, { player, _ in player.seekToSeconds(player.elapsed - skip) }),
      (
        commands.changePlaybackPositionCommand,
        { player, event in
          if let event = event as? MPChangePlaybackPositionCommandEvent { player.seekToSeconds(event.positionTime) }
        }
      ),
    ]
    targets = rows.map { command, act in
      // `MPRemoteCommandCenter` is a process-wide singleton that other code may disable on teardown, so re-enable the
      // commands we handle to keep the lock screen controls working.
      command.isEnabled = true
      let target = command.addTarget { [weak self] event in
        DispatchQueue.main.async { if let player = self?.current { act(player, event) } }
        return .success
      }
      return (command, target)
    }
  }

  // MARK: - Audio session

  #if canImport(UIKit)
  // Setting it usually takes less than 5ms, but in some cases (initial setup) it takes up to 70ms. Because of this we
  // dispatch it on another queue to minimize the load on main queue.
  private static let sessionQueue = DispatchQueue(label: "parallax.inlay.audio-session")

  /// What was last asked of the session.
  private var asked: (isOutputtingAudio: Bool, shouldMix: Bool)?

  private func updateAudioSession() {
    guard !players.isEmpty else { return }
    let isOutputtingAudio = players.contains { $0.av.timeControlStatus != .paused && !$0.av.isMuted }
    // The now playing notification won't be shown if we allow the audio to mix with others
    let shouldMix = !isOutputtingAudio && !players.contains(where: \.isTitled)
    if let asked, asked == (isOutputtingAudio, shouldMix) { return }
    asked = (isOutputtingAudio, shouldMix)
    Self.sessionQueue.async {
      let session = AVAudioSession.sharedInstance()
      // The app configured the session for recording, which already supports video playback. Switching to `.playback`
      // would stop the microphone input, so keep the app's configuration.
      if session.category != .playAndRecord {
        var options = session.categoryOptions
        if shouldMix { options.insert(.mixWithOthers) } else { options.remove(.mixWithOthers) }
        // Without them a video still plays, as the app's own session has it.
        try? session.setCategory(.playback, mode: .moviePlayback, options: options)
      }
      if isOutputtingAudio { try? session.setActive(true) }
    }
  }
  #endif
}

extension VideoPlayerInlay {
  fileprivate var isTitled: Bool { !props.nowPlayingTitle.isEmpty || !props.nowPlayingArtist.isEmpty }

  fileprivate var elapsed: Double {
    let at = av.currentTime().seconds
    return at.isFinite ? at : 0
  }
}
