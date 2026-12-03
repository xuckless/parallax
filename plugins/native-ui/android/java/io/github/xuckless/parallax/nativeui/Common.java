// Ported from react-native-datetimepicker/datetimepicker
// android/src/main/java/com/reactcommunity/rndatetimepicker/Common.java @ v9.3.0
// (1b015af0b88364fdab494060df249659ebfc4e5e). Copyright (c) 2019 React Native Community. MIT, see
// third_party/react-native-community/LICENSE-DATETIMEPICKER.
//
// Parallax changes: package; RNLog -> android.util.Log. Kept: getDisplayTime, getDisplayDate,
// getTimeZone, maxDateWithTimeZone, minDateWithTimeZone. Dropped: dismissDialog (fragments), the
// dialog button labels and colours (setButtonTitles, setButtonTextColor and their helpers),
// openYearDialog, combine, and the ReadableMap -> Bundle builders (create*Arguments: Rust's
// values reach NativeUi, which builds the Bundle). Ledger: third_party/react-native-community/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import android.os.Bundle;
import android.util.Log;
import java.util.Calendar;
import java.util.Locale;
import java.util.SimpleTimeZone;
import java.util.TimeZone;

public class Common {

  public static RNTimePickerDisplay getDisplayTime(Bundle args) {
    RNTimePickerDisplay display = RNTimePickerDisplay.DEFAULT;
    if (args != null && args.getString(RNConstants.ARG_DISPLAY, null) != null) {
      display = RNTimePickerDisplay.valueOf(args.getString(RNConstants.ARG_DISPLAY).toUpperCase(Locale.US));
    }
    return display;
  }

  public static RNDatePickerDisplay getDisplayDate(Bundle args) {
    RNDatePickerDisplay display = RNDatePickerDisplay.DEFAULT;
    if (args != null && args.getString(RNConstants.ARG_DISPLAY, null) != null) {
      display = RNDatePickerDisplay.valueOf(args.getString(RNConstants.ARG_DISPLAY).toUpperCase(Locale.US));
    }
    return display;
  }

  public static TimeZone getTimeZone(Bundle args) {
    if (args != null && args.containsKey(RNConstants.ARG_TZOFFSET_MINS)) {
      return new SimpleTimeZone((int)args.getLong(RNConstants.ARG_TZOFFSET_MINS) * 60 * 1000, "GMT");
    }

    if (args != null && args.containsKey(RNConstants.ARG_TZ_NAME)) {
      String timeZoneName = args.getString(RNConstants.ARG_TZ_NAME);
      if ("GMT".equals(timeZoneName)) {
        return TimeZone.getTimeZone("GMT");
      } else if (!"GMT".equals(TimeZone.getTimeZone(timeZoneName).getID())) {
        return TimeZone.getTimeZone(timeZoneName);
      }
      Log.w("RN-datetimepicker", "'" + timeZoneName + "' does not exist in TimeZone.getAvailableIDs(). Falling back to TimeZone.getDefault()=" + TimeZone.getDefault().getID());
    }

    return TimeZone.getDefault();
  }

  public static long maxDateWithTimeZone(Bundle args) {
    if (!args.containsKey(RNConstants.ARG_MAXDATE)) {
      return Long.MAX_VALUE;
    }

    Calendar maxDate = Calendar.getInstance(getTimeZone(args));
    maxDate.setTimeInMillis(args.getLong(RNConstants.ARG_MAXDATE));
    maxDate.set(Calendar.HOUR_OF_DAY, 23);
    maxDate.set(Calendar.MINUTE, 59);
    maxDate.set(Calendar.SECOND, 59);
    maxDate.set(Calendar.MILLISECOND, 999);
    return maxDate.getTimeInMillis();
  }

  public static long minDateWithTimeZone(Bundle args) {
    if (!args.containsKey(RNConstants.ARG_MINDATE)) {
      return Long.MIN_VALUE;
    }

    Calendar minDate = Calendar.getInstance(getTimeZone(args));
    minDate.setTimeInMillis(args.getLong(RNConstants.ARG_MINDATE));
    minDate.set(Calendar.HOUR_OF_DAY, 0);
    minDate.set(Calendar.MINUTE, 0);
    minDate.set(Calendar.SECOND, 0);
    minDate.set(Calendar.MILLISECOND, 0);
    return minDate.getTimeInMillis();
  }
}
