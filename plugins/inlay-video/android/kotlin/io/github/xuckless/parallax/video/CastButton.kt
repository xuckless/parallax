// The controls' Cast button, for an Activity that is neither a FragmentActivity nor AppCompat's.
//
// Ported from AndroidX's media3/media3-cast/src/main/java/androidx/media3/cast/MediaRouteButtonViewProvider.java @ 1.9.4
// and mediarouter/mediarouter/src/main/java/androidx/mediarouter/app/MediaRouteButton.java (`showDialogForType`) @ 1.8.1.
// Copyright 2025 and 2013 The Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
package io.github.xuckless.parallax.video

import android.content.Context
import android.view.ContextThemeWrapper
import android.view.View
import android.view.ViewGroup
import androidx.annotation.OptIn
import androidx.concurrent.futures.CallbackToFutureAdapter
import androidx.media3.common.ViewProvider
import androidx.media3.common.util.UnstableApi
import androidx.mediarouter.app.MediaRouteButton
import androidx.mediarouter.app.MediaRouteChooserDialog
import androidx.mediarouter.app.MediaRouteControllerDialog
import androidx.mediarouter.media.MediaRouter
import com.google.android.gms.cast.framework.CastButtonFactory
import com.google.common.util.concurrent.ListenableFuture
import java.util.concurrent.Executors

/** Its dialogs are AppCompat's, and it shows them itself: the Fragments it would put them in need a FragmentActivity. */
private class CastButton(context: Context) : MediaRouteButton(themed(context)) {
    override fun showDialog(): Boolean {
        val dialog = if (MediaRouter.getInstance(context).selectedRoute.isDefaultOrBluetooth) {
            MediaRouteChooserDialog(context).also { it.routeSelector = routeSelector }
        } else {
            MediaRouteControllerDialog(context)
        }
        dialog.show()
        return true
    }
}

private fun themed(context: Context) =
    ContextThemeWrapper(context, androidx.appcompat.R.style.Theme_AppCompat_NoActionBar)

@OptIn(UnstableApi::class)
internal object CastButtons : ViewProvider {
    /** Fails, and the controls have no button, on a phone without Google Play services. */
    override fun getView(parent: ViewGroup): ListenableFuture<View> {
        val button = CastButton(parent.context)
        return CallbackToFutureAdapter.getFuture { completer ->
            val background = Executors.newSingleThreadExecutor()
            CastButtonFactory.setUpMediaRouteButton(parent.context, background, button)
                .addOnSuccessListener { completer.set(button) }
                .addOnFailureListener(completer::setException)
                .addOnCompleteListener { background.shutdown() }
        }
    }
}
