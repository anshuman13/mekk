package no.pradhan.agentview.nativeapp.codex.jobs

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.app.hub.fixRoutine
import no.pradhan.agentview.nativeapp.app.hub.stopRoutine
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.jobName
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.codex.tasks.taskRing
import no.pradhan.agentview.nativeapp.codex.wiki.agoText
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.providerLabel
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.WordsBox
import no.pradhan.agentview.nativeapp.ui.shownRows

private const val RUNS_SHOWN = 6
private const val TASKS_SHOWN = 5

// Repo and Provider are not in the routine form, so they keep a picker of their own.
private enum class JobSheet { Form, Repo, Provider, Rename, Delete }

// What Mordin makes of a routine that failed. words is null while he reads the runs.
private class Fix(val words: String? = null, val why: String? = null)

private class JobCtx(
    val hub: Hub,
    val st: CodexState,
    val job: Row,
    val now: Long,
    val actions: TaskActions
) {
    val runs = runsOf(st.runs, job)
    val state = jobState(job, runs, now)
    val canRun = canRunNow(job, runs, now) && !hub.readOnly
    val failed = runs.firstOrNull()?.takeIf { state == JobState.Failed && isEnabled(job) }
    val coding = job.str("repo") != null
    val fixes = !coding && !hub.readOnly
}

// A routine: what it does, its failure with a way out, its runs, the tasks it added, and when it runs, when it tells
// you, what it may use and its account.
@Composable
fun JobPageView(
    hub: Hub,
    st: CodexState,
    job: Row,
    now: Long,
    actions: TaskActions,
    onTask: (Row) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier
) {
    val c = remember(st.runs, st.paused, job, now) { JobCtx(hub, st, job, now, actions) }
    var sheet by rememberSaveable(job.key) { mutableStateOf<JobSheet?>(null) }
    var run by remember(job.key) { mutableStateOf<Row?>(null) }
    val servers = rememberMcpProbe(hub).names
    val open = { to: JobSheet -> if (!hub.readOnly) sheet = to }
    val ask: (Row, String) -> Unit = { r, output ->
        hub.askCodex(runAsk(jobName(job), r.long("started_at") ?: 0L, output), job.profile)
    }
    Column(modifier.fillMaxSize()) {
        WhereHeader("sync", "Routines", onBack) { if (!hub.readOnly) JobDots(c, open, ask) }
        LazyColumn(Modifier.weight(1f)) {
            item(key = "head") {
                LargeTitle(jobName(job))
                PageLine(whenLine(c))
                c.failed?.let { Failure(c, it) }
                SaidText(
                    job.str("prompt")?.ifEmpty { null } ?: "No instructions",
                    Modifier.clickable { open(JobSheet.Form) }
                )
            }
            runRows(c) { run = it }
            item(key = "tasks") { JobTasks(c, onTask) }
            item(key = "settings") { JobSettings(c, servers, open) }
            item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
        }
        if (!hub.readOnly) JobFoot(c)
    }
    JobSheets(c, sheet, onBack) { sheet = null }
    run?.let { r ->
        RunSheet(r, now, if (hub.readOnly) null else ({ output -> ask(r, output) })) { run = null }
    }
}

private fun whenLine(c: JobCtx): String {
    val words = describeSchedule(c.job.str("schedule"))
    if (!isEnabled(c.job)) return "$words. It is off"
    val next = routineEnds(c.job, c.runs, c.st.paused, c.now)
    return when (c.state) {
        JobState.Running, JobState.Queued -> "$words. ${next.first}"
        else -> next.second?.let { "$words, next $it" } ?: words
    }
}

@Composable
private fun JobDots(c: JobCtx, open: (JobSheet) -> Unit, ask: (Row, String) -> Unit) = RoundMore { close ->
    val last = c.runs.firstOrNull { !it.str("output").isNullOrEmpty() }
    val entries = listOfNotNull(
        MenuEntry("Rename", "edit") { open(JobSheet.Rename) },
        last?.let { r -> MenuEntry("Ask about the last run", "sparkle") { ask(r, r.str("output").orEmpty()) } },
        MenuEntry("Delete", "trash", danger = true) { open(JobSheet.Delete) }
    )
    MenuEntries(entries, close)
}

@Composable
private fun JobSheets(c: JobCtx, sheet: JobSheet?, onBack: () -> Unit, close: () -> Unit) {
    val (hub, job) = c.hub to c.job
    when (sheet) {
        JobSheet.Form -> EditRoutineSheet(hub, c.actions, job, close)
        JobSheet.Repo -> JobRepoSheet(hub, job, close)
        JobSheet.Provider -> JobProviderSheet(hub, job, close)
        JobSheet.Rename -> TextDialog("Rename", jobName(job), "Save", { name ->
            if (name.isNotBlank()) c.actions.change(job, mapOf("name" to name.trim()), "Renamed")
        }, close)
        JobSheet.Delete ->
            ConfirmDialog("Delete this routine?", "Its runs go with it. The tasks it added stay.", "Delete", {
                deleteJob(c.actions, job)
                onBack()
            }, onDismiss = close)
        null -> {}
    }
}

// Why the last run failed, and what Mordin makes of it. New words are only used when you say so.
@Composable
private fun Failure(c: JobCtx, run: Row) = Column {
    var fix by remember(run.id) { mutableStateOf<Fix?>(null) }
    val scope = rememberCoroutineScope()
    val ask = {
        fix = Fix()
        scope.launch { fix = readFix(c) }
        Unit
    }
    val now = fix
    WordsBox("It failed", runTime(run, c.now).orEmpty()) {
        Text(runTitle(run), style = Type.body, color = palette.fg)
        now?.why?.let { Text(it, style = Type.subheadline, color = palette.fgMuted) }
        // None while he reads or has new words.
        val asks = now == null || now.why != null
        if (asks && c.fixes) {
            Button(if (now == null) "Ask Mordin to fix it" else "Try again", ask, variant = ButtonVariant.Filled)
        }
    }
    if (now != null && now.why == null) NewWords(c, now.words) { fix = null }
}

private suspend fun readFix(c: JobCtx): Fix = attempt { c.hub.fixRoutine(c.job) }
    .fold({ if (it.isEmpty()) Fix(why = NO_BETTER) else Fix(it) }, { Fix(why = it.message ?: NO_BETTER) })

@Composable
private fun NewWords(c: JobCtx, words: String?, onNo: () -> Unit) = WordsBox("New words", "") {
    Text(words ?: "Mordin reads the last three runs...", style = Type.body, color = palette.fg)
    if (words != null) {
        ButtonRow {
            Button("No", onNo)
            Button("Use these and run", {
                val patch = mapOf("prompt" to words, "next_run_at" to System.currentTimeMillis())
                c.actions.change(c.job, patch, "Starts within a minute")
            }, variant = ButtonVariant.Filled, enabled = c.canRun)
        }
    }
}

private const val NO_BETTER = "Mordin found no better words"

private fun LazyListScope.runRows(c: JobCtx, onRun: (Row) -> Unit) {
    if (c.runs.isEmpty()) return
    item(key = "runs") { GroupName("Runs", first = false) }
    items(c.runs.take(RUNS_SHOWN), key = { it.id }) { r ->
        val lead = when (r.str("status")) {
            "running" -> RowLead.Icon("mark-working")
            "ok" -> RowLead.Icon("check", ready = true)
            else -> RowLead.Icon("error", fault = true)
        }
        ItemRow(runTitle(r), { onRun(r) }, lead, time = runTime(r, c.now))
    }
}

@Composable
private fun JobTasks(c: JobCtx, onTask: (Row) -> Unit) = Column {
    val tasks = remember(c.st.items, c.job.key, c.job.str("name")) { tasksOf(c.st.items, c.job) }
    var all by rememberSaveable(c.job.key) { mutableStateOf(false) }
    val shown = shownRows(tasks.size, all, TASKS_SHOWN)
    if (tasks.isNotEmpty()) GroupName("Tasks it added", first = false)
    tasks.take(shown).forEach { t ->
        ItemRow(shownTitle(t), { onTask(t) }, RowLead.Ring(taskRing(t)), time = agoText(t.madeAt, c.now))
    }
    if (shown < tasks.size) MoreRow("Show ${tasks.size - shown} more", { all = true })
}

@Composable
private fun JobSettings(c: JobCtx, servers: List<String>, open: (JobSheet) -> Unit) {
    val job = c.job
    val fields = jobFields(job)
    val rows = listOfNotNull(
        Triple("When", describeSchedule(job.str("schedule")), JobSheet.Form),
        Triple("Tells me", if (job.long("quiet") == 1L) "When it found something" else "Every time", JobSheet.Form)
            .takeIf { fields.quiet },
        Triple("May use", usesLine(job, servers), JobSheet.Form).takeIf { fields.tools },
        Triple("Works in", repoLabel(job.str("repo")) ?: "No folder", JobSheet.Repo),
        Triple("Provider", providerLabel(jobProvider(job)), JobSheet.Provider).takeIf { fields.provider },
        Triple("Runs as", accountLine(job.str("account")), JobSheet.Form).takeIf { fields.account }
    )
    Group(Modifier.padding(top = Tokens.sp8)) {
        rows.forEachIndexed { i, (title, value, to) ->
            if (i > 0) Hairline()
            SettingsRow(title, value = value, onClick = if (c.hub.readOnly) null else ({ open(to) }))
        }
    }
    if (fields.tools && usesBrowser(job.str("tools"))) Footnote(BROWSER_WARNS)
    jobFootnotes(job).forEach { Footnote(it) }
}

@Composable
private fun JobFoot(c: JobCtx) = FootButtons(c.hub.shell.snackFloor) {
    val scope = rememberCoroutineScope()
    val on = isEnabled(c.job)
    when {
        // One with a folder is a session, which has a Stop of its own.
        c.state == JobState.Running && !c.coding -> FootButton("Stop", {
            scope.launch {
                attempt { c.hub.stopRoutine(c.job) }.onFailure { c.hub.notify("Not stopped") }
                c.hub.codex.sync()
            }
        })
        on -> {
            FootButton("Turn off", { toggleJob(c.hub, c.job, false) })
            FootButton("Run now", { runJobNow(c.hub, c.actions, c.job) }, filled = true, enabled = c.canRun)
        }
        else -> {
            FootButton("Run now", { runJobNow(c.hub, c.actions, c.job) }, enabled = c.canRun)
            FootButton("Turn on", { toggleJob(c.hub, c.job, true) }, filled = true)
        }
    }
}
