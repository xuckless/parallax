package io.github.xuckless.parallax.camera

import android.Manifest
import android.app.Activity
import android.content.Context
import androidx.camera.view.PreviewView
import androidx.lifecycle.Observer
import io.github.xuckless.parallax.inlay.PermissionFragment

/** Where a camera's picture shows, filling its element. */
class CameraPreviewInlay(context: Context) : CameraPreviewInlayBase(context) {
    override val view = PreviewView(context)

    private var camera: CameraSessionInlay? = null

    private val streaming = Observer<PreviewView.StreamState> {
        if (it == PreviewView.StreamState.STREAMING) firstFrameDrawn()
    }

    init {
        view.previewStreamState.observeForever(streaming)
    }

    override fun setSession(session: CameraSessionInlay?) {
        this.camera?.detach(this)
        this.camera = session
        session?.attach(this)
        // As a web page's session does, the first use asks; only a view has the Activity to ask from.
        if (session == null) return
        PermissionFragment.ask(context as Activity, listOf(Manifest.permission.CAMERA)) { granted ->
            if (camera === session) session.cameraPermissionAnswered(granted.isNotEmpty())
        }
    }

    override fun resetForNextInlay() = setSession(null)

    override fun willBeDestroyed() {
        setSession(null)
        view.previewStreamState.removeObserver(streaming)
    }
}
