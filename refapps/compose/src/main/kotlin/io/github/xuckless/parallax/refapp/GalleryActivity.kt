// The Compose reference app's Gallery (docs/refapps.md): Jetpack Compose Material 3's widgets in the rows of
// examples/widgets' Gallery (src/gallery.rs), each under the same id as its test tag, which uiautomator reports as
// the resource id, so scripts/presets-checks.py crops both apps the same way. Our own code, Apache-2.0. Baseline
// Material 3 colours (no dynamic colour), light or dark by the `appearance` extra (`am start --es appearance dark`); the `page` extra picks a catalogue
// page (Catalogue.kt), the Gallery by default.
package io.github.xuckless.parallax.refapp

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.selection.triStateToggleable
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp

class GalleryActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val dark = intent.getStringExtra("appearance") == "dark"
        setContent {
            MaterialTheme(colorScheme = if (dark) darkColorScheme() else lightColorScheme()) {
                Surface(Modifier.fillMaxSize()) { (PAGES[intent.getStringExtra("page")] ?: PAGES.getValue("gallery"))() }
            }
        }
    }
}

/** The Gallery's rows, in its order and with its ids (examples/widgets/src/gallery.rs). */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun Gallery() {
    val gap = Arrangement.spacedBy(16.dp)
    Column(
        Modifier
            .semantics { testTagsAsResourceId = true }
            .testTag("screen-gallery")
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(16.dp),
        verticalArrangement = gap,
    ) {
        FlowRow(horizontalArrangement = gap, verticalArrangement = gap) {
            Button(onClick = {}, Modifier.testTag("gallery-button-primary")) { Text("Primary") }
            FilledTonalButton(onClick = {}, Modifier.testTag("gallery-button-secondary")) { Text("Secondary") }
            OutlinedButton(onClick = {}, Modifier.testTag("gallery-button-outline")) { Text("Outline") }
            TextButton(onClick = {}, Modifier.testTag("gallery-button-ghost")) { Text("Ghost") }
            Button(
                onClick = {},
                Modifier.testTag("gallery-button-danger"),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.error,
                    contentColor = MaterialTheme.colorScheme.onError,
                ),
            ) { Text("Danger") }
            Button(onClick = {}, Modifier.testTag("gallery-button-disabled"), enabled = false) { Text("Disabled") }
        }
        FlowRow(horizontalArrangement = gap, verticalArrangement = gap) {
            Labelled("gallery-switch-off", "Off", Role.Switch, on = false) { Switch(checked = false, onCheckedChange = null) }
            Labelled("gallery-switch-on", "On", Role.Switch, on = true) { Switch(checked = true, onCheckedChange = null) }
            Labelled("gallery-switch-disabled", "Disabled", Role.Switch, on = true, enabled = false) {
                Switch(checked = true, onCheckedChange = null, enabled = false)
            }
        }
        FlowRow(horizontalArrangement = gap, verticalArrangement = gap) {
            Labelled("gallery-checkbox-unchecked", "Unchecked", Role.Checkbox, on = false) {
                Checkbox(checked = false, onCheckedChange = null)
            }
            Labelled("gallery-checkbox-checked", "Checked", Role.Checkbox, on = true) {
                Checkbox(checked = true, onCheckedChange = null)
            }
            Row(
                Modifier
                    .testTag("gallery-checkbox-mixed")
                    .triStateToggleable(state = ToggleableState.Indeterminate, onClick = {}, role = Role.Checkbox),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TriStateCheckbox(state = ToggleableState.Indeterminate, onClick = null)
                Text("Mixed")
            }
            Labelled("gallery-checkbox-disabled", "Disabled", Role.Checkbox, on = true, enabled = false) {
                Checkbox(checked = true, onCheckedChange = null, enabled = false)
            }
        }
        Column(Modifier.testTag("gallery-radio"), verticalArrangement = gap) {
            listOf("gallery-radio-a" to "First", "gallery-radio-b" to "Second").forEachIndexed { index, (id, label) ->
                Row(
                    Modifier
                        .testTag(id)
                        .selectable(selected = index == 0, onClick = {}, role = Role.RadioButton),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(selected = index == 0, onClick = null)
                    Text(label)
                }
            }
        }
        Slider(value = 0.4f, onValueChange = {}, Modifier.fillMaxWidth().testTag("gallery-slider"))
        LinearProgressIndicator(progress = { 0.6f }, Modifier.fillMaxWidth().testTag("gallery-progress"))
    }
}

/** A switch or check box with its label after it, the whole row one toggleable node (as the Gallery's). */
@Composable
fun Labelled(id: String, label: String, role: Role, on: Boolean, enabled: Boolean = true, control: @Composable () -> Unit) {
    Row(
        Modifier
            .testTag(id)
            .toggleable(value = on, enabled = enabled, role = role, onValueChange = {}),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        control()
        Text(label)
    }
}
