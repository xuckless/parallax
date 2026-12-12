// The values that cross to and from Rust: plugins/inlay/src/value.rs, byte for byte (little-endian, in order, no
// padding). To add a type: a function in each class here, its impl there, its row in inlay-gen's type table.
package io.github.xuckless.parallax.inlay

import java.io.ByteArrayOutputStream
import java.nio.BufferUnderflowException
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** A point in logical pixels. */
data class Point(val x: Double, val y: Double)

/** The four sides of a box, in logical pixels. */
data class Insets(val top: Double, val right: Double, val bottom: Double, val left: Double)

/** An icon every target can draw (src/icon.rs): here, `path`, SVG path data in a 24 × 24 box ([inlayIcon]). */
data class Icon(val symbol: String = "", val path: String = "") {
    fun put(writer: Writer) {
        writer.string(symbol)
        writer.string(path)
    }

    companion object {
        fun take(reader: Reader): Icon = Icon(reader.string(), reader.string())
    }
}

/** The bytes are not the values asked for, so where the next ones start is unknown. */
internal class UndecodableException(why: String) : Exception(why)

/**
 * Reads values off Rust's bytes, in the order they were put. The bytes are Rust's own memory, good only until the call
 * that gave this reader returns: read every value out, keep no reader. Throws only [UndecodableException].
 */
class Reader(bytes: ByteBuffer) {
    private val bytes: ByteBuffer = bytes.asReadOnlyBuffer().order(ByteOrder.LITTLE_ENDIAN)

    internal val isEmpty: Boolean get() = !bytes.hasRemaining()

    private inline fun <T> take(read: ByteBuffer.() -> T): T =
        try {
            bytes.read()
        } catch (_: BufferUnderflowException) {
            throw UndecodableException("it ends inside a value")
        }

    internal fun u8(): Int = take { get() }.toInt() and 0xff

    /** An enum: its variant's index. */
    fun u16(): Int = take { getShort() }.toInt() and 0xffff

    /** A handle (an object's id), a count, a generation. */
    fun u32(): Int = take { getInt() }

    internal fun u64(): Long = take { getLong() }

    fun bool(): Boolean = u8() != 0

    fun i32(): Int = u32()

    fun f64(): Double = take { getDouble() }

    /** How many bytes or values follow: each is a byte at least, so more than are left is no count. */
    @PublishedApi
    internal fun count(): Int =
        u32().also { if (it !in 0..bytes.remaining()) throw UndecodableException("a count of $it") }

    fun string(): String = ByteArray(count()).also(bytes::get).decodeToString()

    /** An Android colour int (ARGB); the wire's is 0xRRGGBBAA. */
    fun color(): Int = u32().rotateRight(8)

    fun point(): Point = Point(f64(), f64())

    fun insets(): Insets = Insets(f64(), f64(), f64(), f64())

    inline fun <T> option(value: () -> T): T? = if (bool()) value() else null

    inline fun <T> array(value: () -> T): List<T> = List(count()) { value() }
}

/** Writes an event's values in the order Rust takes them. */
class Writer {
    private val out = ByteArrayOutputStream()

    internal fun bytes(): ByteArray = out.toByteArray()

    private inline fun put(size: Int, value: ByteBuffer.() -> Unit) =
        out.write(ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN).apply(value).array(), 0, size)

    fun u16(value: Int) = put(2) { putShort(value.toShort()) }

    fun u32(value: Int) = put(4) { putInt(value) }

    fun bool(value: Boolean) = out.write(if (value) 1 else 0)

    fun i32(value: Int) = u32(value)

    fun f64(value: Double) = put(8) { putDouble(value) }

    fun string(value: String) {
        val utf8 = value.encodeToByteArray()
        u32(utf8.size)
        out.write(utf8, 0, utf8.size)
    }

    /** From an Android colour int (ARGB). */
    fun color(value: Int) = u32(value.rotateLeft(8))

    fun point(value: Point) {
        f64(value.x)
        f64(value.y)
    }

    fun insets(value: Insets) {
        f64(value.top)
        f64(value.right)
        f64(value.bottom)
        f64(value.left)
    }

    inline fun <T> option(value: T?, put: (T) -> Unit) {
        bool(value != null)
        if (value != null) put(value)
    }

    inline fun <T> array(values: List<T>, put: (T) -> Unit) {
        u32(values.size)
        for (value in values) put(value)
    }
}
