// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/dialog/DialogModule.kt
// and .../modules/dialog/AlertFragment.kt @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea).
// Copyright (c) Meta Platforms, Inc. and affiliates. MIT, see third_party/react-native/LICENSE.
//
// Parallax changes: Kotlin -> Java, package; no androidx: the dialog is a platform
// android.app.AlertDialog shown directly, not inside a DialogFragment (AlertFragment's
// createAppDialog builds it; its onClick and onDismiss reach AlertFragmentListener as before),
// and the one dialog shown is kept here instead of found by FRAGMENT_TAG; the options come as a
// Bundle under the module's own keys instead of a ReadableMap; showAlertForNative is Parallax's own
// entry for GPUI's PlatformWindow::prompt (crates/android/src/services.rs), whose callback goes to
// ParallaxSurfaceView.nativeDialogResult; an Activity's destruction dismisses the dialog
// (OnDestroyListener). Dropped: the AppCompat dialog and its theme check, the accessible custom
// title (it inflates React Native's R.layout.alert_title_layout; the platform title is used),
// errorCallback (the module lives with its Activity), the pending alert shown on the next
// onHostResume (a platform Dialog may show while paused; only a Fragment's state loss forced it),
// getTypedExportedConstants, the React bridge plumbing. Ledger: third_party/react-native/PORTED.md.
// How it fits together: docs/android-dialogs.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.content.Context;
import android.content.DialogInterface;
import android.os.Bundle;

/** Native alert dialogs for one {@link ParallaxActivity}. Main thread only. */
public class DialogModule implements ParallaxActivity.OnDestroyListener {

  /** React Native's Callback: what an alert reports, once. */
  public interface Callback {
    void invoke(Object... args);
  }

  public static final String ACTION_BUTTON_CLICKED = "buttonClicked";
  public static final String ACTION_DISMISSED = "dismissed";
  public static final String KEY_TITLE = "title";
  public static final String KEY_MESSAGE = "message";
  public static final String KEY_BUTTON_POSITIVE = "buttonPositive";
  public static final String KEY_BUTTON_NEGATIVE = "buttonNegative";
  public static final String KEY_BUTTON_NEUTRAL = "buttonNeutral";
  public static final String KEY_ITEMS = "items";
  public static final String KEY_CANCELABLE = "cancelable";

  private final Activity activity;

  /** The dialog on screen, if any: a new alert dismisses it first, as dismissExisting does. */
  private Dialog shown;

  DialogModule(ParallaxActivity activity) {
    this((Activity) activity);
    activity.addOnDestroyListener(this);
  }

  // Visible for tests: any Activity hosts the dialog.
  DialogModule(Activity activity) {
    this.activity = activity;
  }

  class AlertFragmentListener
      implements DialogInterface.OnClickListener, DialogInterface.OnDismissListener {
    private final Callback callback;
    private boolean callbackConsumed = false;

    AlertFragmentListener(Callback callback) {
      this.callback = callback;
    }

    @Override
    public void onClick(DialogInterface dialog, int which) {
      if (!callbackConsumed) {
        callback.invoke(ACTION_BUTTON_CLICKED, which);
        callbackConsumed = true;
      }
    }

    @Override
    public void onDismiss(DialogInterface dialog) {
      if (shown == dialog) {
        shown = null;
      }
      if (!callbackConsumed) {
        callback.invoke(ACTION_DISMISSED);
        callbackConsumed = true;
      }
    }
  }

  /** Dismisses the dialog on screen, which reports ACTION_DISMISSED unless a button was tapped. */
  void dismissExisting() {
    if (shown != null) {
      shown.dismiss();
    }
  }

  /** Shows an alert built from {@code options} (the KEY_ constants); {@code false} once finishing. */
  public boolean showAlert(Bundle options, Callback actionCallback) {
    if (activity.isFinishing() || activity.isDestroyed()) {
      return false;
    }
    dismissExisting();
    AlertFragmentListener listener = new AlertFragmentListener(actionCallback);
    Dialog dialog = createDialog(activity, options, listener);
    dialog.setOnDismissListener(listener);
    if (options.containsKey(KEY_CANCELABLE)) {
      dialog.setCancelable(options.getBoolean(KEY_CANCELABLE));
    }
    shown = dialog;
    dialog.show();
    return true;
  }

  /**
   * GPUI's prompt: a null label leaves its button out; {@code items} non-null makes a list (Android
   * then hides the message). The result goes to Rust as (token, action, which).
   */
  boolean showAlertForNative(
      int token,
      String title,
      String message,
      String buttonPositive,
      String buttonNegative,
      String buttonNeutral,
      String[] items,
      boolean cancelable) {
    Bundle options = new Bundle();
    putIfSet(options, KEY_TITLE, title);
    putIfSet(options, KEY_MESSAGE, message);
    putIfSet(options, KEY_BUTTON_POSITIVE, buttonPositive);
    putIfSet(options, KEY_BUTTON_NEGATIVE, buttonNegative);
    putIfSet(options, KEY_BUTTON_NEUTRAL, buttonNeutral);
    if (items != null) {
      options.putCharSequenceArray(KEY_ITEMS, items);
    }
    options.putBoolean(KEY_CANCELABLE, cancelable);
    return showAlert(
        options,
        args ->
            ParallaxSurfaceView.nativeDialogResult(
                token, (String) args[0], args.length > 1 ? (int) args[1] : 0));
  }

  private static void putIfSet(Bundle options, String key, String value) {
    if (value != null) {
      options.putString(key, value);
    }
  }

  @Override
  public void onDestroy() {
    dismissExisting();
  }

  // AlertFragment.createAppDialog.
  static Dialog createDialog(
      Context activityContext, Bundle arguments, DialogInterface.OnClickListener fragment) {
    AlertDialog.Builder builder = new AlertDialog.Builder(activityContext);

    if (arguments.containsKey(KEY_TITLE)) {
      builder.setTitle(arguments.getString(KEY_TITLE));
    }
    if (arguments.containsKey(KEY_BUTTON_POSITIVE)) {
      builder.setPositiveButton(arguments.getString(KEY_BUTTON_POSITIVE), fragment);
    }
    if (arguments.containsKey(KEY_BUTTON_NEGATIVE)) {
      builder.setNegativeButton(arguments.getString(KEY_BUTTON_NEGATIVE), fragment);
    }
    if (arguments.containsKey(KEY_BUTTON_NEUTRAL)) {
      builder.setNeutralButton(arguments.getString(KEY_BUTTON_NEUTRAL), fragment);
    }
    // if both message and items are set, Android will only show the message
    // and ignore the items argument entirely
    if (arguments.containsKey(KEY_MESSAGE)) {
      builder.setMessage(arguments.getString(KEY_MESSAGE));
    }
    if (arguments.containsKey(KEY_ITEMS)) {
      builder.setItems(arguments.getCharSequenceArray(KEY_ITEMS), fragment);
    }

    return builder.create();
  }
}
