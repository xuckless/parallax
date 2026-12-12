// Ported from godaddy/compose-color-picker color-picker/src/commonMain/kotlin/com/godaddy/android/colorpicker/
// {ClassicColorPicker,SaturationValueArea,HueBar,AlphaBar,SelectorIndicator,HsvColor}.kt
// @ 709d85c8648a98798a849e32367e16b58ea22410. Copyright (c) 2021GoDaddy Operating Company, LLC. MIT, see
// third_party/compose-color-picker/LICENSE. Changed: the colormath library's HSV is Android's own
// (Color.colorToHSV, Compose's Color.hsv), the colour is the caller's state, `forEachGesture` and
// `consumePositionChange` are their successors. Dropped: the harmony picker and its colour sets, the Saver.
package io.github.xuckless.parallax.controls

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import kotlin.math.ceil

/** A representation of Color in Hue, Saturation and Value form. */
internal data class HsvColor(
    // from = 0.0, to = 360.0
    val hue: Float,
    // from = 0.0, to = 1.0
    val saturation: Float,
    // from = 0.0, to = 1.0
    val value: Float,
    // from = 0.0, to = 1.0
    val alpha: Float,
) {
    fun toColor(): Color = Color.hsv(hue, saturation, value, alpha)

    companion object {
        fun from(color: Color): HsvColor {
            val hsv = FloatArray(3)
            android.graphics.Color.colorToHSV(color.toArgb(), hsv)
            return HsvColor(hsv[0], hsv[1], hsv[2], color.alpha)
        }
    }
}

/**
 * Classic Color Picker Component that shows a HSV representation of a color, with a Hue Bar on the right, Alpha Bar on
 * the bottom and the rest of the area covered with an area with saturation value touch area.
 */
@Composable
internal fun ClassicColorPicker(
    modifier: Modifier,
    color: HsvColor,
    showAlphaBar: Boolean,
    onColorChanged: (HsvColor) -> Unit,
) {
    Row(modifier = modifier) {
        val barThickness = 32.dp
        val paddingBetweenBars = 8.dp
        Column(modifier = Modifier.weight(0.8f)) {
            SaturationValueArea(
                modifier = Modifier.weight(0.8f),
                currentColor = color,
                onSaturationValueChanged = { saturation, value ->
                    onColorChanged(color.copy(saturation = saturation, value = value))
                },
            )
            if (showAlphaBar) {
                Spacer(modifier = Modifier.height(paddingBetweenBars))
                AlphaBar(
                    modifier = Modifier.height(barThickness),
                    currentColor = color,
                    onAlphaChanged = { onColorChanged(color.copy(alpha = it)) },
                )
            }
        }
        Spacer(modifier = Modifier.width(paddingBetweenBars))
        HueBar(
            modifier = Modifier.width(barThickness),
            currentColor = color,
            onHueChanged = { onColorChanged(color.copy(hue = it)) },
        )
    }
}

/** Every position of one finger from its down on, with the area's size; what each of the three areas hears. */
@Composable
private fun Modifier.follow(onPosition: (Offset, Size) -> Unit): Modifier {
    val latest by rememberUpdatedState(onPosition)
    return fillMaxSize().pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown()
            latest(down.position, size.toSize())
            drag(down.id) { change ->
                change.consume()
                latest(change.position, size.toSize())
            }
        }
    }
}

/**
 * Saturation Value area Component that invokes onSaturationValueChanged when the saturation or value is mutated.
 * saturation, value both between 0 - 1.
 */
@Composable
private fun SaturationValueArea(
    modifier: Modifier,
    currentColor: HsvColor,
    onSaturationValueChanged: (saturation: Float, value: Float) -> Unit,
) {
    val blackGradientBrush = remember { Brush.verticalGradient(listOf(Color(0xffffffff), Color(0xff000000))) }
    val currentColorGradientBrush =
        remember(currentColor.hue) {
            Brush.horizontalGradient(listOf(Color(0xffffffff), Color.hsv(currentColor.hue, 1.0f, 1.0f)))
        }
    Canvas(
        modifier =
            modifier.follow { offset, size ->
                val (saturation, value) = getSaturationValueFromPosition(offset, size)
                onSaturationValueChanged(saturation, value)
            },
    ) {
        drawRect(blackGradientBrush)
        drawRect(currentColorGradientBrush, blendMode = BlendMode.Modulate)
        drawRect(Color.Gray, style = Stroke(0.5.dp.toPx()))
        drawCircleSelector(currentColor)
    }
}

private fun DrawScope.drawCircleSelector(currentColor: HsvColor) {
    val radius = 6.dp
    val point = getSaturationValuePoint(currentColor, size = size)
    drawCircle(color = Color.White, radius = radius.toPx(), center = point, style = Stroke(2.dp.toPx()))
    drawCircle(color = Color.Gray, radius = (radius - 2.dp).toPx(), center = point, style = Stroke(1.dp.toPx()))
}

/**
 * Gets the X/Y offset for a color based on the input Size (This is for the large inner area)
 *
 * @return an Offset within the Size that represents the saturation and value of the supplied Color.
 */
private fun getSaturationValuePoint(color: HsvColor, size: Size): Offset =
    Offset(color.saturation * size.width, (1f - color.value) * size.height)

/**
 * Given an offset and size, this function calculates a saturation and value amount based on that.
 *
 * @return new saturation and value
 */
private fun getSaturationValueFromPosition(offset: Offset, size: Size): Pair<Float, Float> {
    val newX = offset.x.coerceIn(0f, size.width)
    val newY = offset.y.coerceIn(0f, size.height)
    val saturation = 1f / size.width * newX
    val value = 1f - 1f / size.height * newY
    return saturation.coerceIn(0f, 1f) to value.coerceIn(0f, 1f)
}

/** Hue side bar Component that invokes onHueChanged when the value is mutated. Hue is between 0 - 360. */
@Composable
private fun HueBar(modifier: Modifier, currentColor: HsvColor, onHueChanged: (Float) -> Unit) {
    val rainbowBrush = remember { Brush.verticalGradient(getRainbowColors()) }
    Canvas(modifier = modifier.follow { offset, size -> onHueChanged(getHueFromPoint(offset.y, size.height)) }) {
        drawRect(rainbowBrush)
        drawRect(Color.Gray, style = Stroke(0.5.dp.toPx()))
        drawVerticalSelector(getPointFromHue(color = currentColor, height = this.size.height))
    }
}

private fun getRainbowColors(): List<Color> =
    listOf(
        Color(0xFFFF0040),
        Color(0xFFFF00FF),
        Color(0xFF8000FF),
        Color(0xFF0000FF),
        Color(0xFF0080FF),
        Color(0xFF00FFFF),
        Color(0xFF00FF80),
        Color(0xFF00FF00),
        Color(0xFF80FF00),
        Color(0xFFFFFF00),
        Color(0xFFFF8000),
        Color(0xFFFF0000),
    )

private fun getPointFromHue(color: HsvColor, height: Float): Float = height - (color.hue * height / 360f)

private fun getHueFromPoint(y: Float, height: Float): Float {
    val newY = y.coerceIn(0f, height)
    return 360f - newY * 360f / height
}

/** Alpha side bar Component that invokes onAlphaChanged when the value is mutated. 0 - 1. */
@Composable
private fun AlphaBar(modifier: Modifier, currentColor: HsvColor, onAlphaChanged: (Float) -> Unit) {
    val currentColorToAlphaBrush =
        remember(currentColor) {
            Brush.horizontalGradient(listOf(currentColor.copy(alpha = 1.0f).toColor(), Color(0x00ffffff)))
        }
    Canvas(
        modifier =
            modifier.follow { offset, size ->
                onAlphaChanged(getAlphaFromPosition(offset.x, size.width).coerceIn(0f, 1f))
            },
    ) {
        clipRect { drawCheckeredBackground() }
        drawRect(currentColorToAlphaBrush)
        drawRect(Color.Gray, style = Stroke(0.5.dp.toPx()))
        drawHorizontalSelector(amount = getPositionFromAlpha(color = currentColor, maxWidth = this.size.width))
    }
}

internal fun DrawScope.drawCheckeredBackground() {
    val darkColor = Color.LightGray
    val lightColor = Color.White

    val gridSizePx = 8.dp.toPx()
    val cellCountX = ceil(this.size.width / gridSizePx).toInt()
    val cellCountY = ceil(this.size.height / gridSizePx).toInt()
    for (i in 0 until cellCountX) {
        for (j in 0 until cellCountY) {
            val color = if ((i + j) % 2 == 0) darkColor else lightColor
            drawRect(color, Offset(i * gridSizePx, j * gridSizePx), Size(gridSizePx, gridSizePx))
        }
    }
}

private fun getPositionFromAlpha(color: HsvColor, maxWidth: Float): Float = maxWidth * (1 - color.alpha)

/** @return new alpha calculated from the maxWidth */
private fun getAlphaFromPosition(x: Float, maxWidth: Float): Float = 1 - x / maxWidth

private fun DrawScope.drawHorizontalSelector(amount: Float) {
    val halfIndicatorThickness = 4.dp.toPx()
    val strokeThickness = 1.dp.toPx()
    drawSelectorIndicator(
        offset = Offset(x = amount - halfIndicatorThickness, y = -strokeThickness),
        selectionSize = Size(halfIndicatorThickness * 2f, this.size.height + strokeThickness * 2),
        strokeThicknessPx = strokeThickness,
    )
}

private fun DrawScope.drawVerticalSelector(amount: Float) {
    val halfIndicatorThickness = 4.dp.toPx()
    val strokeThickness = 1.dp.toPx()
    drawSelectorIndicator(
        offset = Offset(y = amount - halfIndicatorThickness, x = -strokeThickness),
        selectionSize = Size(this.size.width + strokeThickness * 2, halfIndicatorThickness * 2f),
        strokeThicknessPx = strokeThickness,
    )
}

private fun DrawScope.drawSelectorIndicator(offset: Offset, selectionSize: Size, strokeThicknessPx: Float) {
    val selectionStyle = Stroke(strokeThicknessPx)
    drawRect(Color.Gray, topLeft = offset, size = selectionSize, style = selectionStyle)
    drawRect(
        Color.White,
        topLeft = offset + Offset(strokeThicknessPx, strokeThicknessPx),
        size = selectionSize.inset(2 * strokeThicknessPx),
        style = selectionStyle,
    )
}

private fun Size.inset(amount: Float): Size = Size(width - amount, height - amount)
