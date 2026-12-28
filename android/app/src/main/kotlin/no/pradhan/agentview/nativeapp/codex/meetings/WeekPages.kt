package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.name
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.codex.Row as TaskRow

private val WEEK_NAMES = listOf("This week", "Last week", "The week before")
private const val BAR = 110

// One week: what is still open with the reason, what was decided and what is done. The menu has the other weeks.
@Composable
internal fun WeekPage(p: FindPage, onTask: (TaskRow) -> Unit) {
    var back by rememberSaveable { mutableLongStateOf(0L) }
    val week = remember(p.meetings, p.items, p.briefs, back, p.minute) {
        weekReport(p.meetings, p.items, p.briefs, p.profile, p.now, back)
    }
    val log = p.rememberLog()
    val decided = remember(log, week) { log.filter { (it.meeting.startsAt ?: 0L) in week.start until week.end } }
    val menu = @Composable { WeekMenu(p, week, decided, back) { back = it } }
    TitledPage(weekDates(week, p.now), "", p.links.pop, menu = menu) {
        openRows(week, now = back == 0L, onTask)
        if (decided.isNotEmpty()) item(key = "decided") { GroupName("Decided", first = week.open.isEmpty()) }
        items(decided, key = { "decided-${it.key}" }) { DecisionRow(it, p) }
        doneRows(week, p.now, first = week.open.isEmpty() && decided.isEmpty(), onTask)
        if (decided.isEmpty() && week.empty) item(key = "nothing") { NothingInWeek(now = back == 0L) }
    }
}

private val WeekReport.empty get() = open.isEmpty() && done.isEmpty()

@Composable
private fun NothingInWeek(now: Boolean) = EmptyState(
    if (now) "Nothing this week yet" else "Nothing in this week",
    hint = "What you finish and decide shows up here",
    small = false
)

@Composable
private fun WeekMenu(
    p: FindPage,
    week: WeekReport,
    decided: List<LoggedDecision>,
    back: Long,
    onWeek: (Long) -> Unit
) = RoundMore { close ->
    val copyText = rememberCopyText()
    MenuItem("Time in meetings", "clock", {
        close()
        p.links.push(TIME_ROUTE)
    })
    MenuItem("Copy as text", "copy", {
        close()
        copyText(weekText(week, decided, p.now), "Work part of the week")
    })
    MenuSeparator()
    WEEK_NAMES.forEachIndexed { i, name ->
        MenuItem(name, "", {
            close()
            onWeek(i.toLong())
        }, checked = back == i.toLong())
    }
    MenuItem("One week earlier", "arrow-left", {
        close()
        onWeek(back + 1)
    })
}

private fun LazyListScope.openRows(week: WeekReport, now: Boolean, onTask: (TaskRow) -> Unit) {
    if (week.open.isEmpty()) return
    item(key = "open") { GroupName(if (now) "Still open" else "Open when the week ended", first = true) }
    items(week.open, key = { "open-${it.key}" }) { LeftRow(it, onTask) }
}

private fun LazyListScope.doneRows(week: WeekReport, now: Long, first: Boolean, onTask: (TaskRow) -> Unit) {
    if (week.done.isEmpty()) return
    item(key = "done") { GroupName("Done", first) }
    items(week.done, key = { "done-${it.key}" }) { r ->
        ItemRow(
            taskTitle(r),
            { onTask(r) },
            RowLead.Ring(RingState.Done),
            time = shortDay(r.statusTime, now)
        )
    }
}

@Composable
private fun LeftRow(o: LeftOpen, onTask: (TaskRow) -> Unit) {
    val uri = LocalUriHandler.current
    val copyText = rememberCopyText()
    val url = safeHref(o.url)
    val open = {
        when {
            o.task != null -> onTask(o.task)
            url != null -> uri.openUri(url)
        }
    }
    val menu: @Composable ColumnScope.(() -> Unit) -> Unit = { close ->
        if (o.nudge != null) {
            MenuItem("Copy a friendly reminder", "copy", {
                close()
                copyText(o.nudge, "Reminder")
            })
        }
        MenuItem(if (o.task == null) "Open the mail" else "Open the task", "arrow-right", {
            close()
            open()
        })
    }
    ItemRow(
        o.title,
        open,
        if (o.task == null) RowLead.Icon("mail") else RowLead.Ring(RingState.Task),
        line = o.why,
        menu = menu
    )
}

// The hours of eight weeks, and the meetings that took the most of them.
@Composable
internal fun TimePage(p: FindPage, onSeries: (String) -> Unit) {
    val hours = remember(p.meetings, p.minute) { meetingHours(p.meetings, p.now) }
    val last = hours.weeks.dropLast(1).lastOrNull()?.hours ?: 0.0
    TitledPage("Time in meetings", "${hoursText(last)} last week", p.links.pop) {
        item(key = "bars") { Bars(hours.weeks, p.now) }
        if (hours.series.isNotEmpty()) {
            item(key = "series") { GroupName("Where the time went, last 4 weeks", first = true) }
        }
        items(hours.series, key = { it.latest.key }) { s ->
            ItemRow(
                meetingTitle(s.latest),
                { onSeries(seriesKeyOf(s.latest)) },
                RowLead.Icon("calendar"),
                line = s.line,
                time = hoursText(s.hours)
            )
        }
    }
}

@Composable
private fun Bars(weeks: List<WeekHours>, now: Long) = Column(
    Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp6)
) {
    val most = maxOf(1.0, weeks.maxOf { it.hours })
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
        verticalAlignment = Alignment.Bottom
    ) {
        weeks.forEach { w ->
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(hoursText(w.hours).removeSuffix(" h"), style = Type.label, color = palette.fgMuted)
                Box(
                    Modifier.fillMaxWidth().height((w.hours / most * BAR).toInt().dp)
                        .clip(RoundedCornerShape(topStart = Tokens.sp1, topEnd = Tokens.sp1))
                        .background(palette.chart1)
                )
            }
        }
    }
    Row(Modifier.fillMaxWidth().padding(top = Tokens.sp2), Arrangement.SpaceBetween) {
        listOf(weeks.first(), weeks.last()).forEach {
            Text(shortDay(it.start, now), style = Type.meta, color = palette.fgMuted)
        }
    }
}
