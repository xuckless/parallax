// The island of a Compose page, over ParallaxView. Compiled into `cargo parallax build android --library` only
// (docs/native-islands-android.md).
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

/** Sends messages to an island that [ParallaxIsland] shows: remember one in the page and pass it in. */
class ParallaxIslandLink {
    internal var view: ParallaxView? = null
        set(view) {
            field = view
            if (view != null) {
                waiting.forEach { (name, json) -> view.send(name, json) }
                waiting.clear()
            }
        }

    /** Sent before the island was on the page. */
    private val waiting = mutableListOf<Pair<String, String>>()

    /** [json] is text the two apps agree on. */
    fun send(name: String, json: String = "") {
        view?.send(name, json) ?: waiting.add(name to json)
    }
}

/**
 * The island [name] of the Parallax app. Give it a size, as any content without one of its own; [poster] shows until
 * the island draws. Another [name] or [args] is another island, and one that leaves the composition ends: in a lazy
 * list, keep what must survive a scroll in the page.
 */
@Composable
fun ParallaxIsland(
    name: String,
    modifier: Modifier = Modifier,
    args: String = "",
    touch: ParallaxView.Touch = ParallaxView.Touch.PAGE,
    link: ParallaxIslandLink? = null,
    onMessage: (name: String, json: String) -> Unit = { _, _ -> },
    poster: @Composable () -> Unit = {},
) {
    // A preview has no Rust to load.
    if (LocalInspectionMode.current) {
        Box(modifier, propagateMinConstraints = true) { poster() }
        return
    }
    val heard by rememberUpdatedState(onMessage)
    key(name, args) {
        var phase by remember { mutableStateOf(ParallaxView.Phase.WAITING) }
        Box(modifier, propagateMinConstraints = true) {
            AndroidView(
                factory = { context ->
                    ParallaxView(context, name, args).apply {
                        setListener(object : ParallaxView.Listener {
                            override fun onMessage(name: String, json: String) = heard(name, json)

                            override fun onPhase(now: ParallaxView.Phase) {
                                phase = now
                            }
                        })
                    }
                },
                onRelease = { view ->
                    if (link?.view === view) link.view = null
                    view.close()
                },
                update = { view ->
                    view.setTouch(touch)
                    if (link != null && link.view !== view) link.view = view
                },
            )
            if (phase != ParallaxView.Phase.LIVE) poster()
        }
    }
}
