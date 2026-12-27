package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.app.away.rememberMacAway
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

// The first page of the Board: the one thing that waits for you, the tasks in progress and the projects. The desktop
// has the same in hub/board/first.rs.

// More tasks in progress come with Show all.
private const val GOING = 5

// How often what waits is read while the Board shows.
private const val LOOK_MS = 5_000L

// shared/protocol.ts BoardWait: a build with a question, one that failed or is built, or a plan to read. from is the
// address of the Mac it is on, null for the one in use.
@Serializable
data class BoardWait(
    val kind: String,
    val head: String,
    val text: String,
    val button: String,
    val chat: String,
    val run: String = "",
    val from: String? = null
)

@Serializable
private data class Waits(val rows: List<BoardWait> = emptyList())

// What the Mac in use said last, null until it was asked. mac is the one in use.
class BoardWaits(private val mac: () -> String, private val read: suspend () -> String) {
    var now by mutableStateOf<List<BoardWait>?>(null)
        private set

    suspend fun look() {
        val of = mac()
        val got = attempt { protocolJson.decodeFromString(Waits.serializer(), read()).rows }.getOrNull()
        // You switched Macs while it was read.
        if (of != mac()) return
        // Without an answer what was read before stays.
        now = got ?: now ?: emptyList()
    }

    fun reset() {
        now = null
    }
}

// The words of the top part and what its button does.
internal class Lead(val key: String, val head: String, val text: String, val button: String, val press: () -> Unit)

// A new idea comes after what the server names. Its line says which project was built when it was found.
internal fun leadOf(waits: List<BoardWait>?, rows: BoardRows, links: BoardLinks): Lead? {
    val first = waits?.firstOrNull()
    val idea = rows.idea
    return when {
        first != null -> Lead("${first.kind}:${first.chat}", first.head, first.text, first.button) { links.wait(first) }
        waits == null || idea == null -> null
        else -> Lead("idea:${idea.id}", "${idea.shownTitle} is a new idea", foundIn(rows.projectOf(idea)), "Read it") {
            links.open(idea)
        }
    }
}

private fun foundIn(project: String?) =
    if (project == null) "Mekk found it during a build." else "Mekk found it while it built $project."

// Its button could not open anything while the Mac does not answer.
@Composable
internal fun rememberLead(hub: Hub, rows: BoardRows, links: BoardLinks): Lead? {
    val mac by hub.origin.collectAsStateWithLifecycle()
    WhileStarted(mac) {
        while (true) {
            hub.boardWaits.look()
            delay(LOOK_MS)
        }
    }
    return if (rememberMacAway(hub)) null else leadOf(hub.boardWaits.now, rows, links)
}

@Composable
private fun LeadView(lead: Lead) = Panel(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Tokens.sp2)) {
        Text(lead.head, Modifier.semantics { heading() }, style = Type.headline, color = palette.fgStrong)
        Text(lead.text, style = Type.body, color = palette.fgMuted)
    }
    Rest(lead.key) { Button(lead.button, lead.press, variant = ButtonVariant.Filled) }
}

@Composable
internal fun BoardFirst(
    rows: BoardRows,
    place: BoardPlace,
    lead: Lead?,
    onMove: ((ItemRow) -> Unit)?,
    links: BoardLinks
) {
    var all by rememberSaveable { mutableStateOf(false) }
    StayAtTop(lead?.key, place.first)
    LazyColumn(Modifier.fillMaxSize(), place.first, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        if (lead != null) item(key = "lead") { LeadView(lead) }
        going(rows, all, { all = true }, onMove, links)
        if (rows.first.isEmpty()) return@LazyColumn
        item(key = "projects") { SectionHeader("Projects") }
        items(rows.first, key = { "project:${it.name}" }) { ProjectLine(it, null) { links.project(it.name) } }
    }
}

private fun LazyListScope.going(
    rows: BoardRows,
    all: Boolean,
    onAll: () -> Unit,
    onMove: ((ItemRow) -> Unit)?,
    links: BoardLinks
) {
    val shown = if (all) rows.going else rows.going.take(GOING)
    if (shown.isEmpty()) return
    item(key = "going") { SectionHeader(Column.InProgress.label) }
    items(shown, key = { it.key }) { card ->
        val move = onMove?.let { { it(card) } }
        BoardRow(card, Column.InProgress, rows.projectOf(card), move, { links.open(card) }, opens = true)
    }
    if (shown.size < rows.going.size) item(key = "all") { MoreRow("Show all", onAll) }
}
