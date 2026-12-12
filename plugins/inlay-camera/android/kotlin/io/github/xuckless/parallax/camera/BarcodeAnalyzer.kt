// Ported from expo/expo packages/expo-camera/android/src/main/java/expo/modules/camera/{analyzers/BarcodeAnalyzer,
// records/CameraRecords}.kt @ 0252412. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see
// third_party/expo/LICENSE.
package io.github.xuckless.parallax.camera

import android.os.SystemClock
import android.util.Log
import androidx.annotation.OptIn
import androidx.camera.core.ExperimentalGetImage
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import java.io.Closeable

/** The spec's formats → ML Kit's. */
private val FORMATS: Map<BarcodeFormat, Int> = mapOf(
    BarcodeFormat.Qr to Barcode.FORMAT_QR_CODE,
    BarcodeFormat.Ean13 to Barcode.FORMAT_EAN_13,
    BarcodeFormat.Ean8 to Barcode.FORMAT_EAN_8,
    BarcodeFormat.Code128 to Barcode.FORMAT_CODE_128,
    BarcodeFormat.Code39 to Barcode.FORMAT_CODE_39,
    BarcodeFormat.Pdf417 to Barcode.FORMAT_PDF417,
    BarcodeFormat.Aztec to Barcode.FORMAT_AZTEC,
    BarcodeFormat.DataMatrix to Barcode.FORMAT_DATA_MATRIX,
)

/** A code out of sight this long, in milliseconds, is a new one when it comes back. */
private const val GONE = 1000L

internal class BarcodeAnalyzer(formats: List<BarcodeFormat>, private val found: (ScannedBarcode) -> Unit) :
    ImageAnalysis.Analyzer, Closeable {
    private val barcodeScanner = BarcodeScanning.getClient(
        BarcodeScannerOptions.Builder()
            .setBarcodeFormats(formats.map(FORMATS::getValue).reduce { all, format -> all or format })
            .build(),
    )

    /** Every code in sight and when it was last seen: each is reported once, not once a frame. */
    private val seen = HashMap<ScannedBarcode, Long>()

    @OptIn(ExperimentalGetImage::class)
    override fun analyze(imageProxy: ImageProxy) {
        val mediaImage = imageProxy.image ?: return imageProxy.close()
        barcodeScanner.process(InputImage.fromMediaImage(mediaImage, imageProxy.imageInfo.rotationDegrees))
            .addOnSuccessListener { barcodes ->
                val now = SystemClock.elapsedRealtime()
                seen.values.removeAll { now - it > GONE }
                for (barcode in barcodes) {
                    val format = FORMATS.entries.find { it.value == barcode.format }?.key ?: continue
                    val raw = barcode.rawValue ?: barcode.rawBytes?.let { String(it) } ?: continue
                    val code = ScannedBarcode(format, raw)
                    if (seen.put(code, now) == null) found(code)
                }
            }
            .addOnFailureListener { Log.d("ParallaxCamera", it.cause?.message ?: "Barcode scanning failed") }
            // Only now does CameraX hand over the next frame.
            .addOnCompleteListener { imageProxy.close() }
    }

    override fun close() = barcodeScanner.close()
}
