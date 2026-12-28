package no.pradhan.agentview.nativeapp.codex.today

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.flow.map
import kotlinx.serialization.json.JsonPrimitive
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.ReplyOps
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.needs.CardLog
import no.pradhan.agentview.nativeapp.codex.needs.needsNow
import no.pradhan.agentview.nativeapp.codex.needs.pullLine
import no.pradhan.agentview.nativeapp.codex.overview.HomeDay
import no.pradhan.agentview.nativeapp.codex.overview.homeDayOf
import no.pradhan.agentview.nativeapp.codex.overview.taskKey
import no.pradhan.agentview.nativeapp.codex.plan.notSavedWords
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.Pebble
import no.pradhan.agentview.nativeapp.ui.RowLead

// How many things stand open.
private const val MOST = 4
private const val GLOW = 0.12f
private const val GLOW_AT = 0.12f

// A theme without a colour would only turn grey.
private fun glowOf(c: Color) =
    if (maxOf(c.red, c.green, c.blue) - minOf(c.red, c.green, c.blue) < GLOW) Color.Transparent else c.copy(GLOW)

// Where the page of today leads. need opens the page of one thing that needs you.
internal class TodayLinks(
    val row: (Row) -> Unit,
    val meeting: (Row) -> Unit,
    val need: (String) -> Unit,
    val plan: (() -> Unit)?
)

// Where the app opens. Mordin says what matters now, each thing with what can be done at once; the rest is a line that
// opens. The Mac has the same in front.rs.
@Composable
internal fun TodayPage(
    hub: Hub,
    st: CodexState,
    profile: String?,
    now: Long,
    acts: HomeActs,
    links: TodayLinks
) {
    val actions = acts.tasks
    val log = remember(hub) { CardLog(PrefsKeyValue(hub.prefs)) }
    val needs = needsNow(hub, st, profile, now, log)
    val failed = hub.dayPlan.failed.associate { (r, at) -> r.key to at }
    val day = remember(st.items, st.meetings, profile, failed, now / MINUTE_MS) {
        homeDayOf(withTimes(st.items, failed.filterValues { it < dayEnd(now) }), st.meetings, profile, now)
    }
    val tasks = remember(day) { (day.late + day.before + day.after + day.any).filterNot { it.meeting } }
    // One on its way out is over, unless it fails.
    val going = hub.replies.wait.held.mapTo(HashSet(), ::taskKey)
    val blocks = remember(needs, st.briefs, tasks, going) {
        val due = tasks.map { it.key }.toSet()
        val more = st.items.filter { it.key in due }.map(::taskLine) + needs.pulls.map { pullLine(it, now) }
        blocksOf(needs.lines.filter { it.key !in going }, mattersOf(st.briefs), more.filter { it.key !in going })
    }
    val (shown, rest) = blocks.take(MOST) to blocks.drop(MOST).flatMap { it.things }
    val soon = remember(st.meetings, profile, now / MINUTE_MS) { soonOf(st, profile, now) }
    val left = tasks.filter { t -> shown.none { b -> b.things.any { it.key == taskKey(t.key) } } }
    val clear = Color.Transparent
    val glow = Brush.verticalGradient(0f to clear, GLOW_AT to glowOf(palette.primary), 1f to clear)
    Column(
        Modifier.fillMaxSize().background(glow).verticalScroll(rememberScrollState())
            .padding(horizontal = Tokens.listPad).padding(bottom = Tokens.sp16),
        verticalArrangement = Arrangement.spacedBy(Tokens.sp12)
    ) {
        val calm = shown.isEmpty() && soon == null
        Box(Modifier.fillMaxWidth().padding(top = Tokens.sp4), contentAlignment = Alignment.Center) {
            Pebble(if (calm) Tokens.touch * 2 else Tokens.touch, alive = true)
        }
        GoingOut(hub, st, actions)
        soon?.let { SoonMeeting(it, now, links) }
        if (calm) Calm(st, now) else if (shown.isNotEmpty()) Says(opening(shown.size, rest.isNotEmpty(), now))
        Blocks(hub, shown, acts, links)
        RestLine(hub, rest, links)
        NotSaved(st, failed.keys) { hub.dayPlan.retry(actions) }
        TasksLine(left, now) {
            DayRows(left, st, now, DayDoes(links, actions, failed.keys))
            PlanRow(hub, st, day, links.plan)
        }
    }
}

// What a press on Home does: the tasks, and the replies that go out.
internal class HomeActs(val tasks: TaskActions, val replies: ReplyOps)

@Composable
private fun NotSaved(st: CodexState, failed: Set<String>, onRetry: () -> Unit) {
    val missed = st.items.filter { it.key in failed && !it.deleted && it.status == "open" }
    if (missed.isEmpty()) return
    Banner(
        notSavedWords(missed.map(::taskTitle)),
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        status = Status.Neutral,
        action = "Retry",
        onAction = onRetry
    )
}

private fun withTimes(items: List<Row>, times: Map<String, Long>) = if (times.isEmpty()) {
    items
} else {
    items.map { r -> times[r.key]?.let { r.copy(f = r.f + ("at" to JsonPrimitive(it))) } ?: r }
}

// Not there without a task to plan.
@Composable
private fun PlanRow(hub: Hub, st: CodexState, day: HomeDay, onPlan: (() -> Unit)?) {
    val keys = (day.late + day.before + day.after + day.any).filterNot { it.meeting }.mapTo(HashSet()) { it.key }
    if (onPlan == null || keys.isEmpty()) return
    val planned = hub.dayPlan.isPlanned(st.items.filter { it.key in keys })
    ItemRow(if (planned) "Change the plan" else "Plan my day", onPlan, RowLead.Icon("clock"), low = true)
}
