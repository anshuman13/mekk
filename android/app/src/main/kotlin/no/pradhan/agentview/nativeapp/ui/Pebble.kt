package no.pradhan.agentview.nativeapp.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay

private const val BLINKS_MS = 7_000L
private const val SHUT_MS = 140L

// The drawing is 56 wide and starts at 4.
private const val EDGE = 4f
private const val SIDE = 56f
private const val LEAN = 8f
private const val EYE_MID = 28f
private const val EYE_SHUT = 2.4f
private const val MOUTH = 2.6f

private val HEAD = PathParser()
    .parsePathString("M36 6c14 1 23 12 22 26-1 15-12 26-28 26C15 58 5 49 6 35 7 19 20 5 36 6Z").toPath()
private val SMILE = PathParser().parsePathString("M35 41c3 2.5 7 2.8 10 .8").toPath()

private class Eye(val x: Float, val wide: Float, val high: Float) {
    val mid = x + wide / 2
}

private val EYES = listOf(Eye(x = 32f, wide = 6.5f, high = 13f), Eye(x = 44f, wide = 6f, high = 12f))

// Where the light falls and how far it reaches, as parts of the width.
private const val LIGHT_X = 0.34f
private const val LIGHT_Y = 0.24f
private const val REACH = 0.95f

// How far each part goes to white or black, as the light comes from the upper left.
private const val LIT = 0.65f
private const val SOFT = 0.32f
private const val SOFT_AT = 0.3f
private const val PLAIN_AT = 0.7f
private const val DARK = 0.4f

private fun skin(color: Color) = Brush.radialGradient(
    0f to lerp(color, Color.White, LIT),
    SOFT_AT to lerp(color, Color.White, SOFT),
    PLAIN_AT to color,
    1f to lerp(color, Color.Black, DARK),
    center = Offset(EDGE + SIDE * LIGHT_X, EDGE + SIDE * LIGHT_Y),
    radius = SIDE * REACH
)

private fun DrawScope.eye(eye: Eye, shut: Boolean, ink: Color) = rotate(LEAN, Offset(eye.mid, EYE_MID)) {
    val high = if (shut) EYE_SHUT else eye.high
    val round = CornerRadius(minOf(high, eye.wide) / 2)
    drawRoundRect(ink, Offset(eye.x, EYE_MID - high / 2), Size(eye.wide, high), round)
}

// Mordin's face: a pebble that leans and looks aside, in the colour of the theme. The Mac has the same in pebble.rs.
// With `alive` it blinks while it is on screen.
@Composable
fun Pebble(size: Dp, modifier: Modifier = Modifier, alive: Boolean = false) {
    var shut by remember { mutableStateOf(false) }
    WhileStarted(alive) {
        while (alive) {
            delay(BLINKS_MS)
            shut = true
            delay(SHUT_MS)
            shut = false
        }
    }
    val (color, ink) = palette.primary to palette.onPrimary
    val brush = remember(color) { skin(color) }
    Canvas(modifier.size(size).clearAndSetSemantics { }) {
        scale(this.size.width / SIDE, Offset.Zero) {
            translate(-EDGE, -EDGE) {
                drawPath(HEAD, brush)
                EYES.forEach { eye(it, shut, ink) }
                drawPath(SMILE, ink, style = Stroke(MOUTH, cap = StrokeCap.Round))
            }
        }
    }
}
