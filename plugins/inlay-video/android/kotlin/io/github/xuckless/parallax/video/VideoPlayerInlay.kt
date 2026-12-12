// A player that outlives its views, the Activity and, where the app asks, the app's time on screen:
// docs/inlay-media-android.md.
//
// Ported from expo/expo packages/expo-video/android/src/main/java/expo/modules/video/{player/VideoPlayer,
// records/VideoSource,records/DRMOptions,utils/DataSourceUtils,managers/VideoManager,managers/AudioFocusManager}.kt
// @ 0252412. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE.
package io.github.xuckless.parallax.video

import android.Manifest
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.annotation.OptIn
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import androidx.media3.cast.CastPlayer
import androidx.media3.cast.DefaultMediaItemConverter
import androidx.media3.cast.MediaItemConverter
import androidx.media3.cast.RemoteCastPlayer
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.DeviceInfo
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.common.util.Util
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.MediaSession
import androidx.media3.ui.PlayerView
import com.google.android.gms.cast.MediaQueueItem
import java.io.File
import java.util.UUID

internal const val TAG = "ParallaxVideo"

/** What Media3 knows a DRM scheme by. FairPlay, Apple's, has no row. */
private val SCHEMES: Map<DrmScheme, UUID> = mapOf(
    DrmScheme.Widevine to C.WIDEVINE_UUID,
    DrmScheme.PlayReady to C.PLAYREADY_UUID,
)

/** What an app must declare for sound in the background → the Android version that began to ask. */
private val BACKGROUND_PERMISSIONS: Map<String, Int> = mapOf(
    Manifest.permission.WAKE_LOCK to 1,
    Manifest.permission.FOREGROUND_SERVICE to Build.VERSION_CODES.P,
    "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" to Build.VERSION_CODES.UPSIDE_DOWN_CAKE,
)

/** Somewhere a player's picture can show: an inlay, the whole screen, picture in picture. */
internal interface Screen {
    val picture: PlayerView

    /** The first frame since it got the picture. */
    fun firstFrame() {}

    /** It started, stopped or took another shape. */
    fun changed() {}

    /** The player went. */
    fun gone() {}
}

@OptIn(UnstableApi::class)
class VideoPlayerInlay(context: Context) : VideoPlayerInlayBase(context) {
    /** ExoPlayer asks it for each new item's source. */
    private val sources = DefaultMediaSourceFactory(context)

    private val exo = ExoPlayer.Builder(
        context,
        DefaultRenderersFactory(context).forceEnableMediaCodecAsynchronousQueueing().setEnableDecoderFallback(true),
    )
        .setMediaSourceFactory(sources)
        .setHandleAudioBecomingNoisy(true)
        .build()

    /** `exo`, or once its controls are shown, `exo` and the Cast receiver the person sends it to. */
    internal var player: Player = exo
        private set

    private val session = MediaSession.Builder(context, player).setId("parallax-${UUID.randomUUID()}").build()

    /** The last one made has the picture: the OS gives a player one surface. */
    private val screens = ArrayList<Screen>()

    private var status: PlaybackStatus? = null
    private var loads = false

    /** Paused only because the app left the screen: the app's `playing` still stands. */
    private var held = false

    private val main = Handler(Looper.getMainLooper())

    private val listener = object : Player.Listener {
        override fun onPlaybackStateChanged(state: Int) {
            when (state) {
                Player.STATE_READY -> report(PlaybackStatus.Ready)
                Player.STATE_ENDED -> {
                    report(PlaybackStatus.Ended)
                    stopped()
                }
                Player.STATE_BUFFERING ->
                    if (status != PlaybackStatus.Loading) report(PlaybackStatus.Buffering)
                // After an error, which says so itself, and before a source.
                Player.STATE_IDLE -> {}
            }
        }

        /** Headphones, the lock screen, another app's sound, the player's own controls. */
        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (!held && playWhenReady != props.playing) sendPlayingChangedBySystemEvent(playWhenReady)
        }

        override fun onIsPlayingChanged(playing: Boolean) {
            tell()
            screens.forEach(Screen::changed)
        }

        override fun onPositionDiscontinuity(
            old: Player.PositionInfo,
            new: Player.PositionInfo,
            reason: Int,
        ) = tell()

        override fun onVideoSizeChanged(size: androidx.media3.common.VideoSize) {
            if (size.width == 0 || size.height == 0) return
            sendVideoSizeChangedEvent(VideoSize(size.width * size.pixelWidthHeightRatio.toDouble(), size.height.toDouble()))
            screens.forEach(Screen::changed)
        }

        override fun onRenderedFirstFrame() {
            screens.lastOrNull()?.firstFrame()
        }

        override fun onPlayerError(error: PlaybackException) {
            // The stream moved past where this player was: go to where it is now.
            if (error.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) {
                player.seekToDefaultPosition()
                player.prepare()
                return
            }
            sendPlaybackFailedEvent("${error.errorCodeName}: ${error.cause?.message ?: error.message}")
            stopped()
        }
    }

    /** The whole app's, so an Activity made again for a rotation doesn't stop the sound. */
    private val app = object : DefaultLifecycleObserver {
        override fun onStop(owner: LifecycleOwner) {
            if (background != null || !player.playWhenReady) return
            // A Cast device plays on without the app on screen.
            if (player.deviceInfo.playbackType == DeviceInfo.PLAYBACK_TYPE_REMOTE) return
            held = true
            player.pause()
        }

        override fun onStart(owner: LifecycleOwner) {
            if (!held) return
            held = false
            setPlaying(props.playing)
        }
    }

    init {
        player.addListener(listener)
        ProcessLifecycleOwner.get().lifecycle.addObserver(app)
    }

    // Props.

    override fun setMediaAddress(mediaAddress: String) {
        loads = true
    }

    override fun setHttpHeaders(httpHeaders: List<HttpHeader>) {
        loads = true
    }

    override fun setDrm(drm: DrmConfiguration?) {
        loads = true
    }

    override fun setPlaying(playing: Boolean) {
        if (playing && player.mediaItemCount > 0) {
            when (player.playbackState) {
                // After an error, where it stood.
                Player.STATE_IDLE -> player.prepare()
                Player.STATE_ENDED -> player.seekToDefaultPosition()
                else -> {}
            }
        }
        if (!held) player.playWhenReady = playing
    }

    override fun setMuted(muted: Boolean) = setVolume(props.volume)

    /** A silent player leaves the sound of other apps alone. */
    override fun setVolume(volume: Double) {
        val heard = if (props.muted) 0f else volume.toFloat().coerceIn(0f, 1f)
        exo.setAudioAttributes(AUDIO, heard > 0f)
        player.volume = heard
    }

    override fun setPlaybackRate(playbackRate: Double) {
        player.playbackParameters = PlaybackParameters(playbackRate.toFloat().coerceIn(0.1f, 8f))
    }

    override fun setLooping(looping: Boolean) {
        player.repeatMode = if (looping) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
    }

    override fun setNowPlayingTitle(nowPlayingTitle: String) = describe()

    override fun setNowPlayingArtist(nowPlayingArtist: String) = describe()

    private fun metadata() =
        MediaMetadata.Builder().setTitle(props.nowPlayingTitle).setArtist(props.nowPlayingArtist).build()

    /** In place: the source plays on. A source that changes too brings its own. */
    private fun describe() {
        val item = player.currentMediaItem ?: return
        val metadata = metadata()
        if (!loads && item.mediaMetadata != metadata) {
            player.replaceMediaItem(player.currentMediaItemIndex, item.buildUpon().setMediaMetadata(metadata).build())
        }
    }

    override fun setSecondsBetweenTimeUpdates(secondsBetweenTimeUpdates: Double) = tell()

    override fun propsChanged() {
        if (loads) load()
        loads = false
    }

    private fun load() {
        player.stop()
        player.clearMediaItems()
        status = null
        if (props.mediaAddress.isEmpty()) return
        val address = Uri.parse(props.mediaAddress)
        val uri = if (address.scheme == null) Uri.fromFile(File(props.mediaAddress)) else address
        val item = MediaItem.Builder().setUri(uri).setMediaMetadata(metadata())
        props.drm?.let { drm ->
            val scheme = SCHEMES[drm.scheme] ?: return sendPlaybackFailedEvent("Android has no ${drm.scheme}")
            item.setDrmConfiguration(
                MediaItem.DrmConfiguration.Builder(scheme)
                    .setLicenseUri(drm.licenseUrl)
                    .setLicenseRequestHeaders(drm.licenseRequestHeaders.associate { it.name to it.value })
                    .setMultiSession(true)
                    .build(),
            )
        }
        val http = DefaultHttpDataSource.Factory()
            .setAllowCrossProtocolRedirects(true)
            .setDefaultRequestProperties(props.httpHeaders.associate { it.name to it.value })
        props.httpHeaders.find { it.name.equals("User-Agent", ignoreCase = true) }?.let { http.setUserAgent(it.value) }
        sources.setDataSourceFactory(DefaultDataSource.Factory(context, http))
        report(PlaybackStatus.Loading)
        player.setMediaItem(item.build())
        player.prepare()
    }

    // Commands.

    override fun seekToSeconds(value: Double) = player.seekTo((value * 1000).toLong())

    // Events.

    private fun report(status: PlaybackStatus) {
        if (status == this.status) return
        this.status = status
        sendPlaybackStatusChangedEvent(status)
    }

    /** It ended or failed. The app hears that it no longer plays, so that its `playing` starts it again. */
    private fun stopped() {
        player.playWhenReady = false
    }

    /** Where it is, now and at every `timeEvery` until it stops. */
    private fun tell() {
        main.removeCallbacksAndMessages(null)
        if (props.secondsBetweenTimeUpdates <= 0 || player.mediaItemCount == 0) return
        val duration = if (player.isCurrentMediaItemLive) 0L else player.duration.coerceAtLeast(0)
        sendPlaybackTimeUpdatedEvent(
            PlaybackTime(player.currentPosition / 1000.0, duration / 1000.0, player.bufferedPosition / 1000.0),
        )
        if (player.isPlaying) main.postDelayed(::tell, (props.secondsBetweenTimeUpdates * 1000).toLong())
    }

    // Views.

    /**
     * The whole screen a [VideoViewWithControlsInlay] opened on it, until an inlay of this player has heard it close: the
     * view that opened it may be another inlay's by then.
     */
    internal var fullScreen: VideoViewWithControlsInlay.FullScreen? = null

    internal fun attach(screen: Screen) {
        // A pooled view's last one.
        if (exo.isReleased) return
        val last = screens.lastOrNull()
        screens += screen
        PlayerView.switchTargetView(player, last?.picture, screen.picture)
    }

    internal fun detach(screen: Screen) {
        val shown = screens.lastOrNull() === screen
        screens -= screen
        if (shown) PlayerView.switchTargetView(player, screen.picture, screens.lastOrNull()?.picture)
    }

    /**
     * Lets the person send it to a Cast device. Asked for by the controls alone: every player that has this answers a
     * Cast session, and a page of silent clips must not. A file on the phone stays on the phone.
     */
    internal fun castable(): Boolean {
        if (player !== exo) return true
        if (!props.mediaAddress.startsWith("http")) return false
        val remote = RemoteCastPlayer.Builder(context).setMediaItemConverter(CastItems()).build()
        player.removeListener(listener)
        player = CastPlayer.Builder(context).setLocalPlayer(exo).setRemotePlayer(remote).build()
        player.addListener(listener)
        session.player = player
        screens.lastOrNull()?.picture?.player = player
        return true
    }

    // The background.

    /** The service that keeps the app alive while this plays. Media3 runs it and its notification off the session. */
    private inner class Background : ServiceConnection {
        private var service: PlaybackService? = null

        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            service = (binder as PlaybackService.Ours).service.also { it.addSession(session) }
        }

        override fun onServiceDisconnected(name: ComponentName) {
            service = null
        }

        fun end() {
            service?.removeSession(session)
            context.unbindService(this)
        }
    }

    private var background: Background? = null

    override fun setPlaysInBackground(playsInBackground: Boolean) {
        if (playsInBackground == (background != null)) return
        val missing = BACKGROUND_PERMISSIONS.filter { (permission, since) ->
            Build.VERSION.SDK_INT >= since && context.checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED
        }
        if (playsInBackground && missing.isNotEmpty()) {
            Log.e(TAG, "no sound in the background: the app does not declare ${missing.keys}")
            return
        }
        exo.setWakeMode(if (playsInBackground) C.WAKE_MODE_NETWORK else C.WAKE_MODE_NONE)
        background?.end()
        background = if (playsInBackground) Background().also(::bind) else null
    }

    private fun bind(connection: Background) {
        // What the app may do while it is in use, the service may.
        val capable = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) Context.BIND_INCLUDE_CAPABILITIES else 0
        context.bindService(Intent(context, PlaybackService::class.java), connection, Context.BIND_AUTO_CREATE or capable)
    }

    override fun willBeDestroyed() {
        ProcessLifecycleOwner.get().lifecycle.removeObserver(app)
        background?.end()
        main.removeCallbacksAndMessages(null)
        player.removeListener(listener)
        screens.toList().forEach {
            detach(it)
            it.gone()
        }
        session.release()
        // The Cast player releases the one it wraps.
        player.release()
    }

    private companion object {
        val AUDIO: AudioAttributes =
            AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build()
    }
}

/** Media3's, which refuses an item without a MIME type; ExoPlayer looks for itself, a Cast receiver cannot. */
@OptIn(UnstableApi::class)
private class CastItems : MediaItemConverter {
    private val media3 = DefaultMediaItemConverter()

    override fun toMediaQueueItem(item: MediaItem): MediaQueueItem {
        val uri = item.localConfiguration?.uri ?: Uri.EMPTY
        val type = Util.getAdaptiveMimeTypeForContentType(Util.inferContentType(uri))
            ?: MimeTypeMap.getSingleton().getMimeTypeFromExtension(MimeTypeMap.getFileExtensionFromUrl(uri.toString()))
            ?: MimeTypes.VIDEO_MP4
        return media3.toMediaQueueItem(item.buildUpon().setMimeType(type).build())
    }

    override fun toMediaItem(item: MediaQueueItem): MediaItem = media3.toMediaItem(item)
}
