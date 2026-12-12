package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Slider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme
import kotlin.math.roundToInt

/** The track's width where nothing bounds it: Flutter's `_minPreferredTrackWidth` (material/slider.dart). */
private val MIN_TRACK = 144.dp

class SliderInlay(context: Context) : SliderInlayBase(context) {
    private var shown by mutableDoubleStateOf(0.0)

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) {
            val min = props.minValue
            val max = maxOf(props.maxValue, min)
            Slider(
                value = shown.coerceIn(min, max).toFloat(),
                onValueChange = {
                    val next = onStep(it.toDouble()).coerceIn(min, max)
                    if (next != shown) {
                        shown = next
                        sendValueChangedEvent(next)
                    }
                },
                modifier = Modifier.widthIn(min = MIN_TRACK),
                enabled = props.enabled,
                valueRange = min.toFloat()..max.toFloat(),
                // Material counts the stops between the ends.
                steps = if (props.step > 0) (((max - min) / props.step).roundToInt() - 1).coerceAtLeast(0) else 0,
                onValueChangeFinished = { sendValueChangeFinishedEvent(shown) },
            )
        }
    }

    override fun setValue(value: Double) {
        shown = value
    }

    /** The nearest stop, without the rounding of Material's 32-bit values. */
    private fun onStep(value: Double): Double =
        if (props.step > 0) props.minValue + Math.rint((value - props.minValue) / props.step) * props.step else value
}
