// A PDF file through Android's own renderer, which learned links, text and passwords in Android 15 and, by a system
// update, in 12 to 14. Off the main thread only, one page open at a time.
package io.github.xuckless.parallax.pdf

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Matrix
import android.graphics.Point
import android.graphics.RectF
import android.graphics.pdf.LoadParams
import android.graphics.pdf.PdfRenderer
import android.graphics.pdf.PdfRendererPreV
import android.graphics.pdf.RenderParams
import android.graphics.pdf.content.PdfPageGotoLinkContent
import android.graphics.pdf.content.PdfPageLinkContent
import android.graphics.pdf.content.PdfPageTextContent
import android.graphics.pdf.models.selection.PageSelection
import android.graphics.pdf.models.selection.SelectionBoundary
import android.net.Uri
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.ext.SdkExtensions
import android.util.Size
import androidx.annotation.RequiresApi
import androidx.annotation.RequiresExtension
import java.io.Closeable
import java.io.File

/** The update of Android 12 that brought [PdfRendererPreV]. */
private const val PRE_V = 13

/** A place on a page that leads somewhere, in the page's points. */
internal sealed class Link(val bounds: List<RectF>) {
    class Out(bounds: List<RectF>, val address: String) : Link(bounds)

    class Within(bounds: List<RectF>, val page: Int) : Link(bounds)
}

/** Text picked on a page, and where it is in the page's points. */
internal class Selection(val text: String, val bounds: List<RectF>)

/** Pages count from 0 and measure in points. */
internal interface Document : Closeable {
    val count: Int

    fun size(page: Int): Size

    /** `matrix` takes the page's points to the bitmap's pixels. */
    fun render(page: Int, into: Bitmap, matrix: Matrix)

    /** Empty where this Android cannot read text. */
    fun text(page: Int): String = ""

    fun links(page: Int): List<Link> = emptyList()

    /** The text between two points; the word there when they are one. Null for none. */
    fun select(page: Int, from: Point, to: Point): Selection? = null
}

/** The file at `source`. One of the APK's own (`asset:///…`, as Media3 names them) is copied out: the renderer seeks. */
internal fun Context.file(source: String): File {
    val uri = Uri.parse(source)
    val path = uri.path.orEmpty()
    return when (uri.scheme) {
        "asset" -> File(cacheDir, "pdf-asset-${path.replace('/', '-')}").also { copy ->
            assets.open(path.removePrefix("/")).use { asset -> copy.outputStream().use(asset::copyTo) }
        }
        "file" -> File(path)
        else -> File(source)
    }
}

/** Throws what the renderer does: IOException for a file that is no PDF, SecurityException for a wrong password. */
internal fun open(path: File, password: String?): Document {
    val file = ParcelFileDescriptor.open(path, ParcelFileDescriptor.MODE_READ_ONLY)
    return try {
        when {
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM ->
                Current(PdfRenderer(file, load(password)))
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                SdkExtensions.getExtensionVersion(Build.VERSION_CODES.S) >= PRE_V ->
                Updated(PdfRendererPreV(file, load(password)))
            // It refuses any file with a password.
            else -> First(PdfRenderer(file))
        }
    } catch (error: Exception) {
        file.close()
        throw error
    }
}

@RequiresExtension(Build.VERSION_CODES.S, PRE_V)
private fun load(password: String?) = LoadParams.Builder().apply { password?.let(::setPassword) }.build()

@get:RequiresExtension(Build.VERSION_CODES.S, PRE_V)
private val SHOWN: RenderParams by lazy {
    RenderParams.Builder(RenderParams.RENDER_MODE_FOR_DISPLAY)
        .setRenderFlags(
            RenderParams.FLAG_RENDER_TEXT_ANNOTATIONS or RenderParams.FLAG_RENDER_HIGHLIGHT_ANNOTATIONS,
        )
        .build()
}

@RequiresExtension(Build.VERSION_CODES.S, PRE_V)
private fun text(contents: List<PdfPageTextContent>) = contents.joinToString("\n") { it.text }

@RequiresExtension(Build.VERSION_CODES.S, PRE_V)
private fun links(out: List<PdfPageLinkContent>, within: List<PdfPageGotoLinkContent>): List<Link> =
    out.map { Link.Out(it.bounds, it.uri.toString()) } +
        within.map { Link.Within(it.bounds, it.destination.pageNumber) }

@RequiresExtension(Build.VERSION_CODES.S, PRE_V)
private fun selection(selected: PageSelection?): Selection? = selected?.selectedTextContents
    ?.let { contents -> Selection(text(contents), contents.flatMap { it.bounds }) }
    ?.takeIf { it.text.isNotEmpty() }

/** Android 9 to 11, and 12 to 14 without the update. */
private open class First(protected val pdf: PdfRenderer) : Document {
    override val count get() = pdf.pageCount

    override fun size(page: Int): Size = pdf.openPage(page).use { Size(it.width, it.height) }

    override fun render(page: Int, into: Bitmap, matrix: Matrix) =
        pdf.openPage(page).use { it.render(into, null, matrix, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY) }

    override fun close() = pdf.close()
}

@RequiresApi(Build.VERSION_CODES.VANILLA_ICE_CREAM)
private class Current(pdf: PdfRenderer) : First(pdf) {
    override fun render(page: Int, into: Bitmap, matrix: Matrix) =
        pdf.openPage(page).use { it.render(into, null, matrix, SHOWN) }

    override fun text(page: Int) = pdf.openPage(page).use { text(it.textContents) }

    override fun links(page: Int) = pdf.openPage(page).use { links(it.linkContents, it.gotoLinks) }

    override fun select(page: Int, from: Point, to: Point) =
        pdf.openPage(page).use { selection(it.selectContent(SelectionBoundary(from), SelectionBoundary(to))) }
}

/** [Current] again, on the class the update brought, which shares no type with it. */
@RequiresExtension(Build.VERSION_CODES.S, PRE_V)
private class Updated(private val pdf: PdfRendererPreV) : Document {
    override val count get() = pdf.pageCount

    override fun size(page: Int): Size = pdf.openPage(page).use { Size(it.width, it.height) }

    override fun render(page: Int, into: Bitmap, matrix: Matrix) =
        pdf.openPage(page).use { it.render(into, null, matrix, SHOWN) }

    override fun text(page: Int) = pdf.openPage(page).use { text(it.textContents) }

    override fun links(page: Int) = pdf.openPage(page).use { links(it.linkContents, it.gotoLinks) }

    override fun select(page: Int, from: Point, to: Point) =
        pdf.openPage(page).use { selection(it.selectContent(SelectionBoundary(from), SelectionBoundary(to))) }

    override fun close() = pdf.close()
}
