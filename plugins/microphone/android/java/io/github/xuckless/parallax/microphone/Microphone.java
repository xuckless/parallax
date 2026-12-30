package io.github.xuckless.parallax.microphone;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;

import io.github.xuckless.parallax.permissions.Permissions;

/** Reads or asks for {@code RECORD_AUDIO}. {@code reply} is Rust's pointer, given back once. Main thread only. */
public final class Microphone {
    private Microphone() {}

    public static void call(Context context, long reply, boolean ask) {
        String permission = Manifest.permission.RECORD_AUDIO;
        if (context instanceof Activity) {
            Activity activity = (Activity) context;
            if (ask) Permissions.ask(activity, permission, word -> nativeAnswer(reply, word, false));
            else nativeAnswer(reply, Permissions.check(activity, permission), false);
        } else if (ask) {
            nativeAnswer(reply, "no window to ask from", true);
        } else {
            boolean held = context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED;
            nativeAnswer(reply, held ? "allowed" : "not_asked", false);
        }
    }

    private static native void nativeAnswer(long reply, String text, boolean failed);
}
