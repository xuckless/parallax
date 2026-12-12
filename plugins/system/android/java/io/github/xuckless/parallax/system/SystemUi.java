// parallax-system's Android glue (written for Parallax): Rust (src/android.rs) calls these
// static methods over JNI with the presentation's token; each shows its ported module's UI and
// answers once, later, on the main thread, through one of the natives below, which Rust binds
// with RegisterNatives. Never answers from inside the call: a refusal is the return value.
// android/proguard-rules.pro keeps this class.
package io.github.xuckless.parallax.system;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.content.DialogInterface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import io.github.xuckless.parallax.DialogModule;
import io.github.xuckless.parallax.ParallaxActivity;
import io.github.xuckless.parallax.ParallaxActivityHost;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class SystemUi {
  private SystemUi() {}

  // The answers, bound by Rust (src/android.rs `natives`). Each ends the presentation `token`.
  static native void nativeCancelled(long token);

  static native void nativeFailed(long token, String reason);

  static native void nativeIndex(long token, int index);

  static native void nativeMenuItem(long token, String id);

  static native void nativeDate(long token, long millis);

  static native void nativeShared(long token, String target);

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
    return ParallaxActivityHost.of(activity)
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
   * device pixels in the Activity's content view. A menu with no row to show answers cancelled.
   */
  public static boolean popupMenu(Activity activity, long token, float x, float y, String actions)
      throws JSONException {
    if (activity.isFinishing() || activity.isDestroyed()) {
      return false;
    }
    JSONArray rows = new JSONArray(actions);
    // MenuView shows only actions that are not separators or hidden; with none, PopupMenu shows
    // nothing and never closes, so nothing would ever answer.
    boolean shows = false;
    for (int i = 0; i < rows.length(); i++) {
      JSONObject row = rows.optJSONObject(i);
      JSONObject attributes = row == null ? null : row.optJSONObject("attributes");
      shows |=
          row != null
              && !row.optBoolean("separator", false)
              && (attributes == null || !attributes.optBoolean("hidden", false));
    }
    if (!shows) {
      later(() -> nativeCancelled(token));
      return true;
    }
    new Popup(ParallaxActivityHost.of(activity), token, rows, x, y);
    return true;
  }

  /**
   * One popup menu's life: the anchor waits for its layout (PopupMenu places itself by the
   * anchor's position), the menu shows, then it closes once, answering once.
   */
  private static final class Popup
      implements MenuView.Listener,
          ParallaxActivity.OnDestroyListener,
          android.view.View.OnLayoutChangeListener {
    private enum Phase {
      LAYING_OUT,
      SHOWN,
      CLOSED
    }

    private final ParallaxActivityHost host;
    private final long token;
    private final ViewGroup content;
    private final MenuView anchor;
    private Phase phase = Phase.LAYING_OUT;
    private boolean chosen;

    Popup(ParallaxActivityHost host, long token, JSONArray rows, float x, float y) {
      this.host = host;
      this.token = token;
      content = host.getActivity().findViewById(android.R.id.content);
      anchor = new MenuView(host.getActivity(), rows, this);
      FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(1, 1);
      params.leftMargin = Math.round(x);
      params.topMargin = Math.round(y);
      anchor.addOnLayoutChangeListener(this);
      content.addView(anchor, params);
      host.addOnDestroyListener(this);
    }

    @Override
    public void onLayoutChange(
        android.view.View view,
        int left,
        int top,
        int right,
        int bottom,
        int oldLeft,
        int oldTop,
        int oldRight,
        int oldBottom) {
      anchor.removeOnLayoutChangeListener(this);
      if (phase != Phase.LAYING_OUT) {
        return;
      }
      phase = Phase.SHOWN;
      // On a layout pass, not inside Rust's call: a throw here would reach the looper unanswered.
      try {
        anchor.show();
      } catch (RuntimeException e) {
        if (close()) {
          nativeFailed(token, String.valueOf(e.getMessage()));
        }
      }
    }

    @Override
    public void onPressAction(String id) {
      chosen = true;
      nativeMenuItem(token, id);
    }

    // PopupMenu's dismissal, after a press or not.
    @Override
    public void onClose() {
      if (close() && !chosen) {
        nativeCancelled(token);
      }
    }

    // The Activity goes: a shown menu is dismissed, which closes it (onClose); removing the anchor
    // here instead would dismiss it from inside removeView and remove it again (correctness S13).
    @Override
    public void onDestroy() {
      switch (phase) {
        case LAYING_OUT:
          onClose();
          break;
        case SHOWN:
          anchor.mPopupMenu.dismiss();
          break;
        case CLOSED:
          break;
      }
    }

    /** Ends the popup: {@code false} if it had ended already. */
    private boolean close() {
      if (phase == Phase.CLOSED) {
        return false;
      }
      phase = Phase.CLOSED;
      host.removeOnDestroyListener(this);
      anchor.removeOnLayoutChangeListener(this);
      content.removeView(anchor);
      return true;
    }
  }

  /**
   * A date (MODE_DATE), time (MODE_TIME) or date then time (MODE_DATE_TIME) picker. Times are
   * milliseconds of the civil time read in GMT; {@code min} and {@code max} (when {@code hasMin} /
   * {@code hasMax}) bound the days the date dialog offers, and the answer is clamped to them in
   * every mode (Android's time dialog has no bounds).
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
    ParallaxActivityHost host = ParallaxActivityHost.of(activity);
    long low = hasMin ? min : Long.MIN_VALUE;
    long high = hasMax ? max : Long.MAX_VALUE;
    DatePickerModule.Promise time =
        result -> {
          if (RNConstants.ACTION_TIME_SET.equals(result.getString("action"))) {
            nativeDate(token, within(result.getLong("timestamp"), low, high));
          } else {
            nativeCancelled(token);
          }
        };
    if (mode == MODE_TIME) {
      showPicker(host, TimePickerModule::open, args, time);
      return true;
    }
    showPicker(
        host,
        DatePickerModule::open,
        args,
        result -> {
          if (!RNConstants.ACTION_DATE_SET.equals(result.getString("action"))) {
            nativeCancelled(token);
          } else if (mode != MODE_DATE_TIME) {
            nativeDate(token, within(result.getLong("timestamp"), low, high));
          } else if (activity.isFinishing() || activity.isDestroyed()) {
            nativeCancelled(token);
          } else {
            // Android's DateTime: the day, then the time of that day. On a dialog's turn, not
            // inside Rust's call: a throw here would reach the looper unanswered.
            args.putLong(RNConstants.ARG_VALUE, result.getLong("timestamp"));
            try {
              showPicker(host, TimePickerModule::open, args, time);
            } catch (RuntimeException e) {
              nativeFailed(token, String.valueOf(e.getMessage()));
            }
          }
        });
    return true;
  }

  /** {@code at} moved into [{@code low}, {@code high}] (Math.clamp is Java 21, not Android 28). */
  private static long within(long at, long low, long high) {
    return Math.min(Math.max(at, low), high);
  }

  /** DatePickerModule.open or TimePickerModule.open. */
  private interface Picker {
    Dialog open(Context context, Bundle args, DatePickerModule.Promise promise);
  }

  /**
   * Shows {@code picker}'s dialog until it answers {@code answer}; the Activity's destruction
   * dismisses it, which answers a dismissal. The listener is added once the dialog exists.
   */
  private static void showPicker(
      ParallaxActivityHost host, Picker picker, Bundle args, DatePickerModule.Promise answer) {
    ParallaxActivity.OnDestroyListener[] destroyed = new ParallaxActivity.OnDestroyListener[1];
    Dialog dialog =
        picker.open(
            host.getActivity(),
            args,
            result -> {
              host.removeOnDestroyListener(destroyed[0]);
              answer.resolve(result);
            });
    destroyed[0] = dialog::dismiss;
    host.addOnDestroyListener(destroyed[0]);
  }

  /** The share chooser for {@code message} (text and link, or null) and {@code files} (paths). */
  public static boolean share(Activity activity, long token, String message, String[] files) {
    Bundle content = new Bundle();
    if (message != null) {
      content.putString("message", message);
    }
    content.putStringArray("files", files);
    new ShareModule(ParallaxActivityHost.of(activity))
        .share(
            content,
            null,
            new ShareModule.Promise() {
              @Override
              public void resolve(String action, String activityType) {
                nativeShared(token, activityType);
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
    new ImagePickerModule(ParallaxActivityHost.of(activity))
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
