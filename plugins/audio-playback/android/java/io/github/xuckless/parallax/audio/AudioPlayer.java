// One long sound on Media3's ExoPlayer. Built with the application's context, so it outlives an Activity. What keeps the
// process alive in the background is parallax-media-keys' service, not this class.
// The pause when the app leaves the screen and the restart behind a live window are ported, through plugins/inlay-video's
// VideoPlayerInlay.kt, from expo/expo packages/expo-video/android/src/main/java/expo/modules/video/player/VideoPlayer.kt
// @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2023-present 650 Industries. MIT, see third_party/expo/LICENSE.
package io.github.xuckless.parallax.audio;

import android.content.Context;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import androidx.annotation.OptIn;
import androidx.lifecycle.DefaultLifecycleObserver;
import androidx.lifecycle.LifecycleOwner;
import androidx.lifecycle.ProcessLifecycleOwner;
import androidx.media3.common.AudioAttributes;
import androidx.media3.common.C;
import androidx.media3.common.MediaItem;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.PlaybackParameters;
import androidx.media3.common.Player;
import androidx.media3.common.util.UnstableApi;
import androidx.media3.datasource.ByteArrayDataSource;
import androidx.media3.datasource.HttpDataSource;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.ProgressiveMediaSource;
import java.io.File;

/** {@code events} is Rust's pointer, given back once by {@link #release}. ExoPlayer is on the main looper. */
@OptIn(markerClass = UnstableApi.class)
public final class AudioPlayer implements Player.Listener, DefaultLifecycleObserver {
    /** As PlayerState's table in android.rs. */
    private static final int LOADING = 0, READY = 1, PLAYING = 2, PAUSED = 3, BUFFERING = 4, ENDED = 5, FAILED = 6;
    /** The events' kinds, as native_event in android.rs reads them. */
    private static final int STATE = 0, DURATION = 1, INTERRUPTION_ENDED = 2, OUTPUT_LOST = 3, ERROR = 4;

    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    private long events;
    /** Null once released. */
    private ExoPlayer player;
    private volatile int state = LOADING;
    private volatile long duration = -1;
    /** For a caller off the main thread. */
    private volatile long position;
    /** Another app holds the sound for a moment. */
    private boolean interrupted;

    /** {@code location} is a path or a URL; null when {@code bytes} hold the sound. */
    public AudioPlayer(Context context, long events, String location, byte[] bytes, boolean playInBackground, boolean mixWithOthers) {
        this.events = events;
        run(() -> {
            AudioAttributes attributes = new AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).build();
            player = new ExoPlayer.Builder(context)
                    .setLooper(Looper.getMainLooper())
                    .setAudioAttributes(attributes, !mixWithOthers)
                    .setHandleAudioBecomingNoisy(true)
                    .setWakeMode(playInBackground ? C.WAKE_MODE_NETWORK : C.WAKE_MODE_NONE)
                    .build();
            player.addListener(this);
            if (!playInBackground) ProcessLifecycleOwner.get().getLifecycle().addObserver(this);
            if (bytes != null) {
                player.setMediaSource(new ProgressiveMediaSource.Factory(() -> new ByteArrayDataSource(bytes))
                        .createMediaSource(MediaItem.fromUri(Uri.EMPTY)));
            } else {
                Uri uri = location.startsWith("/") ? Uri.fromFile(new File(location)) : Uri.parse(location);
                player.setMediaItem(MediaItem.fromUri(uri));
            }
            player.prepare();
        });
    }

    private static void run(Runnable command) {
        if (Looper.myLooper() == Looper.getMainLooper()) command.run();
        else MAIN.post(command);
    }

    /** A command for a player that may be gone. */
    private void command(Runnable command) {
        run(() -> {
            if (player != null) command.run();
        });
    }

    public void play() {
        command(() -> {
            if (player.getPlaybackState() == Player.STATE_ENDED) player.seekTo(0);
            player.play();
        });
    }

    public void pause() {
        command(() -> player.pause());
    }

    public void stop() {
        command(() -> {
            player.pause();
            player.seekTo(0);
        });
    }

    public void seek(long to) {
        command(() -> player.seekTo(to));
    }

    public void setVolume(float volume) {
        command(() -> player.setVolume(volume));
    }

    /** The pitch stays: PlaybackParameters' is 1 unless told. */
    public void setSpeed(float speed) {
        command(() -> player.setPlaybackParameters(new PlaybackParameters(speed)));
    }

    public void setLooping(boolean looping) {
        command(() -> player.setRepeatMode(looping ? Player.REPEAT_MODE_ONE : Player.REPEAT_MODE_OFF));
    }

    public long position() {
        if (Looper.myLooper() == Looper.getMainLooper() && player != null) position = player.getCurrentPosition();
        return position;
    }

    /** In milliseconds; -1 while unknown, and for a live stream. */
    public long duration() {
        return duration;
    }

    public int state() {
        return state;
    }

    public void release() {
        run(() -> {
            if (player == null) return;
            ProcessLifecycleOwner.get().getLifecycle().removeObserver(this);
            player.release();
            player = null;
            nativeClosed(events);
        });
    }

    // The app left the screen. It does not start again by itself.
    @Override
    public void onStop(LifecycleOwner owner) {
        player.pause();
    }

    @Override
    public void onEvents(Player unused, Player.Events what) {
        tell();
    }

    private void tell() {
        position = player.getCurrentPosition();
        long length = player.getDuration();
        if (length != C.TIME_UNSET && !player.isCurrentMediaItemLive() && length != duration) {
            duration = length;
            nativeEvent(events, DURATION, length, null, null);
        }
        int now = now();
        if (now != state) {
            state = now;
            nativeEvent(events, STATE, now, null, null);
        }
    }

    private int now() {
        if (player.getPlayerError() != null) return FAILED;
        switch (player.getPlaybackState()) {
            case Player.STATE_IDLE:
                return LOADING;
            case Player.STATE_BUFFERING:
                if (state == LOADING) return LOADING;
                if (player.getPlayWhenReady()) return BUFFERING;
                break;
            case Player.STATE_ENDED:
                return ENDED;
            default:
                if (player.isPlaying()) return PLAYING;
        }
        return !player.getPlayWhenReady() && player.getCurrentPosition() == 0 ? READY : PAUSED;
    }

    @Override
    public void onPlaybackStateChanged(int playback) {
        // Else a seek after the end would start it again.
        if (playback == Player.STATE_ENDED) player.pause();
    }

    @Override
    public void onPlayWhenReadyChanged(boolean playWhenReady, int reason) {
        // The state first, as on iPhone.
        if (reason == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_BECOMING_NOISY) {
            tell();
            nativeEvent(events, OUTPUT_LOST, 0, null, null);
        } else if (reason == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_FOCUS_LOSS) {
            interrupted = false;
            tell();
            nativeEvent(events, INTERRUPTION_ENDED, 0, null, null);
        }
    }

    // A short loss of focus: ExoPlayer goes on by itself when it comes back.
    @Override
    public void onPlaybackSuppressionReasonChanged(int reason) {
        if (reason == Player.PLAYBACK_SUPPRESSION_REASON_TRANSIENT_AUDIO_FOCUS_LOSS) {
            interrupted = true;
        } else if (interrupted) {
            interrupted = false;
            tell();
            // Else the app paused meanwhile, or the focus went for good.
            if (player.getPlayWhenReady()) nativeEvent(events, INTERRUPTION_ENDED, 1, null, null);
        }
    }

    @Override
    public void onPlayerError(PlaybackException error) {
        // The stream moved past where this player was: go to where it is now.
        if (error.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) {
            player.seekToDefaultPosition();
            player.prepare();
            return;
        }
        Throwable cause = error.getCause();
        String words = error.getErrorCodeName() + ": " + (cause != null ? cause.getMessage() : error.getMessage());
        nativeEvent(events, ERROR, 0, name(error), words);
    }

    /** An Error's name (android.rs). */
    private static String name(PlaybackException error) {
        Throwable cause = error.getCause();
        if (cause instanceof HttpDataSource.InvalidResponseCodeException
                && ((HttpDataSource.InvalidResponseCodeException) cause).responseCode == 404) {
            return "NotFound";
        }
        if (error.errorCode == PlaybackException.ERROR_CODE_IO_FILE_NOT_FOUND) return "NotFound";
        // Media3 numbers its codes by the thousand: 2 reading, 3 parsing, 4 decoding, 5 the sound output.
        switch (error.errorCode / 1000) {
            case 2:
                return "Network";
            case 3:
            case 4:
                return "UnknownFormat";
            case 5:
                return "NoOutput";
            default:
                return "Os";
        }
    }

    private static native void nativeEvent(long events, int kind, long value, String error, String words);

    private static native void nativeClosed(long events);
}
