// parallax-native-ui's Android glue (written for Parallax): Rust (src/android.rs) calls these
// static methods over JNI with the presentation's token; each shows its ported module's UI and
// answers once, later, on the main thread, through one of the natives below, which Rust binds
// with RegisterNatives. Never answers from inside the call: a refusal is the return value.
// android/proguard-rules.pro keeps this class.
package io.github.xuckless.parallax.nativeui;

import android.app.Activity;
import android.app.Dialog;
import android.content.DialogInterface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import io.github.xuckless.parallax.DialogModule;
import io.github.xuckless.parallax.ParallaxActivity;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;

public final class NativeUi {
  private NativeUi() {}

  // The answers, bound by Rust (src/android.rs `natives`). Each ends the presentation `token`.
  static native void nativeCancelled(long token);

  static native void nativeFailed(long token, String reason);

  static native void nativeIndex(long token, int index);

  static native void nativeMenuItem(long token, String id);

  static native void nativeDate(long token, long millis);

  static native void nativeShared(long token);

  static native void nativeFiles(long token, String[] paths, String[] names, String[] types);

  /** Runs {@code answer} on a later main-thread turn: a failure found inside a call. */
  private static void later(Runnable answer) {
    new Handler(Looper.getMainLooper()).post(answer);
  }

  /** Rust's date modes (src/android.rs `MODES`). */
  static final int MODE_DATE = 0;

  static final int MODE_TIME = 1;

  static final int MODE_DATE_TIME = 2;

  /**
   * An action sheet as the Activity's list dialog: {@code items} with their indices in the app's
   * list ({@code indexOf}), the cancel action (if any) as the negative button. Back and a tap
   * outside choose the cancel action ({@code cancelIndex}, -1 for none).
   */
  public static boolean actionSheet(
      Activity activity,
      long token,
      String title,
      String[] items,
      int[] indexOf,
      String cancel,
      int cancelIndex) {
    Bundle options = new Bundle();
    if (title != null) {
      options.putString(DialogModule.KEY_TITLE, title);
    }
    options.putCharSequenceArray(DialogModule.KEY_ITEMS, items);
    if (cancel != null) {
      options.putString(DialogModule.KEY_BUTTON_NEGATIVE, cancel);
    }
    options.putBoolean(DialogModule.KEY_CANCELABLE, true);
    return ((ParallaxActivity) activity)
        .dialogModule()
        .showAlert(
            options,
            args -> {
              int which = args.length > 1 ? (int) args[1] : DialogInterface.BUTTON_NEGATIVE;
              boolean item = DialogModule.ACTION_BUTTON_CLICKED.equals(args[0]) && which >= 0;
              int chosen = item ? indexOf[which] : cancelIndex;
              if (chosen >= 0) {
                nativeIndex(token, chosen);
              } else {
                nativeCancelled(token);
              }
            });
  }

  /**
   * A popup menu of {@code actions} (MenuView's JSON) on a 1x1 anchor at ({@code x}, {@code y}),
   * device pixels in the Activity's content view.
   */
  public static boolean popupMenu(Activity activity, long token, float x, float y, String actions)
      throws JSONException {
    ViewGroup content = activity.findViewById(android.R.id.content);
    final MenuView[] anchor = new MenuView[1];
    final boolean[] answered = {false};
    ParallaxActivity.OnDestroyListener destroyed = () -> content.removeView(anchor[0]);
    anchor[0] =
        new MenuView(
            activity,
            new JSONArray(actions),
            new MenuView.Listener() {
              @Override
              public void onPressAction(String id) {
                answered[0] = true;
                nativeMenuItem(token, id);
              }

              @Override
              public void onClose() {
                ((ParallaxActivity) activity).removeOnDestroyListener(destroyed);
                content.removeView(anchor[0]);
                if (!answered[0]) {
                  answered[0] = true;
                  nativeCancelled(token);
                }
              }
            });
    FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(1, 1);
    params.leftMargin = Math.round(x);
    params.topMargin = Math.round(y);
    content.addView(anchor[0], params);
    ((ParallaxActivity) activity).addOnDestroyListener(destroyed);
    anchor[0].show();
    return true;
  }

  /**
   * A date (MODE_DATE), time (MODE_TIME) or date then time (MODE_DATE_TIME) picker. Times are
   * milliseconds of the civil time read in GMT; {@code min} and {@code max} bound the day when
   * {@code hasMin} / {@code hasMax}.
   */
  public static boolean pickDate(
      Activity activity,
      long token,
      int mode,
      long value,
      boolean hasMin,
      long min,
      boolean hasMax,
      long max,
      int minuteInterval) {
    if (activity.isFinishing() || activity.isDestroyed()) {
      return false;
    }
    Bundle args = new Bundle();
    args.putLong(RNConstants.ARG_VALUE, value);
    args.putString(RNConstants.ARG_TZ_NAME, "GMT");
    if (hasMin) {
      args.putLong(RNConstants.ARG_MINDATE, min);
    }
    if (hasMax) {
      args.putLong(RNConstants.ARG_MAXDATE, max);
    }
    args.putInt(RNConstants.ARG_INTERVAL, minuteInterval);
    ParallaxActivity host = (ParallaxActivity) activity;
    if (mode == MODE_TIME) {
      showTime(host, token, args);
    } else {
      final Dialog[] shown = new Dialog[1];
      ParallaxActivity.OnDestroyListener destroyed = () -> shown[0].dismiss();
      host.addOnDestroyListener(destroyed);
      shown[0] =
          DatePickerModule.open(
              host,
              args,
              result -> {
                host.removeOnDestroyListener(destroyed);
                if (!RNConstants.ACTION_DATE_SET.equals(result.getString("action"))) {
                  nativeCancelled(token);
                } else if (mode == MODE_DATE_TIME) {
                  // Android's DateTime: the day, then the time of that day.
                  args.putLong(RNConstants.ARG_VALUE, result.getLong("timestamp"));
                  showTime(host, token, args);
                } else {
                  nativeDate(token, result.getLong("timestamp"));
                }
              });
    }
    return true;
  }

  private static void showTime(ParallaxActivity host, long token, Bundle args) {
    final Dialog[] shown = new Dialog[1];
    ParallaxActivity.OnDestroyListener destroyed = () -> shown[0].dismiss();
    host.addOnDestroyListener(destroyed);
    shown[0] =
        TimePickerModule.open(
            host,
            args,
            result -> {
              host.removeOnDestroyListener(destroyed);
              if (RNConstants.ACTION_TIME_SET.equals(result.getString("action"))) {
                nativeDate(token, result.getLong("timestamp"));
              } else {
                nativeCancelled(token);
              }
            });
  }

  /** The share chooser for {@code message} (text and link, or null) and {@code files} (paths). */
  public static boolean share(Activity activity, long token, String message, String[] files) {
    Bundle content = new Bundle();
    if (message != null) {
      content.putString("message", message);
    }
    content.putStringArray("files", files);
    new ShareModule((ParallaxActivity) activity)
        .share(
            content,
            null,
            new ShareModule.Promise() {
              @Override
              public void resolve(String action) {
                nativeShared(token);
              }

              @Override
              public void reject(String code, String message) {
                later(() -> nativeFailed(token, code + ": " + message));
              }
            });
    return true;
  }

  /** The photo picker: {@code mediaType} "photo", "video" or "mixed"; {@code limit} 0 is none. */
  public static boolean pickImages(Activity activity, long token, String mediaType, int limit) {
    new ImagePickerModule((ParallaxActivity) activity)
        .launchImageLibrary(
            mediaType,
            limit,
            new ImagePickerModule.Callback() {
              @Override
              public void onAssets(List<ImagePickerModule.Asset> assets) {
                String[] paths = new String[assets.size()];
                String[] names = new String[assets.size()];
                String[] types = new String[assets.size()];
                for (int i = 0; i < assets.size(); i++) {
                  paths[i] = assets.get(i).path;
                  names[i] = assets.get(i).fileName;
                  types[i] = assets.get(i).type;
                }
                nativeFiles(token, paths, names, types);
              }

              @Override
              public void onCancel() {
                nativeCancelled(token);
              }

              @Override
              public void onError(String message) {
                later(() -> nativeFailed(token, message));
              }
            });
    return true;
  }
}
