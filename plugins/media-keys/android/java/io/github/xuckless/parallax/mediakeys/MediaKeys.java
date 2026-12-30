// Ported from ryanheise/audio_service audio_service/android/src/main/java/com/ryanheise/audioservice/AudioService.java
// @ 19a4bbb (Copyright (c) 2018-2021 Ryan Heise and the project contributors, MIT, third_party/audio_service/LICENSE):
// the media session, its MediaStyle notification, the delete intent, the service that is in the foreground only while
// playing, and art decoded at a small size. Changed: the platform's android.media.session in place of androidx.media
// (no library), buttons reach the service itself instead of a MediaButtonReceiver, and presses go to Rust. Dropped: the
// Flutter plugin, the media browser, the queue, ratings, custom actions, the wake lock, the art cache and content URIs.

package io.github.xuckless.parallax.mediakeys;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.net.URLConnection;

/** The app's one media session. Main thread only; art is read on its own thread and handed back to the main one. */
public final class MediaKeys {
    private MediaKeys() {}

    private static final String TAG = "parallax_media_keys";
    private static final String CHANNEL = "parallax_media_keys";
    private static final String PRESS = "parallax.media_keys.PRESS";
    private static final int NOTIFICATION = 0x706d6b;
    private static final int ART_SIDE = 512;
    private static final int ART_BYTES = 10 * 1024 * 1024;

    // The numbers android.rs sends and reads.
    private static final int STOPPED = 0, PAUSED = 1, PLAYING = 2;
    private static final int PLAY = 0, PAUSE = 1, PLAY_PAUSE = 2, STOP = 3, NEXT = 4, PREVIOUS = 5,
            SEEK_FORWARD = 6, SEEK_BACKWARD = 7, SEEK_TO = 8;

    private static final long ACTIONS = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE
            | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_STOP | PlaybackState.ACTION_SKIP_TO_NEXT
            | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_FAST_FORWARD | PlaybackState.ACTION_REWIND
            | PlaybackState.ACTION_SEEK_TO;

    private static final class Session {
        long id;
        MediaSession media;
        String name;
        String icon;
        String title = "";
        String artist = "";
        String album;
        long duration = -1;
        String cover;
        Bitmap art;
        int state = STOPPED;
    }

    /** Where the service is: out of the foreground, asked to enter it (it must, or Android ends the app), or in it. */
    private enum Front { OUT, ASKED, IN }

    // Android makes the Service itself and hands it intents, so the session and the service it shares are static.
    private static Session current;
    private static Playback service;
    private static Front front = Front.OUT;

    /** A new session replaces the one before it: Android shows one. */
    public static String create(Context app, long id, String tag, String name, String icon) {
        try {
            if (current != null) release(app, current.id);
            Session session = new Session();
            session.id = id;
            session.name = name;
            session.icon = icon;
            session.media = new MediaSession(app, tag);
            session.media.setCallback(new Presses(session), new Handler(Looper.getMainLooper()));
            PendingIntent open = open(app);
            if (open != null) session.media.setSessionActivity(open);
            manager(app).createNotificationChannel(
                    new NotificationChannel(CHANNEL, name, NotificationManager.IMPORTANCE_LOW));
            current = session;
            return null;
        } catch (Exception e) {
            return String.valueOf(e.getMessage());
        }
    }

    public static String nowPlaying(Context app, long id, String title, String artist, String album, long duration,
            String cover) {
        Session session = current;
        if (session == null || session.id != id) return "newer media controls took over";
        try {
            boolean newCover = cover == null ? session.cover != null : !cover.equals(session.cover);
            if (newCover && cover != null && cover.startsWith("https:")
                    && app.checkSelfPermission("android.permission.INTERNET") != PackageManager.PERMISSION_GRANTED) {
                return "an https cover needs android.permission.INTERNET";
            }
            session.title = title;
            session.artist = artist;
            session.album = album;
            session.duration = duration;
            if (newCover) {
                session.cover = cover;
                session.art = null;
                if (cover != null) loadArt(app, session, cover);
            }
            describe(app, session);
            return null;
        } catch (Exception e) {
            return String.valueOf(e.getMessage());
        }
    }

    public static String playback(Context app, long id, int state, long position) {
        Session session = current;
        if (session == null || session.id != id) return "newer media controls took over";
        try {
            session.state = state;
            session.media.setPlaybackState(new PlaybackState.Builder()
                    .setActions(ACTIONS)
                    .setState(
                            state == PLAYING ? PlaybackState.STATE_PLAYING
                                    : state == PAUSED ? PlaybackState.STATE_PAUSED : PlaybackState.STATE_STOPPED,
                            position < 0 ? PlaybackState.PLAYBACK_POSITION_UNKNOWN : position,
                            state == PLAYING ? 1f : 0f,
                            SystemClock.elapsedRealtime())
                    .build());
            if (state == STOPPED) {
                clear(app, session);
                return null;
            }
            session.media.setActive(true);
            String refused = null;
            if (state == PLAYING && front == Front.OUT) {
                try {
                    app.startForegroundService(new Intent(app, Playback.class));
                    front = Front.ASKED;
                } catch (IllegalStateException e) {
                    // Android 12's ForegroundServiceStartNotAllowedException: the app is in the background.
                    Log.w(TAG, "the playback service may not start now", e);
                    refused = "background";
                }
            } else if (state == PAUSED && front == Front.IN) {
                service.stopForeground(Service.STOP_FOREGROUND_DETACH);
                front = Front.OUT;
            }
            manager(app).notify(NOTIFICATION, notification(app, session));
            return refused;
        } catch (Exception e) {
            return String.valueOf(e.getMessage());
        }
    }

    public static String release(Context app, long id) {
        Session session = current;
        if (session == null || session.id != id) return null;
        try {
            clear(app, session);
            session.media.release();
            current = null;
            return null;
        } catch (Exception e) {
            return String.valueOf(e.getMessage());
        }
    }

    /** Takes the notification and the service away. A service still asked for takes itself away once it starts. */
    private static void clear(Context app, Session session) {
        session.state = STOPPED;
        session.media.setActive(false);
        if (front == Front.IN) {
            service.stopForeground(Service.STOP_FOREGROUND_REMOVE);
            front = Front.OUT;
        }
        if (front == Front.OUT && service != null) service.stopSelf();
        manager(app).cancel(NOTIFICATION);
    }

    private static void describe(Context app, Session session) {
        MediaMetadata.Builder metadata = new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, session.title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, session.artist)
                .putString(MediaMetadata.METADATA_KEY_ALBUM, session.album)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, session.duration);
        // Lock screens before Android 11 read the art from the metadata.
        if (session.art != null) metadata.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, session.art);
        session.media.setMetadata(metadata.build());
        if (session.state != STOPPED) manager(app).notify(NOTIFICATION, notification(app, session));
    }

    private static Notification notification(Context app, Session session) {
        boolean playing = session.state == PLAYING;
        Notification.Builder builder = new Notification.Builder(app, CHANNEL)
                .setContentTitle(session.title)
                .setContentText(session.artist)
                .setSubText(session.album)
                .setLargeIcon(session.art)
                .setSmallIcon(smallIcon(app, session.icon))
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setCategory(Notification.CATEGORY_TRANSPORT)
                .setShowWhen(false)
                .setOnlyAlertOnce(true)
                .setOngoing(playing)
                .setContentIntent(open(app))
                .setDeleteIntent(press(app, STOP))
                .setStyle(new Notification.MediaStyle()
                        .setMediaSession(session.media.getSessionToken())
                        .setShowActionsInCompactView(0, 1, 2));
        builder.addAction(action(app, android.R.drawable.ic_media_previous, "Previous", PREVIOUS));
        builder.addAction(playing
                ? action(app, android.R.drawable.ic_media_pause, "Pause", PAUSE)
                : action(app, android.R.drawable.ic_media_play, "Play", PLAY));
        builder.addAction(action(app, android.R.drawable.ic_media_next, "Next", NEXT));
        return builder.build();
    }

    private static Notification.Action action(Context app, int icon, String title, int key) {
        return new Notification.Action.Builder(Icon.createWithResource(app, icon), title, press(app, key)).build();
    }

    /** A button of the notification: an intent to the service, which no other app can send. */
    private static PendingIntent press(Context app, int key) {
        Intent intent = new Intent(app, Playback.class).setAction(PRESS).putExtra("key", key);
        return PendingIntent.getService(app, key, intent,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private static PendingIntent open(Context app) {
        Intent open = app.getPackageManager().getLaunchIntentForPackage(app.getPackageName());
        if (open == null) return null;
        open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return PendingIntent.getActivity(app, 0, open, PendingIntent.FLAG_IMMUTABLE);
    }

    /** The drawable or mipmap the app names, else its launcher icon. */
    private static int smallIcon(Context app, String name) {
        if (name != null) {
            for (String type : new String[] {"drawable", "mipmap"}) {
                int id = app.getResources().getIdentifier(name, type, app.getPackageName());
                if (id != 0) return id;
            }
            Log.w(TAG, "no drawable or mipmap named " + name);
        }
        int icon = app.getApplicationInfo().icon;
        return icon != 0 ? icon : android.R.drawable.ic_media_play;
    }

    private static NotificationManager manager(Context context) {
        return (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
    }

    /** Reads and shrinks the cover off the main thread; it is kept only if the session still wants that address. */
    private static void loadArt(Context app, Session session, String cover) {
        new Thread(() -> {
            try {
                byte[] bytes = read(cover);
                BitmapFactory.Options options = new BitmapFactory.Options();
                options.inJustDecodeBounds = true;
                BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
                options.inSampleSize = 1;
                while (Math.max(options.outWidth, options.outHeight) / options.inSampleSize > ART_SIDE) {
                    options.inSampleSize *= 2;
                }
                options.inJustDecodeBounds = false;
                Bitmap art = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
                if (art == null) throw new IOException("not a picture");
                new Handler(Looper.getMainLooper()).post(() -> {
                    if (current != session || !cover.equals(session.cover)) return;
                    session.art = art;
                    describe(app, session);
                });
            } catch (Exception e) {
                Log.w(TAG, "no cover from " + cover, e);
            }
        }, "parallax-media-art").start();
    }

    private static byte[] read(String cover) throws IOException {
        Uri uri = Uri.parse(cover);
        InputStream stream;
        if ("file".equals(uri.getScheme())) {
            stream = new FileInputStream(uri.getPath());
        } else if ("https".equals(uri.getScheme())) {
            URLConnection connection = new URL(cover).openConnection();
            connection.setConnectTimeout(10_000);
            connection.setReadTimeout(10_000);
            stream = connection.getInputStream();
        } else {
            throw new IOException("only https and file covers");
        }
        try (InputStream in = stream) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] chunk = new byte[16 * 1024];
            for (int n = in.read(chunk); n != -1; n = in.read(chunk)) {
                bytes.write(chunk, 0, n);
                if (bytes.size() > ART_BYTES) throw new IOException("cover over 10 MB");
            }
            return bytes.toByteArray();
        }
    }

    /** What the lock screen, a headset or a watch presses. */
    private static final class Presses extends MediaSession.Callback {
        private final Session session;

        Presses(Session session) {
            this.session = session;
        }

        @Override
        public void onPlay() {
            nativeKey(session.id, PLAY, 0);
        }

        @Override
        public void onPause() {
            nativeKey(session.id, PAUSE, 0);
        }

        @Override
        public void onStop() {
            nativeKey(session.id, STOP, 0);
        }

        @Override
        public void onSkipToNext() {
            nativeKey(session.id, NEXT, 0);
        }

        @Override
        public void onSkipToPrevious() {
            nativeKey(session.id, PREVIOUS, 0);
        }

        @Override
        public void onFastForward() {
            nativeKey(session.id, SEEK_FORWARD, 0);
        }

        @Override
        public void onRewind() {
            nativeKey(session.id, SEEK_BACKWARD, 0);
        }

        @Override
        public void onSeekTo(long position) {
            nativeKey(session.id, SEEK_TO, position);
        }
    }

    /** The mediaPlayback foreground service: in the foreground while playing, so the app's sound goes on. */
    public static final class Playback extends Service {
        @Override
        public IBinder onBind(Intent intent) {
            return null;
        }

        @Override
        public int onStartCommand(Intent intent, int flags, int startId) {
            service = this;
            Session session = current;
            if (intent != null && PRESS.equals(intent.getAction())) {
                if (session != null) {
                    nativeKey(session.id, intent.getIntExtra("key", PLAY_PAUSE), 0);
                } else {
                    // A notification left by a process Android has since ended.
                    manager(this).cancel(NOTIFICATION);
                    if (front == Front.OUT) stopSelf();
                }
            } else if (front == Front.ASKED) {
                enter(session);
            }
            return START_NOT_STICKY;
        }

        /** Goes to the foreground as asked, then leaves at once if playing has ended since. */
        private void enter(Session session) {
            boolean shown = session != null && session.state != STOPPED;
            try {
                Notification notification = shown
                        ? notification(this, session)
                        : new Notification.Builder(this, CHANNEL)
                                .setSmallIcon(android.R.drawable.ic_media_play)
                                .build();
                if (Build.VERSION.SDK_INT >= 29) {
                    startForeground(NOTIFICATION, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
                } else {
                    startForeground(NOTIFICATION, notification);
                }
            } catch (Exception e) {
                Log.w(TAG, "the playback service could not go to the foreground", e);
                front = Front.OUT;
                stopSelf();
                return;
            }
            front = Front.IN;
            if (!shown) {
                stopForeground(STOP_FOREGROUND_REMOVE);
                front = Front.OUT;
                stopSelf();
            } else if (session.state == PAUSED) {
                stopForeground(STOP_FOREGROUND_DETACH);
                front = Front.OUT;
            }
        }

        /** The app was swiped away: its window and what it knew of the sound are gone, so the sound ends too. */
        @Override
        public void onTaskRemoved(Intent rootIntent) {
            Session session = current;
            if (session == null) {
                stopSelf();
                return;
            }
            nativeKey(session.id, STOP, 0);
            clear(this, session);
        }

        @Override
        public void onDestroy() {
            if (service == this) {
                service = null;
                if (front == Front.IN) front = Front.OUT;
            }
            super.onDestroy();
        }
    }

    private static native void nativeKey(long session, int key, long position);
}
