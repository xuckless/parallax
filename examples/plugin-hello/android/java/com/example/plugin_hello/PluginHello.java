// plugin-hello's Android side, compiled with the app by cargo-parallax ([package.metadata.parallax.android]).
package com.example.plugin_hello;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.os.Build;

/** Called from Rust over JNI (src/android.rs); android/proguard-rules.pro keeps it in release builds. */
public final class PluginHello {
    private PluginHello() {}

    /** A greeting with the value the plugin put in the app's manifest (android/application.xml). */
    public static String greeting(Context context) {
        String from = "no manifest entry";
        try {
            ApplicationInfo info = context.getPackageManager()
                    .getApplicationInfo(context.getPackageName(), PackageManager.GET_META_DATA);
            if (info.metaData != null) {
                from = info.metaData.getString("com.example.plugin_hello.greeting", from);
            }
        } catch (PackageManager.NameNotFoundException e) {
            // The app's own package always exists; keep the fallback text.
        }
        return "Hello from Java on Android " + Build.VERSION.RELEASE + ", " + from;
    }
}
