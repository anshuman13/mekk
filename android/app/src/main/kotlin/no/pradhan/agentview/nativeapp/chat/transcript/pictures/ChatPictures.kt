package no.pradhan.agentview.nativeapp.chat.transcript.pictures

import android.graphics.Bitmap
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Dp
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Loading
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.image
import no.pradhan.agentview.nativeapp.app.sketchLink
import no.pradhan.agentview.nativeapp.chat.design.FrameLook
import no.pradhan.agentview.nativeapp.chat.design.WebFrame
import no.pradhan.agentview.nativeapp.chat.design.isDarkApp
import no.pradhan.agentview.nativeapp.chat.transcript.FoldRow
import no.pradhan.agentview.nativeapp.chat.transcript.Item
import no.pradhan.agentview.nativeapp.chat.transcript.OPEN_TOOL
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.codex.board.rememberSketchDoc
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.ui.LargePictures
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PictureRow
import no.pradhan.agentview.nativeapp.ui.RowPicture
import no.pradhan.agentview.nativeapp.ui.ZoomPicture
import no.pradhan.agentview.nativeapp.ui.decodeSampled
import no.pradhan.agentview.nativeapp.ui.decodeSharp
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.workspace.isSketchPath
import no.pradhan.agentview.nativeapp.workspace.readSketch
import no.pradhan.agentview.nativeapp.workspace.sketchHeading

private const val CACHED = 24
private const val ROW_PX = 1080
private val bitmaps = LruCache<String, Bitmap>(CACHED)
private val PICTURES = setOf("png", "jpg", "jpeg", "gif", "webp")

private fun isPhoto(path: String) = path.substringAfterLast('.', "").lowercase() in PICTURES

// The pictures the chat opened right after each other, under the row of the first one; the rows of the others are
// empty. One sketch alone stays a card that opens its page.
internal fun pictureRuns(oldestFirst: List<FoldRow>): Map<String, List<String>> {
    val out = mutableMapOf<String, List<String>>()
    var run = mutableListOf<Pair<String, String>>()
    fun close() {
        if (run.size > 1 || run.any { isPhoto(it.second) }) {
            run.forEachIndexed { i, (key, _) -> out[key] = if (i == 0) run.map { it.second } else emptyList() }
        }
        run = mutableListOf()
    }
    for (row in oldestFirst) {
        val step = (row as? FoldRow.Row)?.it as? Item.Step
        val path = step?.takeIf { it.use.name == OPEN_TOOL }?.use?.input?.s("path")
        if (path != null && (isSketchPath(path) || isPhoto(path))) run += row.key to path else close()
    }
    close()
    return out
}

// Pictures and sketches of a chat, in a row to swipe. A sketch has a button to its own page in the large view.
@Composable
internal fun ChatPictures(hub: Hub, chat: String, paths: List<String>, side: Dp, modifier: Modifier = Modifier) {
    val pictures = paths.distinct().map { path ->
        if (isSketchPath(path)) sketch(hub, path) else photo(hub, chat, path)
    }
    PictureRow(pictures, modifier, side = side) { start, close ->
        LargePictures("Pictures", pictures, start, close) { shown ->
            if (isSketchPath(shown.key)) {
                Button("Open the sketch", {
                    close()
                    hub.link.value = sketchLink(shown.key)
                }, Modifier.align(Alignment.CenterHorizontally), size = ButtonSize.Sm)
            }
        }
    }
}

private fun photo(hub: Hub, chat: String, path: String) =
    RowPicture(path, path.substringAfterLast('/').substringBeforeLast('.')) { large -> Photo(hub, chat, path, large) }

@Composable
private fun Photo(hub: Hub, chat: String, path: String, large: Boolean) {
    val key = "$chat\n$path"
    // The row keeps its small copies; a large one is read again, as sharp as it is.
    val (load, reload) = rememberLoad(key, large) {
        bitmaps.get(key)?.takeIf { !large } ?: withContext(Dispatchers.Default) {
            val bytes = hub.image(chat, path) ?: throw ApiError("The Mac did not send it")
            val picture = if (large) decodeSharp(bytes) else decodeSampled(bytes, ROW_PX)?.also { bitmaps.put(key, it) }
            picture ?: throw ApiError("It could not be read")
        }
    }
    val picture = load.data ?: bitmaps.get(key)
    when {
        picture != null && large -> ZoomPicture(picture, path.substringAfterLast('/'))
        picture != null -> InRow(picture)
        load.error.isEmpty() -> Loading("Loading the picture")
        else -> NotLoaded("Could not load the picture", small = true, raw = load.error, onRetry = reload)
    }
}

// A tall picture shows its top, a wide one all of itself.
@Composable
private fun InRow(picture: Bitmap) {
    val tall = picture.height > picture.width
    Image(
        remember(picture) { picture.asImageBitmap() },
        null,
        Modifier.fillMaxSize(),
        alignment = if (tall) Alignment.TopCenter else Alignment.Center,
        contentScale = if (tall) ContentScale.Crop else ContentScale.Fit
    )
}

@Composable
private fun sketch(hub: Hub, path: String): RowPicture {
    val (load, reload) = rememberLoad(path) { hub.readSketch(path) }
    val file = load.data
    val html = file?.page?.takeIf { file.problem == null }
    return RowPicture(path, sketchHeading(html.orEmpty(), path)) {
        when {
            html != null -> WebFrame.Show(
                rememberSketchDoc(path, html, phone = file.forPhone, dark = isDarkApp(hub)),
                remember(path) { FrameLook() },
                null,
                Modifier.fillMaxSize()
            )
            file?.problem == "large" -> EmptyState("This sketch is too large to show")
            file != null -> EmptyState("This sketch is gone")
            load.error.isEmpty() -> Loading("Loading the sketch")
            else -> NotLoaded("Could not load the sketch", small = true, raw = load.error, onRetry = reload)
        }
    }
}
