// Ported from expo/expo packages/expo-ui/android/src/main/java/expo/modules/ui/DatePickerView.kt
// @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see
// third_party/expo/LICENSE. Kept: toUtcDayMillis, rememberSelectableDates, rememberDatePickerYearRange,
// ApplyDatePickerDialogKeyboardBehavior, the date and time dialogs and the inline pickers. Changed: the pickers start
// from the inlay's value and report a change only when the value differs from the one shown.
package io.github.xuckless.parallax.controls

import android.content.Context
import android.text.format.DateFormat
import android.util.Size
import android.view.WindowManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DatePickerState
import androidx.compose.material3.DisplayMode
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerLayoutType
import androidx.compose.material3.TimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogWindowProvider
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.SizeLimits
import io.github.xuckless.parallax.inlay.InlayMaterialTheme
import java.util.Calendar
import java.util.Date
import java.util.TimeZone
import kotlin.math.roundToInt

/** What a mode picks. */
private class Parts(val date: Boolean, val time: Boolean)

/** To add a mode: its row. */
private val MODES =
    mapOf(
        DatePickerComponents.Date to Parts(date = true, time = false),
        DatePickerComponents.Time to Parts(date = false, time = true),
        DatePickerComponents.DateAndTime to Parts(date = true, time = true),
    )

/** The calendar's width where nothing bounds it, in dp: Material's least (DatePickerModalTokens.ContainerWidth). */
private const val CALENDAR_WIDTH = 360

/** Which of the compact field's dialogs is up. */
private enum class Open { None, Date, Time }

@OptIn(ExperimentalMaterial3Api::class)
class DatePickerInlay(context: Context) : DatePickerInlayBase(context) {
    /** Milliseconds since 1970, UTC. */
    private var value by mutableLongStateOf(0L)

    // The calendar's buttons have tooltips, which are popups.
    override val staysInActivityWindow: Boolean get() = true

    private val min: Long? get() = props.minUnixSeconds?.toMillis()
    private val max: Long? get() = props.maxUnixSeconds?.toMillis()

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme {
            val parts = MODES.getValue(props.displayedComponents)
            when (props.style) {
                DatePickerStyle.Compact -> Compact(parts)
                DatePickerStyle.Inline ->
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        if (parts.date) InlineDate()
                        if (parts.time) InlineTime()
                    }
            }
        }
    }

    override fun setUnixSeconds(unixSeconds: Double) {
        this.value = unixSeconds.toMillis()
    }

    /** The calendar pages sideways, and Compose throws for a sideways scroller without a width limit (in a GPUI row). */
    override fun measure(limits: SizeLimits): Size {
        if (props.style != DatePickerStyle.Inline) return super.measure(limits)
        val calendar = (CALENDAR_WIDTH * context.resources.displayMetrics.density).roundToInt()
        return super.measure(SizeLimits(limits.width ?: calendar, limits.height))
    }

    /** The person's pick, kept between `min` and `max`. */
    private fun pick(millis: Long) {
        // Not a pick: the pickers repeat the value they were given, which may lie outside the limits.
        if (millis == value) return
        val next = millis.coerceAtMost(max ?: Long.MAX_VALUE).coerceAtLeast(min ?: Long.MIN_VALUE)
        if (next == value) return
        value = next
        sendDateChangedEvent(next / 1000.0)
    }

    @Composable
    private fun Compact(parts: Parts) {
        var open by remember { mutableStateOf(Open.None) }
        val context = LocalContext.current
        val date = Date(value)
        // Where both don't fit the width, the time goes under the date: a row would squeeze its text away.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (parts.date) {
                FilledTonalButton(onClick = { open = Open.Date }, enabled = props.enabled) {
                    Text(DateFormat.getMediumDateFormat(context).format(date), maxLines = 1)
                }
            }
            if (parts.time) {
                FilledTonalButton(onClick = { open = Open.Time }, enabled = props.enabled) {
                    Text(DateFormat.getTimeFormat(context).format(date), maxLines = 1)
                }
            }
        }
        when (open) {
            Open.None -> {}
            Open.Date -> DateDialog { open = Open.None }
            Open.Time -> TimeDialog { open = Open.None }
        }
    }

    @Composable
    private fun rememberDateState(): DatePickerState {
        val locale = LocalConfiguration.current.locales[0]
        val selectableDates = rememberSelectableDates(min, max, props.enabled)
        val yearRange = rememberDatePickerYearRange(min, max, value)
        return remember(locale, selectableDates, yearRange) {
            DatePickerState(
                locale = locale,
                initialSelectedDateMillis = toUtcDayMillis(value),
                yearRange = yearRange,
                selectableDates = selectableDates,
            )
        }
    }

    @Composable
    private fun rememberTimeState(): TimePickerState {
        val is24Hour = DateFormat.is24HourFormat(LocalContext.current)
        return remember(is24Hour) {
            val (hour, minute) = timeOf(value)
            TimePickerState(initialHour = hour, initialMinute = minute, is24Hour = is24Hour)
        }
    }

    @Composable
    private fun DateDialog(onDismissRequest: () -> Unit) {
        val state = rememberDateState()
        DatePickerDialog(
            onDismissRequest = onDismissRequest,
            confirmButton = {
                TextButton(
                    onClick = {
                        state.selectedDateMillis?.let { pick(withDay(value, it)) }
                        onDismissRequest()
                    },
                    enabled = state.selectedDateMillis != null,
                ) {
                    Text(stringResource(android.R.string.ok))
                }
            },
            dismissButton = { TextButton(onClick = onDismissRequest) { Text(stringResource(android.R.string.cancel)) } },
        ) {
            ApplyDatePickerDialogKeyboardBehavior(state.displayMode)
            DatePicker(
                state = state,
                modifier =
                    if (state.displayMode == DisplayMode.Picker) {
                        Modifier.wrapContentHeight(align = Alignment.Top, unbounded = true)
                    } else {
                        Modifier
                    },
            )
        }
    }

    @Composable
    private fun TimeDialog(onDismissRequest: () -> Unit) {
        val state = rememberTimeState()
        AlertDialog(
            onDismissRequest = onDismissRequest,
            confirmButton = {
                TextButton(
                    onClick = {
                        pick(withTime(value, state.hour, state.minute))
                        onDismissRequest()
                    },
                ) {
                    Text(stringResource(android.R.string.ok))
                }
            },
            dismissButton = { TextButton(onClick = onDismissRequest) { Text(stringResource(android.R.string.cancel)) } },
            text = { TimePicker(state = state, layoutType = TimePickerLayoutType.Vertical) },
        )
    }

    /** The app's value moves the picker, then the picker's selection moves the value: equal ones stop there. */
    @Composable
    private fun InlineDate() {
        val state = rememberDateState()
        LaunchedEffect(state, value) {
            val day = toUtcDayMillis(value)
            if (state.selectedDateMillis != day) {
                state.selectedDateMillis = day
                state.displayedMonthMillis = day
            }
        }
        LaunchedEffect(state, state.selectedDateMillis) {
            state.selectedDateMillis?.let { pick(withDay(value, it)) }
        }
        DatePicker(state = state)
    }

    @Composable
    private fun InlineTime() {
        val state = rememberTimeState()
        // The value the dial was last set to: one from the app moves the dial, the dial moves any other.
        var shown by remember(state) { mutableLongStateOf(value) }
        // One effect for both ways: a time the limits refuse (or any, disabled) goes back to the value's.
        LaunchedEffect(state, value, state.hour, state.minute) {
            if (props.enabled && shown == value) pick(withTime(value, state.hour, state.minute))
            shown = value
            val (hour, minute) = timeOf(value)
            state.hour = hour
            state.minute = minute
        }
        TimePicker(state = state, layoutType = TimePickerLayoutType.Vertical)
    }
}

private fun Double.toMillis(): Long = (this * 1000).toLong()

/** Midnight, UTC, of the day `localMillis` falls on where the person is: what Material's picker takes and gives. */
private fun toUtcDayMillis(localMillis: Long): Long {
    val cal = Calendar.getInstance()
    cal.timeInMillis = localMillis
    val utcCal = Calendar.getInstance(TimeZone.getTimeZone("UTC"))
    utcCal.set(cal.get(Calendar.YEAR), cal.get(Calendar.MONTH), cal.get(Calendar.DAY_OF_MONTH), 0, 0, 0)
    utcCal.set(Calendar.MILLISECOND, 0)
    return utcCal.timeInMillis
}

/** `localMillis` moved to the picker's day, its time of day kept. */
private fun withDay(localMillis: Long, utcDayMillis: Long): Long {
    val utcCal = Calendar.getInstance(TimeZone.getTimeZone("UTC"))
    utcCal.timeInMillis = utcDayMillis
    val cal = Calendar.getInstance()
    cal.timeInMillis = localMillis
    cal.set(utcCal.get(Calendar.YEAR), utcCal.get(Calendar.MONTH), utcCal.get(Calendar.DAY_OF_MONTH))
    return cal.timeInMillis
}

private fun timeOf(localMillis: Long): Pair<Int, Int> {
    val cal = Calendar.getInstance()
    cal.timeInMillis = localMillis
    return cal.get(Calendar.HOUR_OF_DAY) to cal.get(Calendar.MINUTE)
}

/** `localMillis` at another time of its day; the same time changes nothing, its seconds included. */
private fun withTime(localMillis: Long, hour: Int, minute: Int): Long {
    if (timeOf(localMillis) == hour to minute) return localMillis
    val cal = Calendar.getInstance()
    cal.timeInMillis = localMillis
    cal.set(Calendar.HOUR_OF_DAY, hour)
    cal.set(Calendar.MINUTE, minute)
    cal.set(Calendar.SECOND, 0)
    cal.set(Calendar.MILLISECOND, 0)
    return cal.timeInMillis
}

private fun yearOf(millis: Long): Int = Calendar.getInstance().apply { timeInMillis = millis }.get(Calendar.YEAR)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun rememberSelectableDates(start: Long?, end: Long?, enabled: Boolean): SelectableDates =
    remember(start, end, enabled) {
        val startUtcDayMillis = start?.let(::toUtcDayMillis)
        val endUtcDayMillis = end?.let(::toUtcDayMillis)
        val startYear = start?.let(::yearOf)
        val endYear = end?.let(::yearOf)
        object : SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long): Boolean =
                enabled &&
                    (startUtcDayMillis == null || utcTimeMillis >= startUtcDayMillis) &&
                    (endUtcDayMillis == null || utcTimeMillis <= endUtcDayMillis)

            override fun isSelectableYear(year: Int): Boolean =
                (startYear == null || year >= startYear) && (endYear == null || year <= endYear)
        }
    }

// `selectableDates` only greys out unselectable cells; the calendar's actual extent (months list, year grid, range
// content description) comes from `yearRange`. Derive it from min/max so the picker reflects the constraints instead
// of always spanning the 1900..2100 default. https://github.com/expo/expo/issues/47206
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun rememberDatePickerYearRange(start: Long?, end: Long?, initialDateMillis: Long): IntRange {
    // Keep the initially selected/displayed year inside the range so Material3 doesn't discard the selection.
    val initialYear = yearOf(initialDateMillis)
    return remember(start, end, initialYear) {
        val defaults = DatePickerDefaults.YearRange
        val startYear = start?.let(::yearOf) ?: defaults.first
        val endYear = end?.let(::yearOf) ?: defaults.last
        minOf(startYear, initialYear)..maxOf(endYear, initialYear)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ApplyDatePickerDialogKeyboardBehavior(displayMode: DisplayMode) {
    val view = LocalView.current
    val keyboardController = LocalSoftwareKeyboardController.current
    val originalSoftInputMode =
        remember(view) { (view.parent as? DialogWindowProvider)?.window?.attributes?.softInputMode }
    SideEffect {
        val window = (view.parent as? DialogWindowProvider)?.window ?: return@SideEffect
        if (displayMode == DisplayMode.Picker) {
            window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING)
            keyboardController?.hide()
        } else if (originalSoftInputMode != null) {
            window.setSoftInputMode(originalSoftInputMode)
        }
    }
}
