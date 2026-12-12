package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme
import io.github.xuckless.parallax.inlay.strokedSvgPath

/** Material has no stepper: two of its icon buttons in one pill, as UIStepper. The number is the app's to show. */
class StepperInlay(context: Context) : StepperInlayBase(context) {
    private var shown by mutableDoubleStateOf(0.0)

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme {
            Surface(shape = CircleShape, color = MaterialTheme.colorScheme.surfaceContainerHighest) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    // Screen readers know the signs' names in the person's language.
                    StepButton("M5 12h14", "−", -props.step)
                    VerticalDivider(Modifier.height(20.dp))
                    StepButton("M5 12h14M12 5v14", "+", props.step)
                }
            }
        }
    }

    @Composable
    private fun StepButton(icon: String, name: String, by: Double) {
        val next = (shown + by).coerceIn(props.minValue, maxOf(props.maxValue, props.minValue))
        IconButton(
            onClick = {
                shown = next
                sendValueChangedEvent(next)
            },
            enabled = props.enabled && next != shown,
        ) {
            Icon(strokedSvgPath(icon), contentDescription = name)
        }
    }

    override fun setValue(value: Double) {
        shown = value
    }
}
