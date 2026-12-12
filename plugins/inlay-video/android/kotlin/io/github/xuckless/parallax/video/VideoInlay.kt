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
    // The element's own background shows around the picture, and its poster until there is one.
    setShutterBackgroundColor(Color.TRANSPARENT)
    setKeepContentOnPlayerReset(true)
}

/** A player's picture, and what starts picture in picture from it. */
@OptIn(UnstableApi::class)
class VideoInlay(context: Context) : VideoInlayBase(context), Screen {
    override val picture = picture(context)
    override val view get() = picture

    private val pictureInPicture = PictureInPicture.of(context as Activity)

    internal var shown: PlayerInlay? = null
        private set

    init {
        pictureInPicture.add(this)
        picture.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> pictureInPicture.update() }
    }

    override fun setPlayer(player: PlayerInlay?) {
        shown?.detach(this)
        shown = player
        player?.attach(this)
        changed()
    }

    override fun firstFrame() = drawn()

    override fun failed(why: String) = broke(why)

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

    /** The next inlay's changes say nothing of a player that stays the same. */
    override fun renew() = setPlayer(props.player)

    override fun disconnect() {
        setPlayer(null)
        pictureInPicture.remove(this)
    }
}
