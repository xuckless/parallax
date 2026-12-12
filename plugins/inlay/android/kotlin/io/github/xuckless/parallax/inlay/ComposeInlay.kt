// Ported from expo/expo packages/expo-ui/android/src/main/java/expo/modules/ui/HostView.kt
// @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see
// third_party/expo/LICENSE: the content-matching layout, the size report (onSizeChanged, equal sizes dropped, posted
// out of Compose's measure pass, expo#47625).
// Ported from expo/exact host/android/canvas/src/main/java/dev/exact/canvas/NativeViewSizing.kt
// @ dab971559dfb6d46160f9fb068a512146c95b8cc. Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see
// third_party/exact/LICENSE: the preferred size at the width the view got, one report a frame, the last
// (InlayView.resized).
package io.github.xuckless.parallax.inlay

import android.annotation.SuppressLint
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReusableContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.AbstractComposeView
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntSize

/** A props change reruns everything that may read them: a static local's new value skips nothing under it. */
private val LocalRevision = staticCompositionLocalOf { 0 }

/**
 * The view of a kind written in Compose: `override val view = ComposeInlay(this) { … }`. The content runs again when
 * the inlay's props change, so it reads `props` directly; what the person changes in place (a switch's position) is
 * the kind's own `mutableStateOf`, which its setter sets.
 *
 * @param wraps the content sizes the view (`intrinsic` kinds). False: the content fills the room GPUI gives it.
 */
// Composition ends when the view leaves its window (the default strategy): an inlay's view is attached once, hidden
// and shown in place, and detached when it is destroyed.
@SuppressLint("ViewConstructor")
class ComposeInlay(
    private val inlay: InlayView,
    private val wraps: Boolean = true,
    private val content: @Composable () -> Unit,
) : AbstractComposeView(inlay.context) {
    private var revision by mutableIntStateOf(0)
    private var life by mutableIntStateOf(0)
    private var lastDispatchedContentSize: IntSize? = null

    // A view made ahead has no props to show yet.
    override val shouldCreateCompositionOnAttachedToWindow: Boolean get() = false

    /** New props. The first ones compose at once, so the view never shows a frame without them. */
    internal fun applied() {
        revision++
        if (isAttachedToWindow) createComposition()
    }

    /** Drops what the content remembers (a scroll, a running animation) and keeps its nodes, as lazy lists do. */
    internal fun renewed() {
        life++
        lastDispatchedContentSize = null
    }

    @Composable
    override fun Content() {
        ReusableContent(life) {
            CompositionLocalProvider(LocalRevision provides revision) {
                if (wraps) MatchContentsLayout(content) else content()
            }
        }
    }

    @Composable
    private fun MatchContentsLayout(content: @Composable () -> Unit) {
        Layout(
            content = {
                Box(Modifier.onSizeChanged(::dispatchOnLayoutContent), propagateMinConstraints = true) { content() }
            },
        ) { measurables, constraints ->
            // The width GPUI gave, the height the content wants at it.
            val contents = measurables.map { it.measure(constraints.copy(minHeight = 0, maxHeight = Constraints.Infinity)) }
            val contentWidth = contents.maxOfOrNull { it.width } ?: 0
            val contentHeight = contents.maxOfOrNull { it.height } ?: 0
            val height = contentHeight.coerceIn(constraints.minHeight, constraints.maxHeight)
            layout(contentWidth.coerceIn(constraints.minWidth, constraints.maxWidth), height) {
                contents.forEach { it.placeRelative(0, ((height - it.height) / 2).coerceAtLeast(0)) }
            }
        }
    }

    private fun dispatchOnLayoutContent(size: IntSize) {
        val before = lastDispatchedContentSize
        lastDispatchedContentSize = size
        // The first size and a size at another width are GPUI's doing.
        if (before?.width != size.width) return
        // onSizeChanged runs inside the measure pass. After it, a view GPUI has already given this height (its props
        // changed, and it was measured with them) has nothing to ask.
        post {
            if (lastDispatchedContentSize == size && size.height != height) inlay.resized(size.width, size.height)
        }
    }
}
