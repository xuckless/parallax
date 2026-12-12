// The island of a Compose page, over ParallaxNativeIslandView. Compiled into `cargo parallax build android
// --native-islands-package` only (docs/native-islands-android.md).
package io.github.xuckless.parallax

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.viewinterop.AndroidView

/** Sends messages to an island that [ParallaxNativeIsland] shows: remember one in the page and pass it in. */
class ParallaxNativeIslandMessageSender {
    internal var view: ParallaxNativeIslandView? = null
        set(view) {
            field = view
            if (view != null) {
                waiting.forEach { (name, payloadJson) -> view.sendMessageToIsland(name, payloadJson) }
                waiting.clear()
            }
        }

    /** Sent before the island was on the page. */
    private val waiting = mutableListOf<Pair<String, String>>()

    /** [payloadJson] is text the two apps agree on. */
    fun sendMessageToIsland(name: String, payloadJson: String = "") {
        view?.sendMessageToIsland(name, payloadJson) ?: waiting.add(name to payloadJson)
    }
}

/**
 * The island [name] of the Parallax app. Give it a size, as any content without one of its own; [placeholder] shows
 * until the island draws. Another [name] or [argumentsJson] is another island, and one that leaves the composition
 * ends: in a lazy list, keep what must survive a scroll in the page.
 */
@Composable
fun ParallaxNativeIsland(
    name: String,
    modifier: Modifier = Modifier,
    argumentsJson: String = "",
    pointerInput: ParallaxNativeIslandView.PointerInput = ParallaxNativeIslandView.PointerInput.SHARED_WITH_PAGE,
    messageSender: ParallaxNativeIslandMessageSender? = null,
    onMessageFromIsland: (name: String, payloadJson: String) -> Unit = { _, _ -> },
    placeholder: @Composable () -> Unit = {},
) {
    // A preview has no Rust to load.
    if (LocalInspectionMode.current) {
        Box(modifier, propagateMinConstraints = true) { placeholder() }
        return
    }
    val heard by rememberUpdatedState(onMessageFromIsland)
    key(name, argumentsJson) {
        var state by remember { mutableStateOf(ParallaxNativeIslandView.DisplayState.PLACEHOLDER) }
        Box(modifier, propagateMinConstraints = true) {
            AndroidView(
                factory = { context ->
                    ParallaxNativeIslandView(context, name, argumentsJson).apply {
                        setIslandListener(object : ParallaxNativeIslandView.IslandListener {
                            override fun onMessageFromIsland(name: String, payloadJson: String) =
                                heard(name, payloadJson)

                            override fun onDisplayStateChange(now: ParallaxNativeIslandView.DisplayState) {
                                state = now
                            }
                        })
                    }
                },
                onRelease = { view ->
                    if (messageSender?.view === view) messageSender.view = null
                    view.closeIsland()
                },
                update = { view ->
                    view.setPointerInput(pointerInput)
                    if (messageSender != null && messageSender.view !== view) messageSender.view = view
                },
            )
            if (state != ParallaxNativeIslandView.DisplayState.ISLAND) placeholder()
        }
    }
}
