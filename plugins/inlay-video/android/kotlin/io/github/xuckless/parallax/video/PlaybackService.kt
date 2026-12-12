// Ported from expo/expo packages/expo-video/android/src/main/java/expo/modules/video/playbackService/
// {ExpoVideoPlaybackService,PlaybackServiceConnection}.kt @ 0252412. Copyright (c) 2015-present 650 Industries, Inc.
// (aka Expo). MIT, see third_party/expo/LICENSE.
package io.github.xuckless.parallax.video

import android.content.Intent
import android.os.Binder
import android.os.IBinder
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService

/** Keeps the process and its notification up while a player plays in the background. Players bind it and add theirs. */
@OptIn(UnstableApi::class)
class PlaybackService : MediaSessionService() {
    inner class Ours : Binder() {
        val service get() = this@PlaybackService
    }

    /** Only this app's players: the manifest doesn't export it. */
    override fun onBind(intent: Intent?): IBinder {
        super.onBind(intent)
        return Ours()
    }

    /** Nobody asks by the service: the notification and the lock screen hold the sessions themselves. */
    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = null

    /** Swiped away with the app. */
    override fun onTaskRemoved(rootIntent: Intent?) = pauseAllPlayersAndStopSelf()
}
