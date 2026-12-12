package io.github.xuckless.parallax.chrome

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme

/**
 * Material's floating toolbar, one per group. Its component (HorizontalFloatingToolbar) is not in the stable Material 3
 * the Compose BOM gives yet: this is its shape from its tokens (FloatingToolbarTokens: 64 high, 8 in, round,
 * surfaceContainer). No shadow: GPUI's hole ends at the view.
 */
class ToolbarInlay(context: Context) : ToolbarInlayBase(context) {
    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (group in props.itemGroups) {
                    val scheme = MaterialTheme.colorScheme
                    Surface(
                        shape = CircleShape,
                        color = if (group.accentFilled) scheme.primary else scheme.surfaceContainer,
                    ) {
                        Row(
                            Modifier.height(64.dp).padding(horizontal = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            for (item in group.items) {
                                val press = { sendItemPressedEvent(item.id) }
                                if (item.icon == null) {
                                    val color = LocalContentColor.current
                                    TextButton(
                                        press,
                                        enabled = item.enabled,
                                        colors = ButtonDefaults.textButtonColors(contentColor = color),
                                    ) {
                                        Text(item.title, maxLines = 1)
                                    }
                                } else {
                                    IconButton(press, enabled = item.enabled) { ItemIcon(item, label = item.title) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
