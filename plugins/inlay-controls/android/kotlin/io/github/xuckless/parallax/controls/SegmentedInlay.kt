package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import io.github.xuckless.parallax.inlay.ComposeInlay
import io.github.xuckless.parallax.inlay.InlayTheme
import io.github.xuckless.parallax.inlay.inlayIcon

class SegmentedInlay(context: Context) : SegmentedInlayBase(context) {
    private var shown by mutableIntStateOf(0)

    override val view = ComposeInlay(this) {
        InlayTheme(props.tint) {
            SingleChoiceSegmentedButtonRow {
                props.items.forEachIndexed { index, segment ->
                    SegmentedButton(
                        selected = index == shown,
                        onClick = {
                            if (index != shown) {
                                shown = index
                                emitChanged(index)
                            }
                        },
                        shape = SegmentedButtonDefaults.itemShape(index, props.items.size),
                        enabled = props.enabled,
                        // Material's: the check on the chosen one, the app's icon on the others.
                        icon = {
                            SegmentedButtonDefaults.Icon(
                                active = index == shown,
                                inactiveContent =
                                    segment.icon?.let { icon ->
                                        {
                                            Icon(
                                                inlayIcon(icon.path),
                                                contentDescription = null,
                                                Modifier.size(SegmentedButtonDefaults.IconSize),
                                            )
                                        }
                                    },
                            )
                        },
                        label = { Text(segment.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }
        }
    }

    override fun setSelected(selected: Int) {
        shown = selected
    }
}
