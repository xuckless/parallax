// Ported from expo/expo packages/expo-ui/android/src/main/java/expo/modules/ui/HostView.kt (ExpoColorScheme
// .defaultColorScheme, Content) and colors/MaterialColors.kt (isDynamicColorSupported)
// @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see
// third_party/expo/LICENSE.
package io.github.xuckless.parallax.inlay

import android.os.Build
import android.util.Log
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/**
 * Material 3 around a kind's content: light or dark as the app's theme (ComposeInlayView.dark), the person's own
 * colours on Android 12 and later, `tintColor` (ARGB) in place of the scheme's accent.
 */
@Composable
fun InlayMaterialTheme(tintColor: Int? = null, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val dark = isSystemInDarkTheme()
    val dynamic = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val scheme =
        remember(context, dark, tintColor) {
            val base =
                when {
                    dynamic && dark -> dynamicDarkColorScheme(context)
                    dynamic -> dynamicLightColorScheme(context)
                    dark -> darkColorScheme()
                    else -> lightColorScheme()
                }
            tintColor?.let { base.tinted(Color(it)) } ?: base
        }
    MaterialTheme(colorScheme = scheme) {
        // Material3's `MaterialTheme` does not provide `LocalContentColor` — only `Surface` does — so without this a
        // `Text` or `Icon` with no explicit color falls back to the `Color.Black` default of `LocalContentColor` and is
        // unreadable in the dark color scheme.
        CompositionLocalProvider(LocalContentColor provides scheme.onSurface, content = content)
    }
}

/** The accent roles Material's components draw with, all from one colour. */
private fun ColorScheme.tinted(tint: Color): ColorScheme {
    val onTint = if (tint.luminance() > 0.4f) Color.Black else Color.White
    // A quarter of the tint over the surface: what tonal buttons, selected tabs and a slider's track rest on.
    val container = tint.copy(alpha = 0.24f).compositeOver(surface)
    return copy(
        primary = tint,
        onPrimary = onTint,
        primaryContainer = tint,
        onPrimaryContainer = onTint,
        secondary = tint,
        onSecondary = onTint,
        secondaryContainer = container,
        onSecondaryContainer = onSurface,
    )
}

/** An [InlayIcon]'s `svgPath`: path data in a 24 × 24 box, stroked 2 wide with round ends (Lucide's form). */
@Composable
fun strokedSvgPath(path: String): ImageVector =
    remember(path) {
        val nodes =
            try {
                PathParser().parsePathString(path).toNodes()
            } catch (error: IllegalArgumentException) {
                Log.e("ParallaxInlay", "an icon's path does not parse", error)
                emptyList()
            }
        ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f)
            .addPath(
                pathData = nodes,
                // Icon() draws its own colour over it.
                stroke = SolidColor(Color.Black),
                strokeLineWidth = 2f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            )
            .build()
    }
