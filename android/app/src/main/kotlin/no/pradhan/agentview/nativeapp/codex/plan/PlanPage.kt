package no.pradhan.agentview.nativeapp.codex.plan

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.RowTime
import io.github.anshuman13.tilework.SnackFloor
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.overview.homeDayOf
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.tasks.withEstimate
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.StateRing
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.codex.Row as HubRow

// Plan my day, behind Today: a time for each task between the meetings. The rules and words are in PlanDay.kt.

const val PLAN_ROUTE = "today:plan"
private const val NEXT_ROUTE = "today:plan:tomorrow"

internal class PlanLinks(
    val open: (HubRow) -> Unit,
    val push: (String) -> Unit,
    val pop: () -> Unit,
    val floor: SnackFloor
)

private class PlanView(val plan: Plan, val tasks: Map<String, HubRow>, val around: List<Around>)

private class PlanDoes(val desk: DayPlan, val actions: TaskActions, val links: PlanLinks, val on: On) {
    fun takes(r: HubRow, min: Int) {
        val title = r.str("title").orEmpty().ifBlank { taskTitle(r) }
        actions.edit(r, mapOf("title" to withEstimate(title, min)))
    }

    fun leaveOut(r: HubRow) {
        desk.leaveOut(r, on)
        actions.undoable("${taskTitle(r)} is left out") { desk.takeIn(r, on) }
    }
}

@Composable
private fun rememberPlan(st: CodexState, profile: String?, now: Long, on: On, out: Set<String>): PlanView =
    remember(st.items, st.meetings, profile, on, out, now / MINUTE_MS) {
        val day = homeDayOf(st.items, st.meetings, profile, now)
        val tasks = st.items.associateBy { it.key }
        val jobs = jobsOf(day, tasks, on, now)
        val ours = jobs.mapTo(HashSet()) { it.key }
        val busy = aroundOf(st.items, st.meetings, profile, on.day(now), ours)
        val plan = planOf(jobs, out, busy.map { it.span }, on.day(now), now)
        PlanView(plan, tasks.filterKeys { it in ours }, busy.filter { maxOf(it.span.first, it.span.second) > now })
    }

@Composable
internal fun PlanPage(
    route: String,
    st: CodexState,
    profile: String?,
    now: Long,
    desk: DayPlan,
    actions: TaskActions,
    links: PlanLinks
) = Column(Modifier.fillMaxSize()) {
    val on = if (route == NEXT_ROUTE) On.Tomorrow else On.Today
    val view = rememberPlan(st, profile, now, on, desk.out(on))
    val does = PlanDoes(desk, actions, links, on)
    WhereHeader("home", "Today", links.pop)
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp16)) {
        LargeTitle(on.title)
        val why = view.plan.full
        if (why != null) SaidText(why)
        PlanRows(view, does)
    }
    FootButtons(links.floor) { PlanButtons(view, does) }
}

@Composable
private fun PlanButtons(view: PlanView, does: PlanDoes) {
    val (slots, long) = view.plan.slots to view.plan.long.map { it.key }
    val today = does.on == On.Today
    val out = today && does.desk.out(does.on).any { it in view.tasks }
    if (view.plan.full != null && today) {
        FootButton("Plan tomorrow", {
            // It takes the place of this page, so Back goes to Today.
            does.links.pop()
            does.links.push(NEXT_ROUTE)
        }, filled = true)
    } else if (slots.isNotEmpty() || long.isNotEmpty() || out) {
        FootButton(if (today) "Put these in my day" else "Put these in tomorrow", {
            does.desk.put(slots, view.tasks, does.on, does.actions, long)
            does.links.pop()
        }, filled = true)
    }
}

@Composable
private fun PlanRows(view: PlanView, does: PlanDoes) {
    val rows = view.around.map { it.span.first to (it as Any) } + view.plan.slots.map { it.at to (it as Any) }
    rows.sortedBy { it.first }.forEach { (at, it) ->
        when (it) {
            // A meeting stays where it is.
            is Around -> PlanRow(clock(at), it.title, null, { does.links.open(it.row) })
            is Slot -> view.tasks[it.key]?.let { r -> TaskSlot(clock(at), r, it, does) }
        }
    }
    if (view.plan.long.isEmpty()) return
    GroupName(if (does.on == On.Today) "No room today, goes to tomorrow" else "No room tomorrow", first = false)
    view.plan.long.forEach { s -> view.tasks[s.key]?.let { TaskSlot(null, it, s, does) } }
}

// A tap gives its length and Not today.
@Composable
private fun TaskSlot(time: String?, r: HubRow, s: Slot, does: PlanDoes) = Box {
    var open by remember { mutableStateOf(false) }
    PlanRow(time, taskTitle(r), shortLength(s.min)) { open = true }
    Menu(open, { open = false }, round = true) {
        val pick = { run: () -> Unit ->
            open = false
            run()
        }
        ASKED.forEach { min ->
            MenuItem(shortLength(min), "clock", { pick { does.takes(r, min) } }, checked = min == s.min)
        }
        MenuSeparator()
        MenuItem("Open task", "checklist", { pick { does.links.open(r) } })
        MenuItem(if (does.on == On.Today) "Not today" else "Not tomorrow", "close", { pick { does.leaveOut(r) } })
    }
}

@Composable
private fun PlanRow(time: String?, title: String, length: String?, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = Tokens.touch)
        .padding(horizontal = Tokens.headPad, vertical = Tokens.sp4),
    Arrangement.spacedBy(Tokens.sp6),
    Alignment.CenterVertically
) {
    if (time == null) StateRing(RingState.Task) else RowTime(time)
    Text(title, Modifier.weight(1f), style = Type.body, color = palette.fg)
    if (length != null) RowTime(length)
}
