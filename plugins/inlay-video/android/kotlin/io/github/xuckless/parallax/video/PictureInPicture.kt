// The Activity's one picture-in-picture window, and the videos that may have it: docs/inlay-media-android.md.
//
// Ported from expo/expo packages/expo-video/android/src/main/java/expo/modules/video/{managers/PictureInPictureManager,
// utils/PictureInPictureUtils,utils/PictureInPictureHelperFragment}.kt @ 0252412. Copyright (c) 2015-present 650
// Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE.
// The framework's Fragment is deprecated for AndroidX's, which needs an AndroidX Activity.
@file:Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")

package io.github.xuckless.parallax.video

import android.app.Activity
import android.app.Fragment
import android.app.PictureInPictureParams
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.util.Rational
import android.view.View
import android.view.ViewGroup
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.PlayerView

private const val TAG_IN_ACTIVITY = "parallax-picture-in-picture"

// AspectRatio for the activity in picture-in-picture, must be between 2.39:1 and 1:2.39 (inclusive).
// https://developer.android.com/reference/android/app/PictureInPictureParams.Builder#setAspectRatio(android.util.Rational)
private val WIDEST = Rational(239, 100)
private val TALLEST = Rational(100, 239)

/**
 * Android shrinks the whole Activity into the window, so going in hides everything in it but a picture of its own.
 * Headless, for the one thing an Activity tells a Fragment and no other listener: that it went in or came out.
 */
@OptIn(UnstableApi::class)
class PictureInPicture : Fragment() {
    /** In the window: the video it is of, the player it had then, and what was visible in the Activity before. */
    private class Window(
        val video: VideoViewInlay,
        val player: VideoPlayerInlay,
        val screen: Screen,
        val hidden: Map<View, Int>,
    )

    private val videos = ArrayList<VideoViewInlay>()

    /** Asked for by the app, until the Activity is in. */
    private var asked: VideoViewInlay? = null
    private var window: Window? = null

    /** What the Activity was last told, which is a call into the system each time. */
    private var told: Pair<Boolean, Rational?>? = null

    private val supported: Boolean by lazy {
        activity.packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        // One Android made again with its Activity: the videos make their own.
        if (state != null) fragmentManager.beginTransaction().remove(this).commitAllowingStateLoss()
    }

    internal fun add(video: VideoViewInlay) {
        videos += video
    }

    internal fun remove(video: VideoViewInlay) {
        videos -= video
        if (asked === video) asked = null
        if (window?.video === video) leave()
        update()
    }

    /** The video that goes in by itself: one the person is watching. */
    private fun candidate(): VideoViewInlay? =
        videos.lastOrNull { it.props.autoPictureInPicture && it.shown?.player?.isPlaying == true }

    /** After anything [params] reads has changed. */
    internal fun update() {
        val activity = activity ?: return
        if (!supported || window != null) return
        val video = candidate()
        val now = (video != null) to video?.let(::shape)
        // Nothing to take back from an Activity that was never told: it need not support it.
        if (now == told || (told == null && video == null)) return
        told = now
        guard { activity.setPictureInPictureParams(params(video)) }
    }

    private fun params(video: VideoViewInlay?): PictureInPictureParams {
        val params = PictureInPictureParams.Builder()
        video?.let {
            params.setAspectRatio(shape(it))
            params.setSourceRectHint(place(it.picture))
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            // Some stock OEM firmwares report SDK_INT >= 31 and FEATURE_PICTURE_IN_PICTURE while shipping a
            // framework.jar that does not contain PictureInPictureParams.Builder.setAutoEnterEnabled, so the API level
            // check above is not a sufficient capability signal. Auto-enter PiP is the only functionality lost by
            // skipping the call.
            try {
                params.setAutoEnterEnabled(video != null && video === candidate())
            } catch (error: NoSuchMethodError) {
                Log.w(TAG, "setAutoEnterEnabled is missing on this device, skipping auto-enter PiP setup", error)
            }
        }
        return params.build()
    }

    /** The picture's shape: the video's own where all of it shows, else its element's. */
    private fun shape(video: VideoViewInlay): Rational? {
        val size = video.shown?.player?.videoSize
        val ratio = if (video.props.fit == VideoFit.Contain && size != null && size.height > 0) {
            Rational((size.width * size.pixelWidthHeightRatio).toInt(), size.height)
        } else {
            Rational(video.picture.width, video.picture.height)
        }
        // If the aspect ratio exceeds the limits, the app will crash
        return ratio.takeIf { it.toFloat() > 0 && it.isFinite }?.coerceIn(TALLEST, WIDEST)
    }

    private fun place(picture: PlayerView): Rect {
        val hint = Rect()
        picture.getGlobalVisibleRect(hint)
        // getGlobalVisibleRect doesn't take into account the offset for the notch, we use the screen location of the
        // view to calculate the rectHint. We only apply this correction on the y axis: if the home screen doesn't
        // support landscape and the video screen does, we have to ignore the offset for the notch on the x axis.
        val location = IntArray(2)
        picture.getLocationOnScreen(location)
        hint.offsetTo(hint.left, location[1])
        return hint
    }

    /** We can't check if AndroidManifest.xml is configured properly. */
    private fun guard(call: () -> Unit) =
        try {
            call()
        } catch (error: IllegalStateException) {
            Log.e(TAG, "this Activity's manifest entry lacks android:supportsPictureInPicture=\"true\"", error)
        }

    internal fun enter(video: VideoViewInlay) {
        val activity = activity ?: return
        if (!supported || window != null) return
        asked = video
        told = (video === candidate()) to shape(video)
        guard { if (!activity.enterPictureInPictureMode(params(video))) asked = null }
    }

    /** Android has no way out but the Activity itself coming to the front. */
    internal fun exit(video: VideoViewInlay) {
        if (window?.video !== video) return
        startActivity(Intent(activity, activity.javaClass).addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT))
    }

    /** Before Android 12 nothing enters by itself; the system lets a pausing Activity in when the person left it. */
    override fun onPause() {
        super.onPause()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S || !supported || asked != null) return
        candidate()?.let(::enter)
    }

    override fun onPictureInPictureModeChanged(inside: Boolean, configuration: android.content.res.Configuration?) {
        if (inside) go() else leave()
    }

    /**
     * For an optimal picture in picture experience, it's best to only have one view. This method hides all children of
     * the root view and makes the player the only visible child of the rootView.
     */
    private fun go() {
        val video = asked ?: candidate() ?: return
        asked = null
        val player = video.shown ?: return
        val root = activity.findViewById<ViewGroup>(android.R.id.content)
        val hidden = (0 until root.childCount).map(root::getChildAt).associateWith(View::getVisibility)
        // Its GPUI surface goes as it does in the background, and comes back with the Activity.
        hidden.keys.forEach { it.visibility = View.GONE }
        val screen = object : Screen {
            override val picture = picture(activity)
        }
        root.addView(
            screen.picture,
            ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT),
        )
        player.attach(screen)
        window = Window(video, player, screen, hidden)
        video.sendPictureInPictureChangedEvent(true)
    }

    private fun leave() {
        val window = this.window ?: return
        this.window = null
        window.player.detach(window.screen)
        (window.screen.picture.parent as? ViewGroup)?.removeView(window.screen.picture)
        window.hidden.forEach { (view, visibility) -> view.visibility = visibility }
        window.video.sendPictureInPictureChangedEvent(false)
        update()
    }

    companion object {
        /** The Activity's, made by its first video. */
        internal fun of(activity: Activity): PictureInPicture {
            val fragments = activity.fragmentManager
            (fragments.findFragmentByTag(TAG_IN_ACTIVITY) as? PictureInPicture)?.let { return it }
            val made = PictureInPicture()
            fragments.beginTransaction().add(made, TAG_IN_ACTIVITY).commitAllowingStateLoss()
            fragments.executePendingTransactions()
            return made
        }
    }
}
