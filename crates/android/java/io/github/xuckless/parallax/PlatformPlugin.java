// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.
//
// Ported from flutter/flutter
// engine/src/flutter/shell/platform/android/io/flutter/plugin/platform/PlatformPlugin.java
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Parallax changes: package. Only the Activity, TAG, PlatformPluginDelegate, vibrateHapticFeedback,
// setFrameworkHandlesBack, popSystemNavigator, getClipboardData, setClipboardData and share are kept. The
// constructors take the Activity and its delegate (no PlatformChannel: GPUI's haptics and its
// window closing arrive through ParallaxSurfaceView.nativeFrameworkCalls; Rust calls
// setFrameworkHandlesBack, popSystemNavigator, the clipboard methods and share over JNI,
// synchronously, on the main thread, as GPUI's clipboard calls are). Dropped: PlatformChannel and
// mPlatformMessageHandler; destroy; system sounds, system chrome and
// overlays, orientation, app switcher description, clipboardHasStrings (GPUI has no such query),
// the OnBackPressedDispatcherOwner branch; androidx annotations; io.flutter.Log
// (→ android.util.Log); io.flutter.Build.API_LEVELS (→ Build.VERSION_CODES). Added: getClipboardStamp,
// getClipboardEntries and setClipboardEntries, for images and files (ClipboardFiles), and setClipboardData deletes
// what an earlier write staged. Rust reads through getClipboardEntries; getClipboardData stays for its tests. The bridge:
// docs/haptics.md, docs/android-clipboard.md, docs/android-multi-window.md. Ledger:
// third_party/flutter/PORTED.md.

package io.github.xuckless.parallax;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.res.AssetFileDescriptor;
import android.net.Uri;
import android.os.Build;
import android.util.Log;
import android.view.HapticFeedbackConstants;
import android.view.View;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.Collections;

/** Android implementation of the platform plugin. */
public class PlatformPlugin {
  private static final String TAG = "PlatformPlugin";

  private final Activity activity;
  private final PlatformPluginDelegate platformPluginDelegate;

  /**
   * The {@link PlatformPlugin} generally has default behaviors implemented for platform
   * functionalities requested by the Flutter framework. However, functionalities exposed through
   * this interface could be customized by the more public-facing APIs that implement this interface
   * such as the {@link io.flutter.embedding.android.FlutterActivity} or the {@link
   * io.flutter.embedding.android.FlutterFragment}.
   */
  public interface PlatformPluginDelegate {
    /**
     * Allow implementer to customize the behavior needed when the Flutter framework calls to pop
     * the Android-side navigation stack.
     *
     * @return true if the implementation consumed the pop signal. If false, a default behavior of
     *     finishing the activity or sending the signal to {@link
     *     androidx.activity.OnBackPressedDispatcher} will be executed.
     */
    boolean popSystemNavigator();

    /**
     * The Flutter application would or would not like to handle navigation pop events itself.
     *
     * <p>Relevant for registering and unregistering the app's OnBackInvokedCallback for the
     * Predictive Back feature, for example as in {@link
     * io.flutter.embedding.android.FlutterActivity}.
     */
    default void setFrameworkHandlesBack(boolean frameworkHandlesBack) {}
  }

  public PlatformPlugin(Activity activity) {
    this(activity, null);
  }

  public PlatformPlugin(Activity activity, PlatformPluginDelegate delegate) {
    this.activity = activity;
    this.platformPluginDelegate = delegate;
  }

  /* package */ void vibrateHapticFeedback(PlatformChannel.HapticFeedbackType feedbackType) {
    View view = activity.getWindow().getDecorView();
    switch (feedbackType) {
      case STANDARD:
        view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
        break;
      case LIGHT_IMPACT:
        view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
        break;
      case MEDIUM_IMPACT:
        view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
        break;
      case HEAVY_IMPACT:
        view.performHapticFeedback(HapticFeedbackConstants.CONTEXT_CLICK);
        break;
      case SELECTION_CLICK:
        view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK);
        break;
      case SUCCESS_NOTIFICATION:
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
          view.performHapticFeedback(HapticFeedbackConstants.CONFIRM);
        }
        break;
      case WARNING_NOTIFICATION:
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
          view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
        }
        break;
      case ERROR_NOTIFICATION:
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
          view.performHapticFeedback(HapticFeedbackConstants.REJECT);
        }
        break;
    }
  }

  // Called by Rust over JNI (GPUI's PlatformWindow::set_framework_handles_back).
  /* package */ void setFrameworkHandlesBack(boolean frameworkHandlesBack) {
    if (platformPluginDelegate != null) {
      platformPluginDelegate.setFrameworkHandlesBack(frameworkHandlesBack);
    }
  }

  /* package */ void popSystemNavigator() {
    if (platformPluginDelegate != null && platformPluginDelegate.popSystemNavigator()) {
      // A custom behavior was executed by the delegate. Don't execute default behavior.
      return;
    }

    activity.finish();
  }

  /* package */ CharSequence getClipboardData(PlatformChannel.ClipboardContentFormat format) {
    ClipboardManager clipboard =
        (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);

    if (!clipboard.hasPrimaryClip()) return null;

    CharSequence itemText = null;
    try {
      ClipData clip = clipboard.getPrimaryClip();
      if (clip == null) return null;
      if (format == null || format == PlatformChannel.ClipboardContentFormat.PLAIN_TEXT) {
        ClipData.Item item = clip.getItemAt(0);
        // First, try getting clipboard data as text; no further processing
        // required if so.
        itemText = item.getText();
        if (itemText == null) {
          // Clipboard data does not contain text, so check whether or not it
          // contains a URI to extract text from.
          Uri itemUri = item.getUri();

          if (itemUri == null) {
            Log.w(
                TAG, "Clipboard item contained no textual content nor a URI to retrieve it from.");
            return null;
          }

          // Will only try to extract text from URI if it has the content scheme.
          String uriScheme = itemUri.getScheme();

          if (!uriScheme.equals("content")) {
            Log.w(
                TAG,
                "Clipboard item contains a Uri with scheme '" + uriScheme + "'that is unhandled.");
            return null;
          }

          AssetFileDescriptor assetFileDescriptor =
              activity.getContentResolver().openTypedAssetFileDescriptor(itemUri, "text/*", null);

          // Safely return clipboard data coerced into text; will return either
          // itemText or text retrieved from its URI.
          itemText = item.coerceToText(activity);
          if (assetFileDescriptor != null) assetFileDescriptor.close();
        }

        return itemText;
      }
    } catch (SecurityException e) {
      Log.w(
          TAG,
          "Attempted to get clipboard data that requires additional permission(s).\n"
              + "See the exception details for which permission(s) are required, and consider adding them to your Android Manifest as described in:\n"
              + "https://developer.android.com/guide/topics/permissions/overview",
          e);
      return null;
    } catch (FileNotFoundException e) {
      Log.w(TAG, "Clipboard text was unable to be received from content URI.");
      return null;
    } catch (IOException e) {
      Log.w(TAG, "Failed to close AssetFileDescriptor while trying to read text from URI.", e);
      return itemText;
    }

    return null;
  }

  // Called by Rust over JNI (parallax-android's Platform::write_to_clipboard).
  /* package */ void setClipboardData(String text) {
    ClipboardManager clipboard =
        (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
    ClipData clip = ClipData.newPlainText("text label?", text);
    clipboard.setPrimaryClip(clip);
    ClipboardFiles.clearWritten(activity, Collections.emptySet());
  }

  // Called by Rust over JNI (parallax-android's src/clipboard.rs), as the two below.
  /* package */ boolean clipboardHasText() {
    return ClipboardFiles.hasText(activity);
  }

  /* package */ String[] getClipboardEntries() {
    return ClipboardFiles.read(activity);
  }

  /* package */ String setClipboardEntries(String[] kinds, Object[] values) {
    return ClipboardFiles.write(activity, kinds, values);
  }

  // Called by Rust over JNI (parallax-android's share_text: the text field toolbar's Share).
  /* package */ void share(String text) {
    Intent intent = new Intent();
    intent.setAction(Intent.ACTION_SEND);
    intent.setType("text/plain");
    intent.putExtra(Intent.EXTRA_TEXT, text);

    activity.startActivity(Intent.createChooser(intent, null));
  }
}
