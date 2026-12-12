package io.github.xuckless.parallax.chrome

import android.content.Context
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.semantics
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme
import io.github.xuckless.parallax.inlay.strokedSvgPath

class FloatingActionButtonInlay(context: Context) : FloatingActionButtonInlayBase(context) {
    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) {
            val press = { if (props.enabled) sendPressedEvent() }
            val modifier =
                // Material's FAB has no disabled look: this is the alpha its other buttons use.
                Modifier.alpha(if (props.enabled) 1f else 0.38f)
                    .semantics {
                        if (props.accessibilityLabel.isNotEmpty()) contentDescription = props.accessibilityLabel
                        if (!props.enabled) disabled()
                    }
            if (props.title.isEmpty()) {
                FloatingActionButton(press, modifier) {
                    Icon(strokedSvgPath(props.icon.svgPath), contentDescription = null)
                }
            } else {
                ExtendedFloatingActionButton(
                    text = { Text(props.title, maxLines = 1) },
                    icon = { Icon(strokedSvgPath(props.icon.svgPath), contentDescription = null) },
                    onClick = press,
                    modifier = modifier,
                )
            }
        }
    }
}
