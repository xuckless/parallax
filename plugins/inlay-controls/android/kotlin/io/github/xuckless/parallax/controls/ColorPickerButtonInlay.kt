package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme

/** Android has no colour picker of its own: the swatch opens an HSV one in Material's dialog. */
class ColorPickerButtonInlay(context: Context) : ColorPickerButtonInlayBase(context) {
    /** ARGB. */
    private var shown by mutableIntStateOf(0)

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme {
            var open by remember { mutableStateOf(false) }
            Surface(
                onClick = { open = true },
                // Material's alpha for what is disabled.
                modifier = Modifier.size(32.dp).alpha(if (props.enabled) 1f else 0.38f),
                enabled = props.enabled,
                shape = CircleShape,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
            ) {
                Canvas(Modifier.size(32.dp)) {
                    drawCheckeredBackground()
                    drawRect(Color(shown))
                }
            }
            if (open) Picker { open = false }
        }
    }

    @Composable
    private fun Picker(onDismissRequest: () -> Unit) {
        var picked by remember { mutableStateOf(HsvColor.from(Color(shown))) }
        AlertDialog(
            onDismissRequest = onDismissRequest,
            confirmButton = {
                TextButton(
                    onClick = {
                        val opaque = if (props.allowOpacity) picked else picked.copy(alpha = 1f)
                        val next = opaque.toColor().toArgb()
                        if (next != shown) {
                            shown = next
                            sendColorChangedEvent(next)
                        }
                        onDismissRequest()
                    },
                ) {
                    Text(stringResource(android.R.string.ok))
                }
            },
            dismissButton = { TextButton(onClick = onDismissRequest) { Text(stringResource(android.R.string.cancel)) } },
            text = {
                ClassicColorPicker(
                    modifier = Modifier.fillMaxWidth().height(280.dp),
                    color = picked,
                    showAlphaBar = props.allowOpacity,
                    onColorChanged = { picked = it },
                )
            },
        )
    }

    override fun setColor(color: Int) {
        shown = color
    }
}
