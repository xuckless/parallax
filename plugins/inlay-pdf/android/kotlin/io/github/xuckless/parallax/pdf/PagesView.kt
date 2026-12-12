// A document's pages in a list that zooms: docs/inlay-media-android.md.
//
// The list drawn through a scaled canvas, the pinch that keeps what is under the fingers there, the double tap's steps
// and reading every page's size first are ported from afreakyelf/Pdf-Viewer
// pdfViewer/src/main/java/com/rajat/pdfviewer/{PinchZoomRecyclerView,PdfRendererCore,PdfViewAdapter}.kt @ e3250e4.
// Copyright (c) 2020 Rajat Mittal. MIT, see third_party/pdf-viewer/LICENSE.
package io.github.xuckless.parallax.pdf

import android.animation.ValueAnimator
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Point
import android.graphics.PointF
import android.graphics.Rect
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.util.Size
import android.view.ActionMode
import android.view.GestureDetector
import android.view.HapticFeedbackConstants
import android.view.Menu
import android.view.MenuItem
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.view.ViewGroup
import android.widget.OverScroller
import androidx.core.graphics.withSave
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import java.util.concurrent.Executors
import kotlin.math.sqrt

internal const val TAG = "ParallaxPdf"

/** Double taps step through these; a pinch stops at the last. */
private val ZOOMS = listOf(1f, 2f, 5f)

/** Between pages, in logical pixels. */
private const val GAP = 8

/** Past this many pixels a page's picture is drawn smaller and stretched. */
private const val MOST_PIXELS = 12_000_000f

/** How long, in milliseconds, the pages must rest before they are drawn again at the zoom. */
private const val REST = 120L

/** What a [PagesView] tells whoever shows it. */
internal interface Reading {
    fun firstPage()

    fun page(page: Int)

    fun link(address: String)
}

/** The one thread a document is used on, and its answers brought back to the main one. */
internal class Desk(private val document: Document) {
    private val thread = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** Runs after everything asked before; an answer that comes after [close] is dropped. */
    fun <T> ask(question: (Document) -> T, answer: (T) -> Unit) {
        if (thread.isShutdown) return
        thread.execute {
            val value = try {
                question(document)
            } catch (error: RuntimeException) {
                Log.e(TAG, "a page that cannot be read", error)
                return@execute
            }
            main.post { if (!thread.isShutdown) answer(value) }
        }
    }

    fun close() {
        thread.execute(document::close)
        thread.shutdown()
    }
}

internal class PagesView(
    context: Context,
    private val desk: Desk,
    private val sizes: List<Size>,
    private val reading: Reading,
) : RecyclerView(context) {
    private val pages = LinearLayoutManager(context)
    private val gap = (GAP * resources.displayMetrics.density).toInt()

    /** The list is drawn this much larger, its top left corner here, in pixels: never right of or below the view's. */
    private var zoom = 1f
    private var corner = PointF()

    /** Less than a pixel of the list, panned past its window and not scrolled yet. */
    private var owed = 0f

    private var selected: Selected? = null

    private var touch: Touch = Touch.Scroll

    /** The page last told, or last asked for. */
    private var current = 0

    init {
        layoutManager = pages
        adapter = Pages()
        itemAnimator = null
        addItemDecoration(object : ItemDecoration() {
            override fun getItemOffsets(out: Rect, view: View, parent: RecyclerView, state: State) {
                out.bottom = if (parent.getChildAdapterPosition(view) == sizes.lastIndex) 0 else gap
            }
        })
        addOnScrollListener(object : OnScrollListener() {
            override fun onScrolled(list: RecyclerView, x: Int, y: Int) {
                rested()
                // Zero on a layout: what the app asked for, not the person.
                if (y != 0) turned()
            }
        })
    }

    // Pages.

    fun show(page: Int) {
        if (page == current) return
        current = page.coerceIn(0, sizes.lastIndex)
        corner.y = 0f
        pages.scrollToPositionWithOffset(current, 0)
        rested()
    }

    /** The page the middle of the view is on. */
    private fun turned() {
        val page = findChildViewUnder(width / 2f, (height / 2f - corner.y) / zoom)?.let(::getChildAdapterPosition) ?: return
        if (page == current || page == NO_POSITION) return
        current = page
        reading.page(page)
    }

    private inner class Pages : Adapter<PageHolder>() {
        override fun getItemCount() = sizes.size

        override fun onCreateViewHolder(parent: ViewGroup, type: Int) = PageHolder(PageView(context))

        override fun onBindViewHolder(holder: PageHolder, position: Int) = holder.page.show(position)

        override fun onViewRecycled(holder: PageHolder) = holder.page.clear()
    }

    /** Whose the fingers are until the last one lifts. */
    private sealed interface Touch {
        /** The list's own. */
        object Scroll : Touch

        /** [pan]'s and [zoom]'s. */
        object Pan : Touch

        /** Selecting on a page, from a point of it. */
        class Select(val page: PageView, val from: Point) : Touch
    }

    private class PageHolder(val page: PageView) : ViewHolder(page)

    private class Selected(val page: Int, val selection: Selection, val menu: ActionMode?)

    /** One page: a picture as wide as the view, and over it, zoomed, a sharper one of the part in sight. */
    private inner class PageView(context: Context) : View(context) {
        private var page = NO_POSITION
        private var whole: Bitmap? = null
        private var sharp: Pair<Bitmap, RectF>? = null
        private val paint = Paint(Paint.FILTER_BITMAP_FLAG)

        /** The page's points → this view's pixels. */
        private val scale get() = width.toFloat() / sizes[page].width

        fun show(page: Int) {
            this.page = page
            contentDescription = "${page + 1}"
            desk.ask({ it.text(page) }) { text -> if (page == this.page && text.isNotEmpty()) contentDescription = text }
            requestLayout()
        }

        fun clear() {
            page = NO_POSITION
            whole = null
            sharp = null
        }

        override fun onMeasure(widthSpec: Int, heightSpec: Int) {
            val width = MeasureSpec.getSize(widthSpec)
            val size = sizes[page]
            setMeasuredDimension(width, (width.toLong() * size.height / size.width.coerceAtLeast(1)).toInt().coerceAtLeast(1))
        }

        override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
            if (whole?.width == width || width == 0) return
            val fit = sqrt(MOST_PIXELS / (width.toFloat() * height)).coerceAtMost(1f)
            draw(RectF(0f, 0f, width.toFloat(), height.toFloat()), fit) {
                whole = it
                sharp = null
                reading.firstPage()
            }
        }

        /** A picture of `part` of this view at `scale` times its pixels. */
        private fun draw(part: RectF, scale: Float, done: (Bitmap) -> Unit) {
            val asked = page
            val matrix = Matrix().apply {
                setScale(this@PageView.scale, this@PageView.scale)
                postTranslate(-part.left, -part.top)
                postScale(scale, scale)
            }
            val width = (part.width() * scale).toInt().coerceAtLeast(1)
            val height = (part.height() * scale).toInt().coerceAtLeast(1)
            desk.ask({ document ->
                Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also {
                    // A PDF's paper is not part of it.
                    it.eraseColor(Color.WHITE)
                    document.render(asked, it, matrix)
                }
            }) {
                if (asked != page) return@ask
                done(it)
                invalidate()
            }
        }

        /** Draws the part in sight at the zoom's own pixels. `sight` is the view's, in the list's. */
        fun sharpen(sight: RectF) {
            if (page == NO_POSITION) return
            val part = RectF(0f, 0f, width.toFloat(), height.toFloat())
            if (zoom == 1f || !part.intersect(sight.left - left, sight.top - top, sight.right - left, sight.bottom - top)) {
                sharp = null
                invalidate()
                return
            }
            draw(part, zoom) { sharp = it to part }
        }

        override fun onDraw(canvas: Canvas) {
            canvas.drawColor(Color.WHITE)
            whole?.let { canvas.drawBitmap(it, null, RectF(0f, 0f, width.toFloat(), height.toFloat()), paint) }
            sharp?.let { (picture, part) -> canvas.drawBitmap(picture, null, part, paint) }
            val selected = selected?.takeIf { it.page == page } ?: return
            canvas.withSave {
                scale(scale, scale)
                selected.selection.bounds.forEach { drawRect(it, HIGHLIGHT) }
            }
        }

        /** A point of the list, in the page's. */
        fun point(x: Float, y: Float) = Point(((x - left) / scale).toInt(), ((y - top) / scale).toInt())

        fun follow(at: Point) {
            val asked = page
            desk.ask({ document ->
                document.links(asked).find { link -> link.bounds.any { it.contains(at.x.toFloat(), at.y.toFloat()) } }
            }) {
                when (it) {
                    is Link.Out -> reading.link(it.address)
                    is Link.Within -> {
                        this@PagesView.show(it.page)
                        reading.page(current)
                    }
                    null -> {}
                }
            }
        }

        fun select(from: Point, to: Point) {
            val asked = page
            desk.ask({ it.select(asked, from, to) }) { if (it != null && asked == page) select(asked, it) }
        }
    }

    // Zoom.

    override fun dispatchDraw(canvas: Canvas) = canvas.withSave {
        translate(corner.x, corner.y)
        scale(zoom, zoom)
        super.dispatchDraw(this)
    }

    /** Moves what is in sight by pixels; past the list's own window, the list scrolls. */
    private fun pan(x: Float, y: Float) {
        corner.x = (corner.x + x).coerceIn(width * (1 - zoom), 0f)
        val wanted = corner.y + y
        corner.y = wanted.coerceIn(height * (1 - zoom), 0f)
        owed += (corner.y - wanted) / zoom
        val rows = owed.toInt()
        owed -= rows
        if (rows != 0) scrollBy(0, rows)
        turned()
        rested()
        invalidate()
    }

    /** To `zoom`, what is at the point staying there. */
    private fun zoom(to: Float, x: Float, y: Float) {
        val next = to.coerceIn(ZOOMS.first(), ZOOMS.last())
        val ratio = next / zoom
        zoom = next
        pan((x - corner.x) * (1 - ratio), (y - corner.y) * (1 - ratio))
    }

    // The runtime and scrolling parents ask these before they take a drag.

    override fun canScrollVertically(direction: Int) =
        super.canScrollVertically(direction) || if (direction < 0) corner.y < 0f else corner.y > height * (1 - zoom)

    override fun canScrollHorizontally(direction: Int) =
        if (direction < 0) corner.x < 0f else corner.x > width * (1 - zoom)

    private val sharpen = Runnable {
        val sight = RectF(0f, 0f, width.toFloat(), height.toFloat())
        Matrix().apply {
            setTranslate(-corner.x, -corner.y)
            postScale(1 / zoom, 1 / zoom)
        }.mapRect(sight)
        for (index in 0 until childCount) (getChildAt(index) as PageView).sharpen(sight)
    }

    private fun rested() {
        removeCallbacks(sharpen)
        postDelayed(sharpen, REST)
    }

    // Touch. At 1 the list scrolls itself; zoomed, it is panned in both directions here.

    private val fling = OverScroller(context)

    private val flung = object : Runnable {
        private var last = Point()

        fun start(x: Float, y: Float) {
            last = Point()
            fling.fling(0, 0, x.toInt(), y.toInt(), Int.MIN_VALUE, Int.MAX_VALUE, Int.MIN_VALUE, Int.MAX_VALUE)
            postOnAnimation(this)
        }

        override fun run() {
            if (!fling.computeScrollOffset()) return
            pan((fling.currX - last.x).toFloat(), (fling.currY - last.y).toFloat())
            last = Point(fling.currX, fling.currY)
            postOnAnimation(this)
        }
    }

    private val pinch = ScaleGestureDetector(
        context,
        object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
            override fun onScale(detector: ScaleGestureDetector): Boolean {
                zoom(zoom * detector.scaleFactor, detector.focusX, detector.focusY)
                return true
            }
        },
        // The double tap is [tap]'s.
    ).apply { isQuickScaleEnabled = false }

    private val tap = GestureDetector(
        context,
        object : GestureDetector.SimpleOnGestureListener() {
            override fun onDown(event: MotionEvent): Boolean {
                fling.forceFinished(true)
                return true
            }

            override fun onScroll(first: MotionEvent?, event: MotionEvent, x: Float, y: Float): Boolean {
                if (touch == Touch.Pan && !pinch.isInProgress) pan(-x, -y)
                return true
            }

            override fun onFling(first: MotionEvent?, event: MotionEvent, x: Float, y: Float): Boolean {
                if (touch == Touch.Pan) flung.start(x, y)
                return true
            }

            override fun onDoubleTap(event: MotionEvent): Boolean {
                val to = ZOOMS.find { it > zoom * 1.01f } ?: ZOOMS.first()
                ValueAnimator.ofFloat(zoom, to).apply {
                    addUpdateListener { zoom(it.animatedValue as Float, event.x, event.y) }
                    start()
                }
                return true
            }

            override fun onSingleTapConfirmed(event: MotionEvent): Boolean {
                if (selected != null) unselect() else pageAt(event) { page, at -> page.follow(at) }
                return true
            }

            override fun onLongPress(event: MotionEvent) = pageAt(event) { page, at ->
                take(event, Touch.Select(page, at))
                performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                page.select(at, at)
            }
        },
    )

    private fun pageAt(event: MotionEvent, found: (PageView, Point) -> Unit) {
        val x = (event.x - corner.x) / zoom
        val y = (event.y - corner.y) / zoom
        (findChildViewUnder(x, y) as? PageView)?.let { found(it, it.point(x, y)) }
    }

    override fun onInterceptTouchEvent(event: MotionEvent) = true

    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) touch = if (zoom > 1f) Touch.Pan else Touch.Scroll
        tap.onTouchEvent(event)
        pinch.onTouchEvent(event)
        if (pinch.isInProgress && touch == Touch.Scroll) take(event, Touch.Pan)
        when (val touch = touch) {
            Touch.Scroll -> super.onTouchEvent(event)
            Touch.Pan -> {}
            is Touch.Select -> if (event.actionMasked == MotionEvent.ACTION_MOVE) {
                touch.page.select(
                    touch.from,
                    touch.page.point((event.x - corner.x) / zoom, (event.y - corner.y) / zoom),
                )
            }
        }
        return true
    }

    /** Takes the fingers from the list, which drops the scroll it may have begun. */
    private fun take(event: MotionEvent, to: Touch) {
        if (touch == Touch.Scroll) {
            val cancel = MotionEvent.obtain(event)
            cancel.action = MotionEvent.ACTION_CANCEL
            super.onTouchEvent(cancel)
            cancel.recycle()
        }
        touch = to
    }

    // Selection.

    private fun select(page: Int, selection: Selection) {
        val menu = selected?.menu ?: startActionMode(Copy(), ActionMode.TYPE_FLOATING)
        selected = Selected(page, selection, menu)
        menu?.invalidateContentRect()
        invalidatePages()
    }

    private fun unselect() {
        val menu = selected?.menu
        selected = null
        menu?.finish()
        invalidatePages()
    }

    private fun invalidatePages() {
        for (index in 0 until childCount) getChildAt(index).invalidate()
    }

    /** Android's floating menu over the selection, in the person's language. */
    private inner class Copy : ActionMode.Callback2() {
        override fun onCreateActionMode(mode: ActionMode, menu: Menu): Boolean {
            menu.add(Menu.NONE, android.R.id.copy, Menu.NONE, android.R.string.copy)
            return true
        }

        override fun onPrepareActionMode(mode: ActionMode, menu: Menu) = false

        override fun onActionItemClicked(mode: ActionMode, item: MenuItem): Boolean {
            val text = selected?.selection?.text ?: return false
            (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                .setPrimaryClip(ClipData.newPlainText(null, text))
            unselect()
            return true
        }

        override fun onDestroyActionMode(mode: ActionMode) {
            if (selected?.menu === mode) unselect()
        }

        override fun onGetContentRect(mode: ActionMode, view: View, out: Rect) {
            val selected = selected ?: return
            val page = findViewHolderForAdapterPosition(selected.page)?.itemView ?: return
            val scale = page.width.toFloat() / sizes[selected.page].width
            val all = RectF(selected.selection.bounds.first())
            selected.selection.bounds.forEach(all::union)
            Matrix().apply {
                setScale(scale, scale)
                postTranslate(page.left.toFloat(), page.top.toFloat())
                postScale(zoom, zoom)
                postTranslate(corner.x, corner.y)
            }.mapRect(all)
            all.roundOut(out)
        }
    }

    private companion object {
        /** Android's own selection colour, over white paper whatever the theme. */
        val HIGHLIGHT = Paint().apply { color = 0x6633B5E5 }
    }
}
