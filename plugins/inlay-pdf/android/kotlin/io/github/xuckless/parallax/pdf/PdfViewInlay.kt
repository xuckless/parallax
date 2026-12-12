package io.github.xuckless.parallax.pdf

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Size
import android.widget.FrameLayout
import java.util.concurrent.Executors

/** A document and its pages. Opening reads every page's size, off the main thread. */
class PdfViewInlay(context: Context) : PdfViewInlayBase(context), Reading {
    override val view = FrameLayout(context)

    private var opens = false

    /** Counts the documents asked for: an answer about an earlier one is dropped. */
    private var asked = 0

    private var desk: Desk? = null
    private var pages: PagesView? = null

    override fun setDocumentAddress(documentAddress: String) {
        opens = true
    }

    override fun setPassword(password: String?) {
        opens = true
    }

    override fun setPageIndex(pageIndex: Int) {
        if (!opens) pages?.show(pageIndex)
    }

    override fun propsChanged() {
        if (!opens) return
        opens = false
        close()
        if (props.documentAddress.isEmpty()) return
        val asked = asked
        val path = props.documentAddress
        val password = props.password
        opener.execute {
            val opened = runCatching {
                val document = open(context.file(path), password)
                try {
                    require(document.count > 0) { "it has no pages" }
                    Desk(document) to List(document.count, document::size)
                } catch (error: RuntimeException) {
                    document.close()
                    throw error
                }
            }
            main.post {
                if (asked != this.asked) {
                    opened.getOrNull()?.first?.close()
                    return@post
                }
                opened.fold({ (desk, sizes) -> opened(desk, sizes) }, ::failed)
            }
        }
    }

    private fun opened(desk: Desk, sizes: List<Size>) {
        this.desk = desk
        val pages = PagesView(context, desk, sizes, this)
        this.pages = pages
        view.addView(pages)
        sendDocumentOpenedEvent(sizes.size)
        pages.show(props.pageIndex)
    }

    private fun failed(error: Throwable) {
        sendLoadingFailedEvent(
            if (error is SecurityException) "the PDF needs a password, or another one" else "no PDF: ${error.message}",
        )
    }

    override fun firstPage() = firstFrameDrawn()

    override fun page(page: Int) = sendPageIndexChangedEvent(page)

    override fun link(address: String) = sendLinkTappedEvent(address)

    private fun close() {
        asked += 1
        view.removeAllViews()
        pages = null
        desk?.close()
        desk = null
    }

    override fun willBeDestroyed() = close()

    private companion object {
        val main = Handler(Looper.getMainLooper())

        /**
         * Files open one after another, whichever view asks; each then has a thread of its own. A static because the
         * queue is all the app's views' and none of them owns it: its one thread idles between files.
         */
        val opener = Executors.newSingleThreadExecutor()
    }
}
