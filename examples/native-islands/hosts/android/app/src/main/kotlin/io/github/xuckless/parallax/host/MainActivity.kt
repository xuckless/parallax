// A Compose app that knows nothing of Parallax but its library: a scrolling page of native rows with two islands in it.
package io.github.xuckless.parallax.host

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import io.github.xuckless.parallax.ParallaxNativeIsland
import io.github.xuckless.parallax.ParallaxNativeIslandMessageSender

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { MaterialTheme { Surface(Modifier.fillMaxSize()) { Page() } } }
    }
}

@Composable
private fun Page() {
    var counted by remember { mutableStateOf("3") }
    var wifi by remember { mutableStateOf(true) }
    val counter = remember { ParallaxNativeIslandMessageSender() }

    // Not a lazy list: that ends an island, with what it holds, once it has scrolled off.
    Column(
        Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("Native page", style = MaterialTheme.typography.headlineLarge)
        Rows(1..6)
        ParallaxNativeIsland(
            name = "counter",
            modifier = Modifier.fillMaxWidth().height(160.dp).clip(RoundedCornerShape(16.dp)),
            argumentsJson = """{"from": 3}""",
            messageSender = counter,
            onMessageFromIsland = { name, payloadJson -> if (name == "count") counted = payloadJson },
        ) { Waiting() }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("The island counted to $counted", Modifier.weight(1f))
            Button(onClick = { counter.sendMessageToIsland("reset") }) { Text("Reset it") }
        }
        Rows(7..14)
        ParallaxNativeIsland(
            name = "settings",
            modifier = Modifier.fillMaxWidth().height(120.dp),
            onMessageFromIsland = { name, payloadJson -> if (name == "wifi") wifi = payloadJson == "true" },
        ) { Waiting() }
        Text(if (wifi) "The island's switch is on" else "The island's switch is off")
        Rows(15..40)
    }
}

@Composable
private fun Rows(numbers: IntRange) {
    for (number in numbers) {
        Surface(
            Modifier.fillMaxWidth().height(56.dp),
            shape = RoundedCornerShape(12.dp),
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
        ) {
            Box(Modifier.padding(horizontal = 16.dp), Alignment.CenterStart) { Text("Native row $number") }
        }
    }
}

/** What shows until an island draws. */
@Composable
private fun Waiting() {
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surfaceContainer) {
        Box(contentAlignment = Alignment.Center) { CircularProgressIndicator() }
    }
}
