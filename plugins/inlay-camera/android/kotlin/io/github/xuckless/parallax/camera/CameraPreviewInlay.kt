package io.github.xuckless.parallax.camera

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import androidx.camera.view.PreviewView
import androidx.lifecycle.Observer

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
        // As a web page's session does, the first use asks. The answer resumes the app, which starts the session
        // (CameraSessionInlay's `app`); only a view has the Activity to ask from.
        val granted = context.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
        if (session != null && !granted) {
            (context as Activity).requestPermissions(arrayOf(Manifest.permission.CAMERA), 0)
        }
    }

    override fun resetForNextInlay() = setSession(null)

    override fun willBeDestroyed() {
        setSession(null)
        view.previewStreamState.removeObserver(streaming)
    }
}
