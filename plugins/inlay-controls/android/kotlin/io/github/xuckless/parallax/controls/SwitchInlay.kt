package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.material3.Switch
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.xuckless.parallax.inlay.ComposeInlay
import io.github.xuckless.parallax.inlay.InlayTheme

class SwitchInlay(context: Context) : SwitchInlayBase(context) {
    private var shown by mutableStateOf(false)

    override val view = ComposeInlay(this) {
        InlayTheme(props.tint) {
            Switch(
                checked = shown,
                onCheckedChange = {
                    shown = it
                    emitChanged(it)
                },
                enabled = props.enabled,
            )
        }
    }

    override fun setOn(on: Boolean) {
        shown = on
    }
}
