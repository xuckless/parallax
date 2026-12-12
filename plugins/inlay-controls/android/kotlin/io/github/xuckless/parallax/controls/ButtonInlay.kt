package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme
import io.github.xuckless.parallax.inlay.strokedSvgPath

class ButtonInlay(context: Context) : ButtonInlayBase(context) {
    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) {
            when (props.role) {
                ButtonRole.Normal -> Labelled()
                ButtonRole.Destructive -> Destructive { Labelled() }
            }
        }
    }

    @Composable
    private fun Labelled() {
        val style = props.style
        Button(
            // Busy: it keeps its colours and takes no second press.
            onClick = { if (!props.showSpinner) sendPressedEvent() },
            enabled = props.enabled,
            // Each style is Material's button of that name, in this one's colours.
            colors =
                when (style) {
                    ButtonStyle.Filled -> ButtonDefaults.buttonColors()
                    ButtonStyle.Tonal, ButtonStyle.Glass -> ButtonDefaults.filledTonalButtonColors()
                    ButtonStyle.Bordered -> ButtonDefaults.outlinedButtonColors()
                    ButtonStyle.Plain -> ButtonDefaults.textButtonColors()
                },
            border = if (style == ButtonStyle.Bordered) ButtonDefaults.outlinedButtonBorder(props.enabled) else null,
            contentPadding =
                if (style == ButtonStyle.Plain) ButtonDefaults.TextButtonContentPadding else ButtonDefaults.ContentPadding,
        ) {
            val icon = props.icon
            when {
                props.showSpinner ->
                    CircularProgressIndicator(
                        Modifier.size(ButtonDefaults.IconSize),
                        color = LocalContentColor.current,
                        strokeWidth = 2.dp,
                    )
                icon != null ->
                    Icon(strokedSvgPath(icon.svgPath), contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
            }
            if (props.title.isNotEmpty()) {
                if (props.showSpinner || icon != null) Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                Text(props.title, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** The scheme's error colours in the accent's roles. */
@Composable
internal fun Destructive(content: @Composable () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    MaterialTheme(
        colorScheme =
            scheme.copy(
                primary = scheme.error,
                onPrimary = scheme.onError,
                secondaryContainer = scheme.errorContainer,
                onSecondaryContainer = scheme.onErrorContainer,
                onSurfaceVariant = scheme.error,
            ),
        content = content,
    )
}
