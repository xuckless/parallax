// Oracle rows from react-native-datetimepicker/datetimepicker example/e2e/detoxTest.spec.js @ v9.3.0
// (1b015af0b88364fdab494060df249659ebfc4e5e). Copyright (c) 2019 React Native Community. MIT, see
// third_party/react-native-community/LICENSE-DATETIMEPICKER.
//
// The library has no Android unit tests; its Detox end-to-end cases on Android become one row
// each here, named after the case, driving the ported dialogs on Robolectric instead of a device
// (the dialog's own buttons and pickers stand in for taps). The example's value
// 2021-11-13T01:00:00Z, read in GMT (as Parallax passes civil times). Kept, 9 of the Android
// cases: show date picker, date dismissed, date changes, show time picker, time unchanged
// (cancel), time changes, min/max (tomorrow but not yesterday), the 5-minute interval's 18 -> 20
// correction, and the dialog dismissed when its owner goes (the Activity's destruction, through
// NativeUi). Dropped: the IANA and offset time zone cases (Parallax passes GMT), the neutral
// button (not ported), the spinner swipe (no spinner), firstDayOfWeek (not exposed), the iOS
// cases. Parallax's own rows, marked: DateTime is the day, then the time; min and max in the
// device's zone; answers clamped to them; DateTime on a finishing Activity.
// Ledger: third_party/react-native-community/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.app.Activity;
import android.app.DatePickerDialog;
import android.app.Dialog;
import android.app.TimePickerDialog;
import android.content.DialogInterface;
import android.os.Bundle;
import android.widget.DatePicker;
import android.widget.TimePicker;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import io.github.xuckless.parallax.Activities;
import io.github.xuckless.parallax.ParallaxActivity;
import io.github.xuckless.parallax.ShadowSurfaceNatives;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.List;
import java.util.TimeZone;
import java.util.concurrent.TimeUnit;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowDialog;
import org.robolectric.shadows.ShadowLooper;

@RunWith(AndroidJUnit4.class)
@Config(shadows = {ShadowNativeUi.class, ShadowSurfaceNatives.class})
public class DateTimePickerTest {
  private static final long VALUE = utc("2021-11-13T01:00:00Z");

  private Activity activity;
  private final List<Bundle> results = new ArrayList<>();

  private static long utc(String at) {
    return Instant.parse(at).toEpochMilli();
  }

  private static Bundle args() {
    Bundle args = new Bundle();
    args.putLong(RNConstants.ARG_VALUE, VALUE);
    args.putString(RNConstants.ARG_TZ_NAME, "GMT");
    return args;
  }

  @Before
  public void setUp() {
    activity = Robolectric.buildActivity(Activity.class).setup().get();
    ShadowNativeUi.answers.clear();
  }

  private void tap(Dialog dialog, int button) {
    ((android.app.AlertDialog) dialog).getButton(button).performClick();
    ShadowLooper.idleMainLooper();
  }

  @Test
  public void shouldShowDatePickerAfterTappingDatePickerButton() {
    DatePickerDialog dialog = DatePickerModule.open(activity, args(), results::add);

    assertTrue(dialog.isShowing());
    assertTrue(dialog.getDatePicker().isShown());
  }

  @Test
  public void nothingShouldHappenIfDatePickerIsDismissedOrCancelled() {
    DatePickerDialog dialog = DatePickerModule.open(activity, args(), results::add);
    dialog.getDatePicker().updateDate(2021, 11, 2);

    tap(dialog, DialogInterface.BUTTON_NEGATIVE);

    assertEquals(1, results.size());
    assertEquals(RNConstants.ACTION_DISMISSED, results.get(0).getString("action"));
  }

  @Test
  public void shouldUpdateDateTimeTextWhenDateChanges() {
    DatePickerDialog dialog = DatePickerModule.open(activity, args(), results::add);
    dialog.getDatePicker().updateDate(2021, 10, 2);

    tap(dialog, DialogInterface.BUTTON_POSITIVE);

    assertEquals(1, results.size());
    assertEquals(RNConstants.ACTION_DATE_SET, results.get(0).getString("action"));
    assertEquals(utc("2021-11-02T01:00:00Z"), results.get(0).getLong("timestamp"));
  }

  @Test
  public void shouldShowTimePickerAfterTappingTimePickerButton() {
    TimePickerDialog dialog = TimePickerModule.open(activity, args(), results::add);

    assertTrue(dialog.isShowing());
    assertNotNull(timePicker(dialog));
  }

  @Test
  public void nothingShouldHappenIfTimeDoesNotChange() {
    TimePickerDialog dialog = TimePickerModule.open(activity, args(), results::add);
    dialog.updateTime(1, 22);

    tap(dialog, DialogInterface.BUTTON_NEGATIVE);

    assertEquals(1, results.size());
    assertEquals(RNConstants.ACTION_DISMISSED, results.get(0).getString("action"));
  }

  @Test
  public void shouldChangeTimeTextWhenTimeChanges() {
    TimePickerDialog dialog = TimePickerModule.open(activity, args(), results::add);
    dialog.updateTime(14, 44);

    tap(dialog, DialogInterface.BUTTON_POSITIVE);

    assertEquals(RNConstants.ACTION_TIME_SET, results.get(0).getString("action"));
    assertEquals(utc("2021-11-13T14:44:00Z"), results.get(0).getLong("timestamp"));
  }

  @Test
  public void shouldLetYouPickTomorrowButNotYesterdayWhenSettingMinMax() {
    Bundle args = args();
    args.putLong(RNConstants.ARG_MINDATE, VALUE);
    args.putLong(RNConstants.ARG_MAXDATE, utc("2021-11-14T01:00:00Z"));

    // Ensure you can't select yesterday
    DatePickerDialog dialog = DatePickerModule.open(activity, args, results::add);
    dialog.getDatePicker().updateDate(2021, 10, 12);
    tap(dialog, DialogInterface.BUTTON_POSITIVE);
    assertEquals(utc("2021-11-13T01:00:00Z"), results.get(0).getLong("timestamp"));

    // Ensure you can select tomorrow
    dialog = DatePickerModule.open(activity, args, results::add);
    dialog.getDatePicker().updateDate(2021, 10, 14);
    tap(dialog, DialogInterface.BUTTON_POSITIVE);
    assertEquals(utc("2021-11-14T01:00:00Z"), results.get(1).getLong("timestamp"));
  }

  @Test
  public void givenFiveMinuteIntervalClockPickerShouldCorrect18MinuteSelectionTo20MinuteOne() {
    Bundle args = args();
    args.putInt(RNConstants.ARG_INTERVAL, 5);
    args.putBoolean(RNConstants.ARG_IS24HOUR, true);
    TimePickerDialog dialog = TimePickerModule.open(activity, args, results::add);
    TimePicker picker = timePicker(dialog);
    picker.setHour(23);
    picker.setMinute(18);
    // The clock corrects the minutes after its 500 ms grace (correctEnteredMinutes).
    ShadowLooper.idleMainLooper(600, TimeUnit.MILLISECONDS);

    tap(dialog, DialogInterface.BUTTON_POSITIVE);

    assertEquals(utc("2021-11-13T23:20:00Z"), results.get(0).getLong("timestamp"));
  }

  @Test
  public void whenComponentUnmountsDialogIsDismissed() {
    ParallaxActivity host = Activities.parallaxActivity();
    assertTrue(NativeUi.pickDate(host, 7, NativeUi.MODE_DATE, VALUE, false, 0, false, 0, 1));
    Dialog dialog = ShadowDialog.getLatestDialog();
    assertTrue(dialog.isShowing());

    Activities.destroy(host);
    ShadowLooper.idleMainLooper();

    assertFalse(dialog.isShowing());
    assertEquals(List.of("cancelled 7"), ShadowNativeUi.answers);
  }

  // Parallax's own: DateTime shows the day, then the time of the chosen day.
  @Test
  public void dateTimeIsTheDayThenTheTime() {
    ParallaxActivity host = Activities.parallaxActivity();
    NativeUi.pickDate(host, 8, NativeUi.MODE_DATE_TIME, VALUE, false, 0, false, 0, 1);
    DatePickerDialog date = (DatePickerDialog) ShadowDialog.getLatestDialog();
    date.getDatePicker().updateDate(2021, 11, 24);
    tap(date, DialogInterface.BUTTON_POSITIVE);
    TimePickerDialog time = (TimePickerDialog) ShadowDialog.getLatestDialog();
    time.updateTime(18, 5);
    tap(time, DialogInterface.BUTTON_POSITIVE);

    assertEquals(List.of("date 8 " + utc("2021-12-24T18:05:00Z")), ShadowNativeUi.answers);
  }

  // Correctness review nit: DatePicker reads min and max in the device's zone, so GMT bounds offered
  // the wrong days west of GMT (then snapped back by the date-changed clamp).
  @Test
  public void minAndMaxAreTheBoundsDaysInTheDeviceZone() {
    TimeZone device = TimeZone.getDefault();
    TimeZone.setDefault(TimeZone.getTimeZone("America/New_York"));
    try {
      Bundle args = args();
      args.putLong(RNConstants.ARG_MINDATE, VALUE);
      args.putLong(RNConstants.ARG_MAXDATE, utc("2021-11-14T01:00:00Z"));
      DatePicker picker = DatePickerModule.open(activity, args, results::add).getDatePicker();

      Calendar local = Calendar.getInstance();
      local.setTimeInMillis(picker.getMinDate());
      assertEquals("min day", 13, local.get(Calendar.DAY_OF_MONTH));
      local.setTimeInMillis(picker.getMaxDate());
      assertEquals("max day", 14, local.get(Calendar.DAY_OF_MONTH));
    } finally {
      TimeZone.setDefault(device);
    }
  }

  // Correctness review nit: min and max bounded only the date dialog's days, so a date keeping the
  // initial time of day, or any time, could answer outside them; every mode clamps its answer.
  @Test
  public void answersAreClampedToMinAndMax() {
    long min = utc("2021-11-13T05:00:00Z");
    long max = utc("2021-11-13T20:00:00Z");
    ParallaxActivity host = Activities.parallaxActivity();

    NativeUi.pickDate(host, 11, NativeUi.MODE_DATE, VALUE, true, min, true, max, 1);
    tap(ShadowDialog.getLatestDialog(), DialogInterface.BUTTON_POSITIVE);
    NativeUi.pickDate(host, 12, NativeUi.MODE_TIME, VALUE, true, min, true, max, 1);
    TimePickerDialog time = (TimePickerDialog) ShadowDialog.getLatestDialog();
    time.updateTime(23, 0);
    tap(time, DialogInterface.BUTTON_POSITIVE);

    assertEquals(List.of("date 11 " + min, "date 12 " + max), ShadowNativeUi.answers);
  }

  // Lead B3: the Activity finishing between the day and the time answers a dismissal instead of
  // opening the time dialog on it.
  @Test
  public void dateTimeOnAFinishingActivityIsCancelled() {
    ParallaxActivity host = Activities.parallaxActivity();
    NativeUi.pickDate(host, 13, NativeUi.MODE_DATE_TIME, VALUE, false, 0, false, 0, 1);
    Dialog date = ShadowDialog.getLatestDialog();
    host.finish();

    tap(date, DialogInterface.BUTTON_POSITIVE);

    assertEquals(List.of("cancelled 13"), ShadowNativeUi.answers);
    assertTrue("no time dialog", ShadowDialog.getLatestDialog() == date);
  }

  private static TimePicker timePicker(Dialog dialog) {
    int id = dialog.getContext().getResources().getIdentifier("timePicker", "id", "android");
    return dialog.findViewById(id);
  }
}
