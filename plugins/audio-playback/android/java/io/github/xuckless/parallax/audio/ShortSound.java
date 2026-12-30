package io.github.xuckless.parallax.audio;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.SoundPool;
import android.os.Handler;
import android.os.Looper;
import android.util.SparseArray;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;

/** One short sound in the app's SoundPool. {@code reply} is Rust's pointer, given back once. */
public final class ShortSound {
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    /** How many sound at once; the oldest makes room. */
    private static final int STREAMS = 8;

    // Static because Android limits how many pools and tracks an app may have. Main thread only, both.
    private static SoundPool pool;
    private static final SparseArray<ShortSound> loading = new SparseArray<>();

    /** 0 once answered. */
    private long reply;
    private int id;
    private boolean released;
    /** What SoundPool reads while it loads. */
    private File file;

    public ShortSound(Context context, byte[] bytes, long reply) {
        this.reply = reply;
        // SoundPool loads from a file; writing it is not the main thread's work.
        new Thread(() -> {
            try {
                File made = File.createTempFile("parallax-sound", null, context.getCacheDir());
                try (FileOutputStream out = new FileOutputStream(made)) {
                    out.write(bytes);
                }
                MAIN.post(() -> load(made));
            } catch (IOException e) {
                MAIN.post(() -> answer("Os", String.valueOf(e.getMessage())));
            }
        }).start();
    }

    private void load(File made) {
        if (released) {
            made.delete();
            return;
        }
        if (pool == null) {
            pool = new SoundPool.Builder()
                    .setMaxStreams(STREAMS)
                    .setAudioAttributes(new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                            .build())
                    .build();
            pool.setOnLoadCompleteListener((unused, sample, status) -> {
                ShortSound sound = loading.get(sample);
                if (sound == null) return;
                loading.remove(sample);
                sound.file.delete();
                sound.answer(status == 0 ? null : "UnknownFormat", null);
            });
        }
        file = made;
        id = pool.load(made.getPath(), 1);
        if (id != 0) {
            loading.put(id, this);
        } else {
            made.delete();
            answer("Os", "SoundPool did not take it");
        }
    }

    private void answer(String error, String words) {
        if (reply == 0) return;
        nativeLoaded(reply, error, words);
        reply = 0;
    }

    /** Called only once it loaded. */
    public boolean play(float volume) {
        return pool.play(id, volume, volume, 1, 0, 1f) != 0;
    }

    public void release() {
        MAIN.post(() -> {
            released = true;
            if (id != 0) {
                loading.remove(id);
                pool.unload(id);
                file.delete();
            }
            answer("Os", "released");
        });
    }

    private static native void nativeLoaded(long reply, String error, String words);
}
