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
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme
import io.github.xuckless.parallax.inlay.strokedSvgPath

class SegmentedControlInlay(context: Context) : SegmentedControlInlayBase(context) {
    private var shown by mutableIntStateOf(0)

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) {
            SingleChoiceSegmentedButtonRow {
                props.segments.forEachIndexed { index, segment ->
                    SegmentedButton(
                        selected = index == shown,
                        onClick = {
                            if (index != shown) {
                                shown = index
                                sendSelectedIndexChangedEvent(index)
                            }
                        },
                        shape = SegmentedButtonDefaults.itemShape(index, props.segments.size),
                        enabled = props.enabled,
                        // Material's: the check on the chosen one, the app's icon on the others.
                        icon = {
                            SegmentedButtonDefaults.Icon(
                                active = index == shown,
                                inactiveContent =
                                    segment.icon?.let { icon ->
                                        {
                                            Icon(
                                                strokedSvgPath(icon.svgPath),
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

    override fun setSelectedIndex(selectedIndex: Int) {
        shown = selectedIndex
    }
}
