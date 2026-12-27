package no.pradhan.agentview.nativeapp.codex.today

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.flow.map
import kotlinx.serialization.json.JsonPrimitive
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.chat.transcript.dayName
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.needs.CardLog
import no.pradhan.agentview.nativeapp.codex.needs.NeedLine
import no.pradhan.agentview.nativeapp.codex.needs.UndoLine
import no.pradhan.agentview.nativeapp.codex.needs.needsNow
import no.pradhan.agentview.nativeapp.codex.overview.HomeDay
import no.pradhan.agentview.nativeapp.codex.overview.allDay
import no.pradhan.agentview.nativeapp.codex.overview.comingMeetings
import no.pradhan.agentview.nativeapp.codex.overview.homeDayOf
import no.pradhan.agentview.nativeapp.codex.plan.notSavedWords
import no.pradhan.agentview.nativeapp.codex.same.goesLine
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.ops.pulls.openPull
import no.pradhan.agentview.nativeapp.sessions.waiting
import no.pradhan.agentview.nativeapp.ui.ChatSign
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.SignIcon

// How many of what needs you show before "N more".
private const val NEEDS_SHOWN = 3

// Where the page of today leads. need opens the page of one thing that needs you.
internal class TodayLinks(
    val row: (Row) -> Unit,
    val meeting: (Row) -> Unit,
    val need: (String) -> Unit,
    val plan: (() -> Unit)?
)

// Where the app opens: what needs you, then the meetings and tasks of today.
@Composable
internal fun TodayPage(
    hub: Hub,
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    links: TodayLinks
) {
    val log = remember(hub) { CardLog(PrefsKeyValue(hub.prefs)) }
    val needs = needsNow(hub, st, profile, now, log)
    val failed = hub.dayPlan.failed.associate { (r, at) -> r.key to at }
    val day = remember(st.items, st.meetings, profile, failed, now / MINUTE_MS) {
        homeDayOf(withTimes(st.items, failed.filterValues { it < dayEnd(now) }), st.meetings, profile, now)
    }
    val same = hub.replies.same
    val goes = same.waiting()
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp16)) {
        goes.forEach {
            UndoLine(goesLine(it, hub.replies.wait), {
                same.undo(it) { row, kept -> actions.edit(row, mapOf("same_ask" to kept)) }
            }, Modifier.padding(horizontal = Tokens.headPad))
        }
        if (needs.isEmpty() && day.empty) {
            val next = "Nothing needs you, and nothing is on your list.${firstAfter(st, profile, now)}"
            return@Column EmptyState("Nothing for today", hint = next, icon = "home", small = false)
        }
        NeedsGroup(needs) { n ->
            when (n) {
                is NeedLine.Pull -> hub.openPull(n.pull)
                is NeedLine.Card -> links.need(n.key)
            }
        }
        GroupName("Today", first = needs.isEmpty(), inset = Tokens.listPad)
        NotSaved(st, failed.keys) { hub.dayPlan.retry(actions) }
        if (day.empty) HintLine("Nothing for today.${firstAfter(st, profile, now)}")
        DayRows(day, st, now, DayDoes(links, actions, failed.keys))
        PlanRow(hub, st, day, links.plan)
    }
}

// " Tomorrow starts at 09:00 with the weekly talk."
private fun firstAfter(st: CodexState, profile: String?, now: Long): String {
    val next = comingMeetings(st.meetings, profile, now).filterNot(::allDay).firstOrNull {
        (it.startsAt ?: 0L) >= dayEnd(now)
    }
    return next?.startsAt?.let { " ${dayName(it, now)} starts at ${clock(it)} with ${meetingTitle(next)}." }.orEmpty()
}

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

@Composable
private fun NeedsGroup(needs: List<NeedLine>, open: (NeedLine) -> Unit) {
    if (needs.isEmpty()) return
    var all by rememberSaveable { mutableStateOf(false) }
    GroupName("Needs you", first = true, inset = Tokens.listPad)
    needs.take(if (all) needs.size else NEEDS_SHOWN).forEach { n -> NeedRow(n) { open(n) } }
    val more = needs.size - NEEDS_SHOWN
    if (!all && more > 0) {
        val lead = @Composable { TileworkIcon("dots", null, Tokens.icon, tint = palette.fgMuted) }
        ListRow("$more more", leading = { Mark(filled = false, lead) }, muted = true, onClick = { all = true })
    }
}

@Composable
private fun Mark(filled: Boolean, icon: @Composable () -> Unit) = Box(
    Modifier.size(Tokens.controlMd).background(if (filled) palette.sunken else Color.Transparent, CircleShape),
    contentAlignment = Alignment.Center
) { icon() }

// Its mark in a circle, its name, and what it wants.
@Composable
private fun NeedRow(n: NeedLine, onOpen: () -> Unit) = ListRow(
    n.title,
    n.line.ifEmpty { null },
    leading = {
        Mark(filled = true) {
            if (n.icon == "question") {
                SignIcon(ChatSign.NeedsYou)
            } else {
                val ink = when {
                    n is NeedLine.Pull -> palette.ok
                    (n as? NeedLine.Card)?.fault == true -> palette.err
                    else -> palette.fg
                }
                TileworkIcon(n.icon, null, Tokens.icon, tint = ink)
            }
        }
    },
    clamp = 2,
    metaClamp = 1,
    dense = true,
    onClick = onOpen
)
