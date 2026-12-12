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
import io.github.xuckless.parallax.inlay.ComposeInlay
import io.github.xuckless.parallax.inlay.InlayTheme
import io.github.xuckless.parallax.inlay.inlayIcon

class FloatingButtonInlay(context: Context) : FloatingButtonInlayBase(context) {
    override val view = ComposeInlay(this) {
        InlayTheme(props.tint) {
            val press = { if (props.enabled) emitPressed() }
            val modifier =
                // Material's FAB has no disabled look: this is the alpha its other buttons use.
                Modifier.alpha(if (props.enabled) 1f else 0.38f)
                    .semantics {
                        if (props.label.isNotEmpty()) contentDescription = props.label
                        if (!props.enabled) disabled()
                    }
            if (props.title.isEmpty()) {
                FloatingActionButton(press, modifier) { Icon(inlayIcon(props.icon.path), contentDescription = null) }
            } else {
                ExtendedFloatingActionButton(
                    text = { Text(props.title, maxLines = 1) },
                    icon = { Icon(inlayIcon(props.icon.path), contentDescription = null) },
                    onClick = press,
                    modifier = modifier,
                )
            }
        }
    }
}
