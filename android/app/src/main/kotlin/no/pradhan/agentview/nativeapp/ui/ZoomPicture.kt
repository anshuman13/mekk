package no.pradhan.agentview.nativeapp.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.center
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.toSize

private const val MOST = 16f

// Android draws no bitmap over 100 MB, and one pixel takes four bytes.
private const val MOST_PIXELS = 16_000_000L
private const val MOST_SIDE = 8192

// How far a picture is zoomed, 1 being fitted to the page, and how far it is moved from the middle.
private class PictureZoom(private val picture: Bitmap) {
    var scale by mutableFloatStateOf(1f)
        private set
    var shift by mutableStateOf(Offset.Zero)
        private set

    // One finger on a fitted picture is left to the page.
    fun takes(event: PointerEvent) = scale > 1f || event.changes.count { it.pressed } > 1

    fun follow(event: PointerEvent, page: Size) {
        val spot = event.calculateCentroid(useCurrent = false)
        if (spot != Offset.Unspecified) {
            val next = (scale * event.calculateZoom()).coerceIn(1f, MOST)
            val from = spot - page.center
            shift = inside(from - (from - shift) * (next / scale) + event.calculatePan(), next, page, picture)
            scale = next
        }
        event.changes.forEach { if (it.positionChanged()) it.consume() }
    }
}

// A picture fitted to the page. A pinch zooms it around the fingers, and a drag moves it once it is zoomed.
@Composable
fun ZoomPicture(picture: Bitmap, name: String, modifier: Modifier = Modifier) {
    val zoom = remember(picture) { PictureZoom(picture) }
    Box(
        modifier.fillMaxSize().clipToBounds().pointerInput(zoom) {
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false)
                do {
                    val event = awaitPointerEvent()
                    if (zoom.takes(event)) zoom.follow(event, size.toSize())
                } while (event.changes.any { it.pressed })
            }
        }
    ) {
        Image(
            picture.asImageBitmap(),
            name,
            Modifier.fillMaxSize().graphicsLayer {
                scaleX = zoom.scale
                scaleY = zoom.scale
                translationX = zoom.shift.x
                translationY = zoom.shift.y
            },
            contentScale = ContentScale.Fit
        )
    }
}

// Keeps the picture's edges at or outside the page's, and the picture centred where it is smaller.
private fun inside(shift: Offset, scale: Float, page: Size, picture: Bitmap): Offset {
    val fit = minOf(page.width / picture.width, page.height / picture.height) * scale
    val x = ((picture.width * fit - page.width) / 2).coerceAtLeast(0f)
    val y = ((picture.height * fit - page.height) / 2).coerceAtLeast(0f)
    return Offset(shift.x.coerceIn(-x, x), shift.y.coerceIn(-y, y))
}

// As sharp as Android can draw it, so that text is still clear when it is zoomed.
fun decodeSharp(bytes: ByteArray): Bitmap? {
    val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, o)
    var sample = 1
    while (
        o.outWidth.toLong() / sample * (o.outHeight / sample) > MOST_PIXELS ||
        maxOf(o.outWidth, o.outHeight) / sample > MOST_SIDE
    ) {
        sample *= 2
    }
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
}

// As small as it may be at this width.
fun decodeSampled(bytes: ByteArray, maxWidth: Int): Bitmap? {
    val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, o)
    var sample = 1
    while (o.outWidth / (sample * 2) >= maxWidth) sample *= 2
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
}
