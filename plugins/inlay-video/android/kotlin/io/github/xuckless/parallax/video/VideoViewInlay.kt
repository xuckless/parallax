// Ported from expo/expo packages/expo-video/android/src/main/java/expo/modules/video/{VideoView,enums/ContentFit}.kt
// @ 0252412. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE.
package io.github.xuckless.parallax.video

import android.app.Activity
import android.content.Context
import android.graphics.Color
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import io.github.xuckless.parallax.inlay.ScreenProximity

/** How Media3 fits a picture. */
internal val RESIZE_MODES: Map<VideoFit, Int> = mapOf(
    VideoFit.Contain to AspectRatioFrameLayout.RESIZE_MODE_FIT,
    VideoFit.Cover to AspectRatioFrameLayout.RESIZE_MODE_ZOOM,
    VideoFit.Fill to AspectRatioFrameLayout.RESIZE_MODE_FILL,
)

/** A picture with nothing over it: a SurfaceView, so HDR and protected video show. */
@OptIn(UnstableApi::class)
internal fun picture(context: Context) = PlayerView(context).apply {
    useController = false
    // The element's own background shows around the picture, and its placeholder until there is one.
    setShutterBackgroundColor(Color.TRANSPARENT)
    setKeepContentOnPlayerReset(true)
}

/** A player's picture, and what starts picture in picture from it. */
@OptIn(UnstableApi::class)
class VideoViewInlay(context: Context) : VideoViewInlayBase(context), Screen {
    override val picture = picture(context)
    override val view get() = picture

    private val pictureInPicture = PictureInPicture.of(context as Activity)

    internal var shown: VideoPlayerInlay? = null
        private set

    init {
        pictureInPicture.add(this)
        picture.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> pictureInPicture.update() }
    }

    override fun setPlayer(player: VideoPlayerInlay?) {
        shown?.detach(this)
        shown = player
        player?.attach(this)
        changed()
    }

    override fun firstFrame() = firstFrameDrawn()

    override fun changed() {
        picture.keepScreenOn = shown?.player?.isPlaying == true
        pictureInPicture.update()
    }

    override fun setFit(fit: VideoFit) {
        picture.resizeMode = RESIZE_MODES.getValue(fit)
    }

    override fun setAutoPictureInPicture(autoPictureInPicture: Boolean) = pictureInPicture.update()

    override fun enterPictureInPicture() = pictureInPicture.enter(this)

    override fun exitPictureInPicture() = pictureInPicture.exit(this)

    /** Out of sight is back in the pool: an earlier view of the player has the picture again. The next inlay sends its own. */
    override fun screenProximityChanged(proximity: ScreenProximity) {
        if (proximity == ScreenProximity.Far) setPlayer(null)
    }

    override fun willBeDestroyed() {
        setPlayer(null)
        pictureInPicture.remove(this)
    }
}
