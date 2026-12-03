// Ported from react-native-datetimepicker/datetimepicker
// android/src/main/java/com/reactcommunity/rndatetimepicker/DatePickerModule.java and
// RNDatePickerDialogFragment.java @ v9.3.0 (1b015af0b88364fdab494060df249659ebfc4e5e).
// Copyright (c) 2019 React Native Community. MIT, see
// third_party/react-native-community/LICENSE-DATETIMEPICKER.
//
// Parallax changes: package; no androidx: the fragment's getDialog and createDialog build a
// platform DatePickerDialog shown directly (as parallax-android's DialogModule does for
// AlertFragment), so open returns the dialog instead of adding a fragment; the Promise is this
// file's interface, resolved with a Bundle (action, timestamp) instead of a WritableMap; the
// picker's min and max are the bounds' days in the device's zone (inDeviceZone). Dropped: the spinner display (it needs the library's R.style theme; Parallax opens the
// calendar), RNDismissableDatePickerDialog (fixes for KitKat and Nougat spinners, below API 28),
// the neutral button and the dialog button labels and colours, startOnYearSelection, update of
// an open dialog, dismiss, the fragment manager and the React module plumbing (getName,
// hasActiveReactInstance, the no-Activity rejection: NativeUi gets the Activity from Rust).
// Ledger: third_party/react-native-community/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import android.app.DatePickerDialog;
import android.app.DatePickerDialog.OnDateSetListener;
import android.content.Context;
import android.content.DialogInterface;
import android.content.DialogInterface.OnDismissListener;
import android.os.Build;
import android.os.Bundle;
import android.widget.DatePicker;
import java.util.Calendar;

/** Shows a native date picker dialog and calls back when the user selects a date. */
public class DatePickerModule {

  /** React Native's Promise: the dialog's answer, once. */
  public interface Promise {
    void resolve(Bundle result);
  }

  static class DatePickerDialogListener implements OnDateSetListener, OnDismissListener {

    private final Promise mPromise;
    private final Bundle mArgs;
    private boolean mPromiseResolved = false;

    public DatePickerDialogListener(final Promise promise, Bundle arguments) {
      mPromise = promise;
      mArgs = arguments;
    }

    @Override
    public void onDateSet(DatePicker view, int year, int month, int day) {
      if (!mPromiseResolved) {
        final RNDate date = new RNDate(mArgs);
        Calendar calendar = Calendar.getInstance(Common.getTimeZone(mArgs));
        calendar.set(year, month, day, date.hour(), date.minute(), 0);
        calendar.set(Calendar.MILLISECOND, 0);

        Bundle result = new Bundle();
        result.putString("action", RNConstants.ACTION_DATE_SET);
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

  /**
   * Show a date picker dialog.
   *
   * @param options a Bundle of RNConstants keys: {@code value} (timestamp in milliseconds) the
   *     date to show by default, {@code minimumDate} and {@code maximumDate} (timestamps in
   *     milliseconds) the range the user may select from, {@code timeZoneName}.
   * @param promise This will be invoked with an action, {@code dateSetAction} (and its {@code
   *     timestamp}) or {@code dismissedAction}, depending on what the user did.
   */
  public static DatePickerDialog open(Context activity, final Bundle options, final Promise promise) {
    final DatePickerDialogListener listener = new DatePickerDialogListener(promise, options);
    DatePickerDialog dialog = createDialog(options, activity, listener);
    dialog.setOnDismissListener(listener);
    dialog.show();
    return dialog;
  }

  static DatePickerDialog getDialog(
      Bundle args, Context activityContext, OnDateSetListener onDateSetListener) {
    final RNDate date = new RNDate(args);
    final int year = date.year();
    final int month = date.month();
    final int day = date.day();
    return new DatePickerDialog(activityContext, onDateSetListener, year, month, day);
  }

  static DatePickerDialog createDialog(
      Bundle args, Context activityContext, OnDateSetListener onDateSetListener) {
    DatePickerDialog dialog = getDialog(args, activityContext, onDateSetListener);

    final DatePicker datePicker = dialog.getDatePicker();
    final long minDate = Common.minDateWithTimeZone(args);
    final long maxDate = Common.maxDateWithTimeZone(args);

    if (args.containsKey(RNConstants.ARG_MINDATE)) {
      datePicker.setMinDate(inDeviceZone(minDate, args));
    } else {
      // This is to work around a bug in DatePickerDialog where it doesn't display a title showing
      // the date under certain conditions.
      datePicker.setMinDate(RNConstants.DEFAULT_MIN_DATE);
    }

    if (args.containsKey(RNConstants.ARG_MAXDATE)) {
      datePicker.setMaxDate(inDeviceZone(maxDate, args));
    }

    if (args.containsKey(RNConstants.FIRST_DAY_OF_WEEK)) {
      final int firstDayOfWeek = args.getInt(RNConstants.FIRST_DAY_OF_WEEK);
      datePicker.setFirstDayOfWeek(firstDayOfWeek);
    }

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && (args.containsKey(RNConstants.ARG_MAXDATE) || args.containsKey(RNConstants.ARG_MINDATE))) {
      datePicker.setOnDateChangedListener((view, year, monthOfYear, dayOfMonth) -> {
        Calendar calendar = Calendar.getInstance(Common.getTimeZone(args));
        calendar.set(year, monthOfYear, dayOfMonth, 0, 0, 0);
        long timestamp = Math.min(Math.max(calendar.getTimeInMillis(), minDate), maxDate);
        calendar.setTimeInMillis(timestamp);
        if (datePicker.getYear() != calendar.get(Calendar.YEAR) || datePicker.getMonth() != calendar.get(Calendar.MONTH) || datePicker.getDayOfMonth() != calendar.get(Calendar.DAY_OF_MONTH)) {
          datePicker.updateDate(calendar.get(Calendar.YEAR), calendar.get(Calendar.MONTH), calendar.get(Calendar.DAY_OF_MONTH));
        }
      });
    }

    if (args.containsKey(RNConstants.ARG_TESTID)) {
      datePicker.setTag(args.getString(RNConstants.ARG_TESTID));
    }

    return dialog;
  }

  // Parallax: DatePicker reads setMinDate / setMaxDate in the device's zone, while the bounds are
  // days of the args' zone (GMT from NativeUi): the same civil time, in the device's zone, so the
  // calendar offers exactly those days (it was off by the zone offset, then snapped back by the
  // date-changed clamp below).
  private static long inDeviceZone(long millis, Bundle args) {
    Calendar civil = Calendar.getInstance(Common.getTimeZone(args));
    civil.setTimeInMillis(millis);
    Calendar device = Calendar.getInstance();
    device.clear();
    device.set(
        civil.get(Calendar.YEAR),
        civil.get(Calendar.MONTH),
        civil.get(Calendar.DAY_OF_MONTH),
        civil.get(Calendar.HOUR_OF_DAY),
        civil.get(Calendar.MINUTE),
        civil.get(Calendar.SECOND));
    device.set(Calendar.MILLISECOND, civil.get(Calendar.MILLISECOND));
    return device.getTimeInMillis();
  }
}
