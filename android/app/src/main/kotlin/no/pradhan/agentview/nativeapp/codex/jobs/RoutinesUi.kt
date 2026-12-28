package no.pradhan.agentview.nativeapp.codex.jobs

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.stateLine
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.chatCrons
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.RefusedLine
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.WORK
import no.pradhan.agentview.nativeapp.codex.jobName
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.select

private const val PRESETS = 3

// Everything that runs by itself: the routines that failed, those that are on, the timers of open sessions, and those
// that are off or have run.
@Composable
fun RoutinesPage(
    hub: Hub,
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    nav: RoutineNav,
    modifier: Modifier = Modifier
) {
    var making by rememberSaveable { mutableStateOf<RoutineForm?>(null) }
    val chats by hub.store.state.select { openChats(it.live) }
    val crons = rememberChatCrons(hub, chats)
    val byJob = remember(st.runs) { runsByJob(st.runs) }
    val groups = remember(st.jobs, profile, byJob, crons, chats, now) {
        routineGroups(jobsOf(st.jobs, profile), byJob, crons, chats, now)
    }
    val form = making
    if (form != null) {
        return NewRoutinePage(
            hub,
            profile ?: WORK,
            form,
            { actions.create(it, "The routine is made") }
        ) { making = null }
    }
    val rows = JobRows(hub, st, byJob, actions, now, nav.onOpen)
    val (failed, on) = groups.routines.partition { jobState(it, byJob.of(it), now) == JobState.Failed }
    Column(modifier.fillMaxSize()) {
        WhereHeader(null, "", nav.onBack) {
            if (!hub.readOnly) RoundAction("plus", "New routine", { making = RoutineForm() })
        }
        LazyColumn(Modifier.fillMaxWidth()) {
            item(key = "title") { LargeTitle("Routines") }
            item(key = "stale") { RefusedLine(st, now, hub::lookAgain, Modifier.padding(horizontal = Tokens.listPad)) }
            if (groups.routines.isEmpty() && groups.folded.isEmpty()) {
                noRoutines(hub.readOnly) { making = it?.let(::presetForm) ?: RoutineForm() }
            }
            routines("Failed", failed, rows)
            routines("On", on.sortedBy { it.long("next_run_at") ?: Long.MAX_VALUE }, rows)
            if (groups.inChats.isNotEmpty()) item(key = "chats") { GroupName("Set by a session", first = false) }
            items(groups.inChats.withIndex().toList(), key = { "chat-${it.index}" }) { (_, t) ->
                val words = t.cron.text.ifEmpty { t.chat.title }
                val open = { nav.onChat(t.chat.session) }
                ItemRow(words, open, RowLead.None, line = t.chat.title, time = timerTime(t.cron, now))
            }
            routines("Off", groups.folded, rows)
            item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
        }
    }
}

// What every routine row on the page needs beside its own job.
private class JobRows(
    val hub: Hub,
    val st: CodexState,
    val byJob: Map<Pair<String, String?>, List<Row>>,
    val actions: TaskActions,
    val now: Long,
    val onOpen: (Row) -> Unit
)

private fun LazyListScope.routines(name: String, jobs: List<Row>, rows: JobRows) {
    if (jobs.isEmpty()) return
    item(key = "group-$name") { GroupName(name, first = name == "Failed") }
    items(jobs, key = { it.key }) { JobRow(rows, it) }
}

// Read when the page opens and when a chat starts or ends a turn, which is when its timers change. A Mac without the
// route shows none.
@Composable
private fun rememberChatCrons(hub: Hub, chats: List<OpenChat>): List<ChatCron> {
    val origin by hub.origin.collectAsStateWithLifecycle()
    var crons by remember(hub, origin) { mutableStateOf(emptyList<ChatCron>()) }
    val running = chats.filter { it.running }.map { it.id }.sorted()
    WhileStarted(origin, running) { attempt { hub.chatCrons() }.onSuccess { crons = it } }
    return crons
}

// Three to start from, and one of your own.
private fun LazyListScope.noRoutines(readOnly: Boolean, onPick: (JobPreset?) -> Unit) {
    item(key = "none") { PageLine("What should Mordin do by itself?", Modifier.padding(bottom = Tokens.sp4)) }
    if (readOnly) return
    items(JOB_PRESETS.take(PRESETS), key = { it.name }) { p ->
        ItemRow(p.name, { onPick(p) }, RowLead.Icon("history"), line = describeSchedule(p.schedule))
    }
    item(key = "own") { ItemRow("Write your own", { onPick(null) }, RowLead.Icon("add")) }
}

@Composable
private fun JobRow(rows: JobRows, j: Row) {
    val own = rows.byJob.of(j)
    val (line, next) = routineEnds(j, own, rows.st.paused, rows.now)
    val failed = isEnabled(j) && jobState(j, own, rows.now) == JobState.Failed
    ItemRow(
        jobName(j),
        { rows.onOpen(j) },
        RowLead.None,
        line = if (failed) stateLine("Failed", palette.err, line) else line,
        time = next,
        menu = if (rows.hub.readOnly) {
            null
        } else {
            { close -> JobMenu(rows.hub, rows.actions, j, canRunNow(j, own, rows.now), close) }
        }
    )
}
