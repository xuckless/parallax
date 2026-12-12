package io.github.xuckless.parallax.camera

import android.content.Context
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
    }

    override fun renew() = setCamera(null)

    override fun disconnect() {
        setCamera(null)
        view.previewStreamState.removeObserver(streaming)
    }
}
