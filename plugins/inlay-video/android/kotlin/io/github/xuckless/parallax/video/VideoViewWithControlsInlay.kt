// Ported from expo/expo packages/expo-video/android/src/main/java/expo/modules/video/{VideoView,FullscreenPlayerActivity,
// PlayerViewExtension}.kt @ 0252412. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see
// third_party/expo/LICENSE.
package io.github.xuckless.parallax.video

import android.app.Dialog
import android.content.Context
import android.graphics.Color
import android.os.Build
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.PlayerView
import io.github.xuckless.parallax.inlay.ScreenProximity

/** Media3's own controls: captions and settings where the source has them, Cast, full screen. */
@OptIn(UnstableApi::class)
private fun controls(context: Context) = PlayerView(context).apply {
    setShowSubtitleButton(true)
    setShowPreviousButton(false)
    setShowNextButton(false)
    setKeepContentOnPlayerReset(true)
}

@OptIn(UnstableApi::class)
class VideoViewWithControlsInlay(context: Context) : VideoViewWithControlsInlayBase(context), Screen {
    override val picture = controls(context)
    override val view get() = picture

    // Media3's settings and captions menus are popups.
    override val staysInActivityWindow: Boolean get() = true

    private var shown: VideoPlayerInlay? = null

    /** The whole screen this view opened last, which must not outlive the Activity. */
    private var opened: FullScreen? = null

    init {
        // The placeholder shows through until there is a picture.
        picture.setShutterBackgroundColor(Color.TRANSPARENT)
        picture.setFullscreenButtonClickListener { open ->
            val player = shown
            if (open && player != null) opened = FullScreen(player).also(Dialog::show) else mine()?.dismiss()
        }
    }

    /** The player's whole screen, where this inlay is the one that hears of it. */
    private fun mine() = shown?.fullScreen?.takeIf { it.inlay === this }

    override fun setPlayer(player: VideoPlayerInlay?) {
        mine()?.dismiss()
        shown?.detach(this)
        shown = player
        val castable = player?.castable() == true
        picture.setMediaRouteButtonViewProvider(if (castable) CastButtons else null)
        player?.attach(this)
        player?.fullScreen?.takeIf { it.inlay == null }?.comeTo(this)
        changed()
    }

    override fun setFit(fit: VideoFit) {
        picture.resizeMode = RESIZE_MODES.getValue(fit)
    }

    override fun firstFrame() = firstFrameDrawn()

    override fun changed() {
        picture.keepScreenOn = shown?.player?.isPlaying == true
    }

    /**
     * The whole screen, in a window of its own: GPUI's surface is above everything in the Activity's. It takes the
     * picture as one more screen of the player, and the inlay has it back when this goes. It is the player's: the next
     * inlay of it hears of this one when the one that opened it went out of sight.
     */
    internal inner class FullScreen(private val player: VideoPlayerInlay) :
        Dialog(context, android.R.style.Theme_Black_NoTitleBar_Fullscreen), Screen {
        override val picture = controls(context).also {
            it.setFullscreenButtonClickListener { dismiss() }
            it.setFullscreenButtonState(true)
            it.keepScreenOn = true
        }

        /** Who hears that it closes; null while no inlay of the player has a view. */
        var inlay: VideoViewWithControlsInlay? = this@VideoViewWithControlsInlay

        init {
            setContentView(picture)
            hideStatusBar()
            player.attach(this)
            player.fullScreen = this
            sendFullScreenChangedEvent(true)
            setOnDismissListener {
                player.detach(this)
                inlay?.let(::closed)
            }
        }

        /** To an inlay that has just got the picture: back here while this is open, else news that it closed. */
        fun comeTo(next: VideoViewWithControlsInlay) {
            if (!isShowing) return closed(next)
            inlay = next
            player.detach(this)
            player.attach(this)
        }

        private fun closed(inlay: VideoViewWithControlsInlay) {
            player.fullScreen = null
            inlay.picture.setFullscreenButtonState(false)
            inlay.sendFullScreenChangedEvent(false)
        }

        override fun gone() = dismiss()

        private fun hideStatusBar() {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                window?.insetsController?.apply {
                    systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    hide(WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars())
                }
            } else {
                @Suppress("DEPRECATION")
                picture.systemUiVisibility = View.SYSTEM_UI_FLAG_LOW_PROFILE or
                    View.SYSTEM_UI_FLAG_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
                    View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
            }
        }
    }

    /**
     * Out of sight is back in the pool: an earlier view of the player has the picture again. The next inlay sends its
     * own. The whole screen stays: a turned phone can put the inlay under it out of sight.
     */
    override fun screenProximityChanged(proximity: ScreenProximity) {
        if (proximity != ScreenProximity.Far) return
        mine()?.inlay = null
        picture.setFullscreenButtonState(false)
        shown?.detach(this)
        shown = null
        changed()
    }

    override fun willBeDestroyed() {
        setPlayer(null)
        opened?.dismiss()
    }
}
