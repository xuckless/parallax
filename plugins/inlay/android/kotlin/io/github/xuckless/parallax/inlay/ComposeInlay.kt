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
import android.app.Activity
import android.content.res.Configuration
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReusableContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.AbstractComposeView
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.compose.ui.platform.compositionContext
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntSize
import androidx.lifecycle.findViewTreeLifecycleOwner
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.findViewTreeSavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import io.github.xuckless.parallax.StaysInWindow

/** A props change reruns everything that may read them: a static local's new value skips nothing under it. */
private val LocalRevision = staticCompositionLocalOf { 0 }

/** The composition ends with the inlay (InlayView.end), so it lives through a move to a scroll group and back. */
private object DisposeWithInlay : ViewCompositionStrategy {
    override fun installFor(view: AbstractComposeView): () -> Unit = {}
}

/**
 * The view of a kind written in Compose: `override val view = ComposeInlay(this) { … }`. The content runs again when
 * the inlay's props change, so it reads `props` directly; what the person changes in place (a switch's position) is
 * the kind's own `mutableStateOf`, which its setter sets.
 *
 * @param wraps the content sizes the view (`intrinsic` kinds). False: the content fills the room GPUI gives it.
 */
@SuppressLint("ViewConstructor")
class ComposeInlay(
    private val inlay: InlayView,
    private val wraps: Boolean = true,
    private val content: @Composable () -> Unit,
) : AbstractComposeView(inlay.context), StaysInWindow {
    private var revision by mutableIntStateOf(0)
    private var life by mutableIntStateOf(0)
    /** The app's light or dark, which may not be the phone's; null follows the phone. */
    internal var dark by mutableStateOf<Boolean?>(null)
    private var lastDispatchedContentSize: IntSize? = null

    init {
        // On the view itself, since a scroll group's surface is a window without the Activity's owners above it.
        val decor = (inlay.context as Activity).window.decorView
        setViewTreeLifecycleOwner(decor.findViewTreeLifecycleOwner())
        setViewTreeSavedStateRegistryOwner(decor.findViewTreeSavedStateRegistryOwner())
        setParentCompositionContext(decor.compositionContext)
        setViewCompositionStrategy(DisposeWithInlay)
    }

    override fun staysInWindow(): Boolean = inlay.staysInWindow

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
            CompositionLocalProvider(LocalRevision provides revision, LocalConfiguration provides configuration()) {
                if (wraps) MatchContentsLayout(content) else content()
            }
        }
    }

    /** What `isSystemInDarkTheme` reads, for Material's dialogs and pickers as for the kind itself. */
    @Composable
    private fun configuration(): Configuration {
        val phone = LocalConfiguration.current
        return remember(phone, dark) {
            val night = when (dark) {
                null -> return@remember phone
                true -> Configuration.UI_MODE_NIGHT_YES
                false -> Configuration.UI_MODE_NIGHT_NO
            }
            Configuration(phone).apply { uiMode = (uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or night }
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
