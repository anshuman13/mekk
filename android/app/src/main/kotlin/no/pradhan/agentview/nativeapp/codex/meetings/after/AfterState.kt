package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import no.pradhan.agentview.nativeapp.codex.CodexStore
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.finance.words
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.sendFailure
import java.io.IOException

private const val POLL_MS = 200L

// How long an answer or the notes may take to reach the hub before a look is given up.
private const val REACH_MS = 30_000L

// The Decisions page is on screen, which shows meetings without a summary too.
const val DECISIONS_OPEN = "decisions"

// What the hub is asked for: the recording once more, or your notes, and which kind of summary.
interface SummaryReads {
    // How many summaries were saved: 0 when nothing was found.
    suspend fun read(m: Row, look: Look, format: String?): Int
    suspend fun stop(m: Row)
}

// The looks that run, by the key of their meeting, and the meetings whose last one found nothing.
data class Looks(val running: Map<String, Look> = emptyMap(), val nothing: Set<String> = emptySet())

// What the pages of the meetings that are over keep while the app runs, so a look goes on when you leave the page, and
// Undo and Back find the ticks.
class AfterState(
    private val scope: CoroutineScope,
    private val store: CodexStore,
    private val reads: SummaryReads,
    private val allowed: () -> Boolean,
    private val say: (String) -> Unit
) {
    val looks = MutableStateFlow(Looks())

    // The tasks without a tick, by the key of their meeting.
    val off = MutableStateFlow<Map<String, Set<String>>>(emptyMap())

    // The meeting whose page shows, or DECISIONS_OPEN.
    var open: String? = null

    private val jobs = HashMap<String, Job>()

    fun tick(meeting: String, task: String) = off.update { all ->
        val had = all[meeting].orEmpty()
        all + (meeting to if (task in had) had - task else had + task)
    }

    // first is what the hub must have of the meeting before it starts.
    fun look(m: Row, look: Look, format: String? = null, first: Map<String, Any?> = emptyMap()) {
        if (m.key in jobs || !allowed()) return
        if (first.isNotEmpty() && !store.update(m, first)) return
        looks.update { Looks(it.running + (m.key to look), it.nothing - m.key) }
        val job = scope.launch(start = CoroutineStart.LAZY) {
            val got = attempt {
                reach(m)
                reads.read(m, look, format)
            }
            jobs -= m.key
            looks.update { l ->
                Looks(l.running - m.key, if (got.getOrNull() == 0) l.nothing + m.key else l.nothing)
            }
            store.sync()
            tell(m, got)
        }
        jobs[m.key] = job
        job.start()
    }

    // The answer that still comes changes nothing.
    fun stop(m: Row) {
        val job = jobs.remove(m.key) ?: return
        job.cancel()
        looks.update { it.copy(running = it.running - m.key) }
        scope.launch { attempt { reads.stop(m) } }
    }

    private suspend fun reach(m: Row) {
        if (!store.current(m).dirty) return
        withTimeoutOrNull(REACH_MS) {
            while (store.current(m).dirty) {
                store.sync()
                delay(POLL_MS)
            }
        } ?: throw IOException("Mordin did not answer")
    }

    // Without a summary the page itself says what came of it. A meeting that was left says nothing.
    private fun tell(m: Row, got: Result<Int>) {
        val now = store.current(m)
        if (open != m.key && open != DECISIONS_OPEN) return
        val silent = open == m.key && !hasSummary(now)
        val e = got.exceptionOrNull()
        when {
            e != null -> if (!silent || e is IOException || now.str("transcript") != "failed") {
                say("The summary could not be made: ${sendFailure(e).text}")
            }
            got.getOrNull() == 0 && !silent -> say("Mekk found no recording")
        }
    }
}

// Which page shows, as long as it does.
@Composable
internal fun TellOpen(state: AfterState, page: String) = DisposableEffect(page) {
    state.open = page
    onDispose { if (state.open == page) state.open = null }
}

// The pin of these words, also when the summary was made again since.
fun pinOf(actions: List<Row>, words: String): Row? =
    actions.firstOrNull { r -> r.status == "note" && listOf(r.text, r.title).any { it?.trim() == words } }
