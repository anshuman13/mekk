package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.ui.codeWrap
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.workspace.DiffAround
import no.pradhan.agentview.nativeapp.workspace.DiffHead
import no.pradhan.agentview.nativeapp.workspace.DiffRow
import no.pradhan.agentview.nativeapp.workspace.NumberedDiffView
import no.pradhan.agentview.nativeapp.workspace.PrFile
import no.pradhan.agentview.nativeapp.workspace.langOf
import no.pradhan.agentview.nativeapp.workspace.patchRows
import no.pradhan.agentview.nativeapp.workspace.withGaps

// The lines that show over the one a comment leads to.
private const val OVER = 4

// One file of the pull request with the comments under their lines. It is read once its last line was on screen.
@Composable
internal fun FilePage(hub: Hub, p: PullReading, path: String) {
    val version = p.shown
    val file = version?.file(path)
    if (version == null || file == null) {
        LaunchedEffect(path) { p.go(PullView.Top) }
        return
    }
    val patch = version.patch(path)
    val rows by produceState<List<DiffRow>?>(null, patch, path) {
        value = null
        value = withContext(Dispatchers.Default) { withGaps(patchRows(patch)) }
    }
    rows?.let { FileLines(hub, p, file, it) } ?: Loading("Loading\u2026", small = false)
}

@Composable
private fun FileLines(hub: Hub, p: PullReading, file: PrFile, all: List<DiffRow>) {
    val path = file.path
    val d = p.shown?.d ?: return
    var pressed by remember(path) { mutableStateOf<DiffRow?>(null) }
    val list = p.list(path)
    LaunchedEffect(all) {
        p.jump?.let { (side, line) ->
            // The title is the first item.
            list.scrollToItem(maxOf(0, all.indexOfFirst { it.isAt(side, line) } + 1 - OVER))
            p.jump = null
        }
        if (all.isEmpty()) return@LaunchedEffect
        snapshotFlow { list.isPast(all.size, all.size + 2) }.first { it }
        p.ended(path)
    }
    val threads = d.threads.filter { it.path == path && !it.solved && it.line > 0 }
    val mine = p.review.comments.filter { it.path == path && it.reply == null && !it.gone }
    val around = DiffAround(
        { FileHead(p, file, d.files) },
        { FileFoot(file, d.url, empty = all.isEmpty()) },
        { row ->
            threads.filter { row.isAt(it.side, it.line) }.forEach { ThreadRow(p, it) }
            mine.filter { row.isAt(it.side, it.line) }.forEach { MineRow(p, it) }
        }
    )
    NumberedDiffView(all, langOf(path), codeWrap, list, around, onPress = { pressed = it })
    pressed?.let { row -> LineSheet(hub, p, path, row) { pressed = null } }
}

// Whether item `last` is on the screen to its end, or was scrolled past. A list that still has the lines of another
// version counts another number of items.
private fun LazyListState.isPast(last: Int, count: Int): Boolean {
    val info = layoutInfo
    if (info.totalItemsCount != count || info.visibleItemsInfo.isEmpty()) return false
    val item = info.visibleItemsInfo.firstOrNull { it.index == last }
    return if (item == null) {
        firstVisibleItemIndex > last
    } else {
        item.size > 0 && item.offset + item.size <= info.viewportEndOffset
    }
}

@Composable
private fun FileHead(p: PullReading, f: PrFile, files: List<PrFile>) = Column {
    NewerNote(p)
    val at = "${files.indexOf(f) + 1} of ${files.size}"
    Text(at, Edge.padding(vertical = Tokens.sp2), style = Type.callout, color = palette.fgQuiet)
    DiffHead(f)
}

@Composable
private fun FileFoot(f: PrFile, url: String, empty: Boolean) {
    val text = cutText(f) ?: if (empty) "This file has no lines to show" else return
    val link = openLink()
    Banner(text, Edge.padding(vertical = Tokens.sp6), action = "Open on GitHub", onAction = { link("$url/files") })
}

// The two things a line is pressed for.
@Composable
private fun LineSheet(hub: Hub, p: PullReading, path: String, row: DiffRow, onDismiss: () -> Unit) =
    Sheet(onDismiss, placeText(path, row.no), padded = false, full = false) {
        if (row.line.text.isNotBlank()) Text(row.line.text.trim(), Edge, style = Mono, color = palette.fgMuted)
        val icon = @Composable { name: String -> TileworkIcon(name, null, Tokens.icon, tint = palette.fgMuted) }
        ListRow("Write a comment", leading = { icon("comment") }, onClick = {
            onDismiss()
            p.writing = WriteOn.Line(path, row)
        })
        ListRow("Ask the agent", leading = { icon("sparkle") }, onClick = {
            onDismiss()
            hub.draftPrompt(linePrompt(p.number, path, row))
        })
    }
