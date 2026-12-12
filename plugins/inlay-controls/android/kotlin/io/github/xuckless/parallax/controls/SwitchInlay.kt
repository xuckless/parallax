package io.github.xuckless.parallax.controls

import android.content.Context
import androidx.compose.material3.Switch
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.InlayMaterialTheme

class SwitchInlay(context: Context) : SwitchInlayBase(context) {
    private var shown by mutableStateOf(false)

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) {
            Switch(
                checked = shown,
                onCheckedChange = {
                    shown = it
                    sendToggledEvent(it)
                },
                enabled = props.enabled,
            )
        }
    }

    override fun setIsOn(isOn: Boolean) {
        shown = isOn
    }
}
