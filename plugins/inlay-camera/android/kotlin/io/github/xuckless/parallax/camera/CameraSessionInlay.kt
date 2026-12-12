// A camera that outlives its previews: docs/inlay-media-android.md.
//
// Ported from expo/expo packages/expo-camera/android/src/main/java/expo/modules/camera/ExpoCameraView.kt @ 0252412.
// Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE.
package io.github.xuckless.parallax.camera

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioManager
import android.media.MediaActionSound
import android.util.Size
import android.view.OrientationEventListener
import android.view.Surface
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.CameraState
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.Preview
import androidx.camera.core.UseCaseGroup
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.ProcessLifecycleOwner
import java.io.File
import java.util.concurrent.ExecutionException

private val LENSES: Map<CameraFacing, Int> = mapOf(
    CameraFacing.Back to CameraSelector.LENS_FACING_BACK,
    CameraFacing.Front to CameraSelector.LENS_FACING_FRONT,
)

/** CameraX's errors in words. One without a row goes by its number. */
private val ERRORS: Map<Int, String> = mapOf(
    CameraState.ERROR_MAX_CAMERAS_IN_USE to "too many cameras are in use",
    CameraState.ERROR_CAMERA_IN_USE to "another app has the camera",
    CameraState.ERROR_STREAM_CONFIG to "the camera has no such combination of streams",
    CameraState.ERROR_CAMERA_DISABLED to "the device's policy turned the camera off",
    CameraState.ERROR_CAMERA_FATAL_ERROR to "the camera failed; the device may need a restart",
    CameraState.ERROR_DO_NOT_DISTURB_MODE_ENABLED to "Do Not Disturb keeps the camera off on Android 9",
)

/** CameraX runs a camera for as long as its lifecycle is started: this one's own, so no view or Activity ends it. */
class CameraSessionInlay(context: Context) : CameraSessionInlayBase(context), LifecycleOwner {
    override val lifecycle = LifecycleRegistry(this)

    private val preview = Preview.Builder().build()
    private val photo = ImageCapture.Builder().build()
    private var analysis: ImageAnalysis? = null
    private var scanner: BarcodeAnalyzer? = null

    /** Null until CameraX has it. */
    private var provider: ProcessCameraProvider? = null
    private var camera: Camera? = null

    /** The camera's use cases have to be put together again: another lens, or scanning begun or ended. */
    private var rebinds = true

    /** The last one made has the picture. */
    private val previews = ArrayList<CameraPreviewInlay>()

    private val orientationEventListener = object : OrientationEventListener(context) {
        override fun onOrientationChanged(orientation: Int) {
            if (orientation == ORIENTATION_UNKNOWN) return
            val rotation = when (orientation) {
                in 45 until 135 -> Surface.ROTATION_270
                in 135 until 225 -> Surface.ROTATION_180
                in 225 until 315 -> Surface.ROTATION_90
                else -> Surface.ROTATION_0
            }
            analysis?.targetRotation = rotation
            photo.targetRotation = rotation
        }
    }

    /** Android takes the camera from an app in the background. It may come back with a permission given in the settings. */
    private val app = object : DefaultLifecycleObserver {
        override fun onResume(owner: LifecycleOwner) = refresh()

        override fun onStop(owner: LifecycleOwner) = refresh()
    }

    init {
        lifecycle.currentState = Lifecycle.State.CREATED
        ProcessLifecycleOwner.get().lifecycle.addObserver(app)
        val opening = ProcessCameraProvider.getInstance(context)
        opening.addListener({
            try {
                provider = opening.get()
                refresh()
            } catch (error: ExecutionException) {
                sendCameraFailedEvent("Camera could not be started: ${error.cause?.message}")
            }
        }, context.mainExecutor)
    }

    // Props.

    override fun setFacing(facing: CameraFacing) {
        rebinds = true
    }

    override fun setScannedBarcodeFormats(scannedBarcodeFormats: List<BarcodeFormat>) {
        rebinds = true
    }

    override fun setTorchOn(torchOn: Boolean) {
        if (camera?.cameraInfo?.hasFlashUnit() == true) camera?.cameraControl?.enableTorch(torchOn)
    }

    override fun setZoomFactor(zoomFactor: Double) {
        val reach = camera?.cameraInfo?.zoomState?.value ?: return
        camera?.cameraControl?.setZoomRatio(zoomFactor.toFloat().coerceIn(reach.minZoomRatio, reach.maxZoomRatio))
    }

    override fun propsChanged() = refresh()

    /** Brings CameraX to what the props and the app's place on screen ask for. */
    private fun refresh() {
        if (lifecycle.currentState == Lifecycle.State.DESTROYED) return
        val provider = provider ?: return
        val seen = ProcessLifecycleOwner.get().lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
        if (!props.running || !seen) {
            orientationEventListener.disable()
            lifecycle.currentState = Lifecycle.State.CREATED
            return
        }
        // No failure: the person may be looking at the question (cameraPermissionAnswered).
        if (context.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) return
        if (rebinds) {
            rebinds = false
            try {
                bind(provider)
            } catch (error: IllegalArgumentException) {
                // No camera on that side, or none that does all of it. The next change tries again.
                rebinds = true
                sendCameraFailedEvent("Camera could not be started: ${error.message}")
                return
            }
        }
        orientationEventListener.enable()
        lifecycle.currentState = Lifecycle.State.RESUMED
    }

    /** A preview asked the person, or found that they have answered before. */
    internal fun cameraPermissionAnswered(granted: Boolean) =
        if (granted) refresh() else sendCameraFailedEvent("the app has no camera permission")

    private fun bind(provider: ProcessCameraProvider) {
        unbind(provider)
        if (props.scannedBarcodeFormats.isNotEmpty()) {
            val scanner = BarcodeAnalyzer(props.scannedBarcodeFormats, ::sendBarcodeScannedEvent)
            this.scanner = scanner
            analysis = ImageAnalysis.Builder()
                .setResolutionSelector(
                    ResolutionSelector.Builder()
                        .setResolutionStrategy(
                            ResolutionStrategy(FINE, ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER),
                        )
                        .build(),
                )
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .build()
                .also { it.setAnalyzer(context.mainExecutor, scanner) }
        }
        val lens = CameraSelector.Builder().requireLensFacing(LENSES.getValue(props.facing)).build()
        val useCases = UseCaseGroup.Builder().addUseCase(preview).addUseCase(photo)
        analysis?.let(useCases::addUseCase)
        val camera = provider.bindToLifecycle(this, lens, useCases.build())
        this.camera = camera
        camera.cameraInfo.cameraState.removeObservers(this)
        camera.cameraInfo.cameraState.observe(this) { state ->
            // A new camera starts at its own zoom, with its torch off.
            if (state.type == CameraState.Type.OPEN) {
                setTorchOn(props.torchOn)
                setZoomFactor(props.zoomFactor)
            }
            state.error?.let { sendCameraFailedEvent(ERRORS[it.code] ?: "camera error ${it.code}") }
        }
    }

    /** Its own use cases only: another `Camera` may be running. */
    private fun unbind(provider: ProcessCameraProvider) {
        provider.unbind(*listOfNotNull(preview, photo, analysis).toTypedArray())
        analysis?.clearAnalyzer()
        analysis = null
        scanner?.close()
        scanner = null
        camera = null
    }

    override fun capturePhoto() {
        if (camera == null) return sendCameraFailedEvent("the camera is not running")
        val file = File.createTempFile("photo-", ".jpg", context.cacheDir)
        photo.takePicture(
            ImageCapture.OutputFileOptions.Builder(file).build(),
            context.mainExecutor,
            object : ImageCapture.OnImageSavedCallback {
                override fun onCaptureStarted() {
                    val audioManager = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
                    if (audioManager.getStreamVolume(AudioManager.STREAM_MUSIC) != 0) {
                        MediaActionSound().play(MediaActionSound.SHUTTER_CLICK)
                    }
                }

                override fun onImageSaved(result: ImageCapture.OutputFileResults) = sendPhotoCapturedEvent(file.path)

                override fun onError(exception: ImageCaptureException) {
                    file.delete()
                    sendCameraFailedEvent("no photo: ${exception.message}")
                }
            },
        )
    }

    // Views.

    internal fun attach(view: CameraPreviewInlay) {
        previews += view
        preview.surfaceProvider = view.view.surfaceProvider
    }

    internal fun detach(view: CameraPreviewInlay) {
        previews -= view
        preview.surfaceProvider = previews.lastOrNull()?.view?.surfaceProvider
    }

    override fun willBeDestroyed() {
        ProcessLifecycleOwner.get().lifecycle.removeObserver(app)
        orientationEventListener.disable()
        provider?.let(::unbind)
        lifecycle.currentState = Lifecycle.State.DESTROYED
    }

    private companion object {
        /** Small codes need more than CameraX's 640 by 480. */
        val FINE = Size(1920, 1080)
    }
}
