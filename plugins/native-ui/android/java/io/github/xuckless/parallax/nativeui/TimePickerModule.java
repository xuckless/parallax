// Ported from react-native-datetimepicker/datetimepicker
// android/src/main/java/com/reactcommunity/rndatetimepicker/TimePickerModule.java and
// RNTimePickerDialogFragment.java @ v9.3.0 (1b015af0b88364fdab494060df249659ebfc4e5e).
// Copyright (c) 2019 React Native Community. MIT, see
// third_party/react-native-community/LICENSE-DATETIMEPICKER.
//
// Parallax changes: package; no androidx: the fragment's getDialog and createDialog build the
// MinuteIntervalSnappableTimePickerDialog shown directly, so open returns the dialog; the Promise
// is DatePickerModule's, resolved with a Bundle (action, timestamp). Dropped: the spinner display
// (the library's R.style theme), RNDismissableTimePickerDialog (KitKat and Nougat fixes, below
// API 28), the neutral button and the dialog button labels and colours, update of an open
// dialog, dismiss, the fragment manager and the React module plumbing.
// Ledger: third_party/react-native-community/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import android.app.TimePickerDialog;
import android.app.TimePickerDialog.OnTimeSetListener;
import android.content.Context;
import android.content.DialogInterface;
import android.content.DialogInterface.OnDismissListener;
import android.os.Bundle;
import android.text.format.DateFormat;
import android.widget.TimePicker;
import java.util.Calendar;

/** Shows a native time picker dialog and calls back when the user selects a time. */
public class TimePickerModule {

  static class TimePickerDialogListener implements OnTimeSetListener, OnDismissListener {
    private final DatePickerModule.Promise mPromise;
    private final Bundle mArgs;
    private boolean mPromiseResolved = false;

    public TimePickerDialogListener(DatePickerModule.Promise promise, Bundle arguments) {
      mPromise = promise;
      mArgs = arguments;
    }

    @Override
    public void onTimeSet(TimePicker view, int hour, int minute) {
      if (!mPromiseResolved) {
        final RNDate date = new RNDate(mArgs);
        Calendar calendar = Calendar.getInstance(Common.getTimeZone(mArgs));
        calendar.set(date.year(), date.month(), date.day(), hour, minute, 0);
        calendar.set(Calendar.MILLISECOND, 0);

        Bundle result = new Bundle();
        result.putString("action", RNConstants.ACTION_TIME_SET);
        result.putLong("timestamp", calendar.getTimeInMillis());

        mPromise.resolve(result);
        mPromiseResolved = true;
      }
    }

    @Override
    public void onDismiss(DialogInterface dialog) {
      if (!mPromiseResolved) {
        Bundle result = new Bundle();
        result.putString("action", RNConstants.ACTION_DISMISSED);
        mPromise.resolve(result);
        mPromiseResolved = true;
      }
    }
  }

  /** Shows a time picker for {@code options} (value, is24Hour, minuteInterval, timeZoneName). */
  public static TimePickerDialog open(
      Context activity, final Bundle options, final DatePickerModule.Promise promise) {
    final TimePickerDialogListener listener = new TimePickerDialogListener(promise, options);
    TimePickerDialog dialog = getDialog(options, activity, listener);
    dialog.setOnDismissListener(listener);
    dialog.show();
    return dialog;
  }

  static TimePickerDialog getDialog(
          Bundle args,
          Context activityContext,
          OnTimeSetListener onTimeSetListener) {

    final RNDate date = new RNDate(args);
    final int hour = date.hour();
    final int minute = date.minute();
    boolean is24hour = DateFormat.is24HourFormat(activityContext);
    if (args != null) {
      is24hour = args.getBoolean(RNConstants.ARG_IS24HOUR, DateFormat.is24HourFormat(activityContext));
    }

    int minuteInterval = RNConstants.DEFAULT_TIME_PICKER_INTERVAL;
    if (args != null && MinuteIntervalSnappableTimePickerDialog.isValidMinuteInterval(args.getInt(RNConstants.ARG_INTERVAL))) {
      minuteInterval = args.getInt(RNConstants.ARG_INTERVAL);
    }

    RNTimePickerDisplay display = Common.getDisplayTime(args);

    return new MinuteIntervalSnappableTimePickerDialog(
      activityContext,
      onTimeSetListener,
      hour,
      minute,
      minuteInterval,
      is24hour,
      display
    );
  }
}
