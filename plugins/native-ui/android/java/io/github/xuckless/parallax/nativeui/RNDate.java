// Ported from react-native-datetimepicker/datetimepicker
// android/src/main/java/com/reactcommunity/rndatetimepicker/RNDate.java @ v9.3.0
// (1b015af0b88364fdab494060df249659ebfc4e5e). Copyright (c) 2019 React Native Community. MIT, see
// third_party/react-native-community/LICENSE-DATETIMEPICKER.
//
// Parallax changes: package only. Ledger: third_party/react-native-community/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import java.util.Calendar;
import java.util.TimeZone;
import android.os.Bundle;

public class RNDate {
  private Calendar now;

  public RNDate(Bundle args) {
    now = Calendar.getInstance();

    if (args != null && args.containsKey(RNConstants.ARG_VALUE)) {
      now.setTimeInMillis((args.getLong(RNConstants.ARG_VALUE)));
    }


    now.setTimeZone(Common.getTimeZone(args));
  }

  public int year() { return now.get(Calendar.YEAR); }
  public int month() { return now.get(Calendar.MONTH); }
  public int day() { return now.get(Calendar.DAY_OF_MONTH); }
  public int hour() { return now.get(Calendar.HOUR_OF_DAY); }
  public int minute() { return now.get(Calendar.MINUTE); }
  public Long timestamp() { return now.getTimeInMillis(); }
}
