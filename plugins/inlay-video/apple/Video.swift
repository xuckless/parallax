import AVKit
import parallax_inlay

extension VideoFit {
  var gravity: AVLayerVideoGravity {
    switch self {
    case .contain: return .resizeAspect
    case .cover: return .resizeAspectFill
    case .fill: return .resize
    }
  }
}

/// One player's picture on a layer. While picture in picture is up the player keeps this, so it goes on when the view
/// it left goes to another inlay; the next inlay of that player takes it back.
@MainActor private final class Picture: NSObject, @preconcurrency AVPictureInPictureControllerDelegate {
  let player: PlayerInlay
  let layer: AVPlayerLayer
  weak var viewer: VideoInlay?
  private var controller: AVPictureInPictureController?
  private var observers: [NSKeyValueObservation] = []
  /// Asked for before the OS was ready for it.
  private var isWanted = false

  init(_ player: PlayerInlay) {
    self.player = player
    layer = AVPlayerLayer(player: player.av)
    super.init()
    observers = [
      layer.observe(\.isReadyForDisplay, options: .initial) { [weak self] _, _ in
        DispatchQueue.main.async { self?.refresh() }
      }
    ]
  }

  var isOutside: Bool { player.outside === self }

  func refresh() {
    if layer.isReadyForDisplay { viewer?.drawn() }
    if isWanted, let controller, controller.isPictureInPicturePossible {
      isWanted = false
      controller.startPictureInPicture()
    }
  }

  /// Takes nothing but a property while out of sight; the player plays on.
  func rest(_ rests: Bool) {
    guard !isOutside else { return }
    let shown = rests ? nil : player.av
    if layer.player !== shown { layer.player = shown }
  }

  func setAutomatic(_ automatic: Bool) {
    // macOS has no such thing.
    #if canImport(UIKit)
    if automatic { makeController() }
    controller?.canStartPictureInPictureAutomaticallyFromInline = automatic
    #endif
  }

  private func makeController() {
    guard controller == nil, let made = AVPictureInPictureController(playerLayer: layer) else { return }
    made.delegate = self
    controller = made
    observers.append(
      made.observe(\.isPictureInPicturePossible) { [weak self] _, _ in
        DispatchQueue.main.async { self?.refresh() }
      })
  }

  func enter() {
    guard AVPictureInPictureController.isPictureInPictureSupported() else { return }
    makeController()
    isWanted = true
    refresh()
  }

  func exit() {
    isWanted = false
    controller?.stopPictureInPicture()
  }

  func pictureInPictureControllerWillStartPictureInPicture(_ controller: AVPictureInPictureController) {
    // Before the app is in the background, where a player that shows nowhere is paused.
    player.outside = self
    viewer?.emitPictureInPicture(true)
  }

  func pictureInPictureController(
    _ controller: AVPictureInPictureController, failedToStartPictureInPictureWithError error: Error
  ) {
    comeBack()
  }

  func pictureInPictureControllerDidStopPictureInPicture(_ controller: AVPictureInPictureController) { comeBack() }

  private func comeBack() {
    if isOutside { player.outside = nil }
    viewer?.emitPictureInPicture(false)
  }

  func pictureInPictureController(
    _ controller: AVPictureInPictureController,
    restoreUserInterfaceForPictureInPictureStopWithCompletionHandler completionHandler: @escaping (Bool) -> Void
  ) {
    completionHandler(viewer != nil)
  }
}

final class VideoInlay: VideoInlayBase {
  private let place = LayerView()
  private var picture: Picture?

  override var view: PlatformView { place }

  override func setPlayer(_ player: PlayerInlay?) {
    guard player !== picture?.player else { return }
    leave()
    guard let player else { return }
    if let outside = player.outside as? Picture, outside.viewer == nil {
      picture = outside
      emitPictureInPicture(true)
    } else {
      picture = Picture(player)
    }
    picture?.viewer = self
    place.shown = picture?.layer
    picture?.refresh()
  }

  override func done() {
    picture?.layer.videoGravity = props.fit.gravity
    picture?.setAutomatic(props.autoPictureInPicture)
  }

  override func enterPictureInPicture() { picture?.enter() }
  override func exitPictureInPicture() { picture?.exit() }

  override func sight(_ sight: Sight) { picture?.rest(sight == .far) }

  private func leave() {
    if picture?.isOutside == true { emitPictureInPicture(false) }
    place.shown = nil
    picture?.viewer = nil
    picture = nil
  }

  override func renew() {
    super.renew()
    leave()
    // The next inlay's changes say nothing of a player that stays the same.
    setPlayer(props.player)
    done()
  }

  override func disconnect() {
    super.disconnect()
    leave()
  }
}
