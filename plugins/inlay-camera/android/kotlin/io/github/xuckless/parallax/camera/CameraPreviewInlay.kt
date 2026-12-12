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

    private var camera: CameraInlay? = null

    private val streaming = Observer<PreviewView.StreamState> {
        if (it == PreviewView.StreamState.STREAMING) drawn()
    }

    init {
        view.previewStreamState.observeForever(streaming)
    }

    override fun setCamera(camera: CameraInlay?) {
        this.camera?.detach(this)
        this.camera = camera
        camera?.attach(this)
        // As a web page's camera does, the first use asks. The answer resumes the app, which starts the camera
        // (CameraInlay's `app`); only a view has the Activity to ask from.
        if (camera != null && context.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            (context as Activity).requestPermissions(arrayOf(Manifest.permission.CAMERA), 0)
        }
    }

    override fun renew() = setCamera(null)

    override fun disconnect() {
        setCamera(null)
        view.previewStreamState.removeObserver(streaming)
    }
}
