// What an Activity that shows inlays carries for them: the owners and the recomposer Compose looks for, and the
// prototypes that measure.
// Both live in the Activity's own window, so they go with it.
package io.github.xuckless.parallax.inlay

import android.app.Activity
import android.app.Application
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.compose.ui.platform.compositionContext
import androidx.compose.ui.platform.createLifecycleAwareWindowRecomposer
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.findViewTreeLifecycleOwner
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner

/**
 * What androidx's ComponentActivity is to the Compose in it, for an Activity that isn't one (ParallaxActivity is a
 * plain Activity): a lifecycle, which starts and stops recomposition, and a saved-state registry, empty because a
 * recreated Activity opens a new GPUI window.
 */
private class Owners(private val activity: Activity) :
    SavedStateRegistryOwner, Application.ActivityLifecycleCallbacks {
    override val lifecycle = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this).apply { performRestore(null) }
    override val savedStateRegistry: SavedStateRegistry get() = saved.savedStateRegistry

    init {
        // The callbacks before this one are missed: a visible window has resumed, or is about to say it paused.
        val visible = activity.window.decorView.windowVisibility == View.VISIBLE
        lifecycle.currentState = if (visible) Lifecycle.State.RESUMED else Lifecycle.State.CREATED
        activity.application.registerActivityLifecycleCallbacks(this)
    }

    private fun on(activity: Activity, event: Lifecycle.Event) {
        if (activity === this.activity) lifecycle.handleLifecycleEvent(event)
    }

    override fun onActivityCreated(activity: Activity, state: Bundle?) = on(activity, Lifecycle.Event.ON_CREATE)

    override fun onActivityStarted(activity: Activity) = on(activity, Lifecycle.Event.ON_START)

    override fun onActivityResumed(activity: Activity) = on(activity, Lifecycle.Event.ON_RESUME)

    override fun onActivityPaused(activity: Activity) = on(activity, Lifecycle.Event.ON_PAUSE)

    override fun onActivityStopped(activity: Activity) = on(activity, Lifecycle.Event.ON_STOP)

    override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) {}

    override fun onActivityDestroyed(activity: Activity) {
        on(activity, Lifecycle.Event.ON_DESTROY)
        if (activity === this.activity) activity.application.unregisterActivityLifecycleCallbacks(this)
    }
}

/**
 * This Activity, its window carrying owners (its own, a ComponentActivity's, or ours) and one recomposer. One, not
 * Compose's own per window: a scroll group may draw in a surface of its own (NativeViewGroup.java), which Android makes
 * a window, and a composition would end with the window it started in.
 */
internal fun Activity.owned(): Activity {
    val decor = window.decorView
    if (decor.findViewTreeLifecycleOwner() == null) {
        val owners = Owners(this)
        decor.setViewTreeLifecycleOwner(owners)
        decor.setViewTreeSavedStateRegistryOwner(owners)
    }
    if (decor.compositionContext == null) decor.compositionContext = decor.createLifecycleAwareWindowRecomposer()
    return this
}

/**
 * The views that only measure, by kind. In the window, because Compose composes nowhere else; never laid out, drawn,
 * touched or read.
 */
internal class Prototypes(activity: Activity) : FrameLayout(activity) {
    val inlays = HashMap<String, InlayView>()

    init {
        visibility = INVISIBLE
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        descendantFocusability = FOCUS_BLOCK_DESCENDANTS
    }

    fun add(kind: String, prototype: InlayView) {
        inlays[kind] = prototype
        addView(prototype.view)
    }

    override fun onMeasure(width: Int, height: Int) = setMeasuredDimension(0, 0)

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {}

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        inlays.values.forEach(InlayView::end)
        inlays.clear()
    }
}

internal fun Activity.prototypes(): Prototypes {
    val content = findViewById<ViewGroup>(android.R.id.content)
    for (index in 0 until content.childCount) {
        (content.getChildAt(index) as? Prototypes)?.let { return it }
    }
    return Prototypes(this).also { addContentView(it, ViewGroup.LayoutParams(0, 0)) }
}
