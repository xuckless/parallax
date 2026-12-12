package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.style.TextOverflow
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme
import io.github.xuckless.parallax.inlay.strokedSvgPath

private const val CHEVRON_DOWN = "m6 9 6 6 6-6"
private const val CHECK = "M20 6 9 17l-5-5"

class MenuButtonInlay(context: Context) : MenuButtonInlayBase(context) {
    // Its menu is a popup.
    override val staysInActivityWindow: Boolean get() = true

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme {
            // Remembered, so a pooled view comes back with its menu closed.
            var open by remember { mutableStateOf(false) }
            Box {
                FilledTonalButton(onClick = { open = true }, enabled = props.enabled) {
                    props.icon?.let {
                        Icon(strokedSvgPath(it.svgPath), contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
                        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                    }
                    if (props.title.isNotEmpty()) {
                        Text(props.title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                    }
                    Icon(strokedSvgPath(CHEVRON_DOWN), contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
                }
                DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                    val error = MaterialTheme.colorScheme.error
                    for (item in props.items) {
                        DropdownMenuItem(
                            text = { Text(item.title) },
                            onClick = {
                                open = false
                                sendItemChosenEvent(item.id)
                            },
                            modifier =
                                if (item.checked) Modifier.semantics { toggleableState = ToggleableState.On } else Modifier,
                            leadingIcon = item.icon?.let { icon ->
                                { Icon(strokedSvgPath(icon.svgPath), contentDescription = null) }
                            },
                            trailingIcon =
                                if (item.checked) ({ Icon(strokedSvgPath(CHECK), contentDescription = null) }) else null,
                            enabled = item.enabled,
                            colors =
                                if (item.destructive) {
                                    MenuDefaults.itemColors(textColor = error, leadingIconColor = error)
                                } else {
                                    MenuDefaults.itemColors()
                                },
                        )
                    }
                }
            }
        }
    }
}
