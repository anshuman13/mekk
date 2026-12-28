package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.mapNotNull
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.answer
import no.pradhan.agentview.nativeapp.codex.bolded
import no.pradhan.agentview.nativeapp.codex.jobs.of
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.overview.Spot
import no.pradhan.agentview.nativeapp.codex.overview.allDay
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.overview.saidRoute
import no.pradhan.agentview.nativeapp.codex.search.parseQuery
import no.pradhan.agentview.nativeapp.codex.sheets.MonthDays
import no.pradhan.agentview.nativeapp.codex.sheets.localDay
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.sessions.all.found
import no.pradhan.agentview.nativeapp.travel.today
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.loadErrorText
import no.pradhan.agentview.nativeapp.ui.rememberSettled
import java.time.LocalDate
import java.time.YearMonth

// Earlier: one search over the names, the people and the words that were said, one filter, and the months with the
// newest two open. A meeting that was found by what was said opens at those words.

private const val SEARCH_SETTLE_MS = 300L

// What the hub was asked to find in the transcripts.
data class HeardAsk(val words: String, val profile: String?, val filter: String)

// Its answer: where the words were said by meeting key, or why there is none.
class Heard(val ask: HeardAsk, val spots: Map<String, Spot>, val failed: String? = null)

private suspend fun hear(hub: Hub, ask: HeardAsk, span: LongRange?): Heard =
    attempt { hub.meetings.searchTranscripts(ask.words, ask.profile, span) }.fold(
        { hits -> Heard(ask, hits.mapNotNull { h -> h.spot?.let { "${h.profile}:${h.id}" to it } }.toMap()) },
        { Heard(ask, emptyMap(), loadErrorText(it.message.orEmpty()).ifEmpty { "no answer" }) }
    )

// The last answer is kept while there are words, so that the way back from a meeting asks for nothing.
@Composable
private fun rememberHeard(hub: Hub, ask: HeardAsk, now: Long): Heard? {
    val heard by hub.shell.heard.collectAsStateWithLifecycle()
    val settled = rememberSettled(ask, SEARCH_SETTLE_MS)
    val answer = heard?.takeIf { it.ask == ask }
    LaunchedEffect(settled, answer == null) {
        if (settled.words.isEmpty()) hub.shell.heard.value = null
        if (settled == ask && answer == null && ask.words.isNotEmpty()) {
            hub.shell.heard.value = hear(hub, ask, HeldFilter.of(ask.filter).span(now))
        }
    }
    return answer
}

private class Asked(val query: String, val filter: HeldFilter, val heard: Heard?) {
    val parsed = parseQuery(query)
    val words = parsed.words.joinToString(" ")
    val asking get() = words.isNotEmpty() && heard == null
}

@Composable
internal fun AllMeetings(p: FindPage) {
    var query by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf(HeldFilter.All.code) }
    val typed = query.trim()
    val words = remember(typed) { parseQuery(typed).words.joinToString(" ") }
    val heard = rememberHeard(p.hub, HeardAsk(words, p.profile, code), p.now)
    val asked = remember(typed, code, heard) { Asked(typed, HeldFilter.of(code), heard) }
    Column(Modifier.fillMaxSize()) {
        WhereHeader("calendar", "Meetings", p.links.pop)
        LargeTitle("Earlier")
        Row(
            Modifier.padding(end = Tokens.listPad),
            Arrangement.spacedBy(Tokens.gapXs),
            Alignment.CenterVertically
        ) {
            SearchField(query, { query = it }, "Find a meeting", Modifier.weight(1f), raised = true)
            FilterButton(asked.filter, p.now) { code = it.code }
        }
        val all = { keepWords: Boolean ->
            code = HeldFilter.All.code
            if (!keepWords) query = ""
        }
        FoundList(p, asked, all, Modifier.weight(1f))
    }
}

// onAll takes the filter away, and the words too when it is not told to keep them.
@Composable
private fun FoundList(p: FindPage, asked: Asked, onAll: (keepWords: Boolean) -> Unit, modifier: Modifier = Modifier) {
    val at = "${asked.filter.code} ${asked.query}"
    var open by rememberSaveable(at) { mutableIntStateOf(MONTHS) }
    val months = remember(p.meetings, p.items, at, p.minute) {
        // What still runs stands under Coming up.
        val held = if (asked.query.isEmpty()) heldMeetings(p.meetings, p.now) else emptyList()
        val kept = held.filter { allDay(it) || !isLive(it, p.now) }
        byMonth(keepMeetings(kept, p.items, asked.filter, p.now), p.now) { it.startsAt ?: 0L }
    }
    val found = remember(p.meetings, p.items, asked, p.minute) {
        val spots = asked.heard?.spots.orEmpty()
        if (asked.query.isEmpty()) {
            emptyList()
        } else {
            findMeetings(p.meetings, p.items, asked.filter, asked.parsed, spots, p.now)
        }
    }
    val list = rememberSaveable(at, saver = LazyListState.Saver) {
        LazyListState()
    }
    LazyColumn(modifier.fillMaxWidth(), list, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        val failed = asked.heard?.failed
        if (failed != null) item(key = "failed") { Unheard(failed) { p.hub.shell.heard.value = null } }
        monthRows(months, open, { it.key }, { GroupName(it, first = it == months[0].label) }, { open++ }) { m ->
            HeldRow(m, heldLine(m, p.items), p)
        }
        items(found, key = { "found-${it.meeting.key}" }) { FoundRow(it, asked.words, p) }
        when {
            asked.asking -> item(key = "asking") { HintLine("Searching what was said…") }
            failed == null && months.isEmpty() && found.isEmpty() ->
                item(key = "nothing") { NothingFound(asked, p.now, onAll) }
        }
    }
}

@Composable
private fun FoundRow(f: FoundMeeting, words: String, p: FindPage) {
    val said = f.why is Why.Said
    val line = bolded(f.why.line, if (f.why is Why.Name) "" else words)
    TwoLines(f.meeting, meetingTitle(f.meeting), line, p.now, p.links::notes) {
        if (said) p.links.push(saidRoute(f.meeting.key, words)) else p.links.meeting(f.meeting)
    }
}

@Composable
private fun Unheard(why: String, onRetry: () -> Unit) = Banner(
    "Could not search what was said: $why",
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
    status = Status.Neutral,
    action = "Retry",
    onAction = onRetry
)

// Says where it looked, and offers all months when the filter left some out.
@Composable
private fun NothingFound(asked: Asked, now: Long, onAll: (keepWords: Boolean) -> Unit) {
    val words = asked.query.split(' ').count { it.isNotEmpty() }
    val text = asked.filter.nothing(words, now)
    if (words == 0 && asked.filter == HeldFilter.All) {
        return EmptyState(text, hint = "The meetings of your calendar show here once they have begun")
    }
    Column(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp6)) {
        NothingSaid(text)
        Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
            if (asked.filter != HeldFilter.All) {
                val label = if (words == 0) "Show all" else "Search all months"
                Button(label, { onAll(true) }, variant = ButtonVariant.Raised)
            }
            if (words > 0) Button("Clear", { onAll(false) }, variant = ButtonVariant.Plain)
        }
    }
}

// The filter's button with the sheets behind it.
@Composable
private fun FilterButton(filter: HeldFilter, now: Long, onPick: (HeldFilter) -> Unit) {
    var sheet by rememberSaveable { mutableStateOf<String?>(null) }
    val close = { sheet = null }
    Button(
        filter.label(now),
        { sheet = SHEET_FILTER },
        variant = ButtonVariant.Raised,
        size = ButtonSize.Sm,
        opens = true
    )
    val pick = { f: HeldFilter ->
        close()
        onPick(f)
    }
    when (sheet) {
        SHEET_FILTER -> FilterSheet(filter, pick, { sheet = SHEET_DATES }, close)
        SHEET_DATES -> DatesSheet(now, pick, close)
    }
}

private const val SHEET_FILTER = "filter"
private const val SHEET_DATES = "dates"

// The one filter of All meetings, and the days behind its Choose dates.

private val CHOICES = listOf(
    HeldFilter.All to "All",
    HeldFilter.Approve to "With tasks to approve",
    HeldFilter.NoSummary to "Without a summary",
    HeldFilter.Month to "This month",
    HeldFilter.Year to "This year"
)

@Composable
private fun FilterSheet(
    filter: HeldFilter,
    onPick: (HeldFilter) -> Unit,
    onDates: () -> Unit,
    onDismiss: () -> Unit
) = Sheet(onDismiss, "Show", padded = false, full = false) {
    CHOICES.forEach { (f, label) -> ChoiceRow(label, checked = f == filter, onClick = { onPick(f) }) }
    ChoiceRow("Choose dates", checked = filter is HeldFilter.Dates, onClick = onDates)
}

// A tap picks the first day, the next one the last; the second may be before the first.
@Composable
private fun DatesSheet(now: Long, onPick: (HeldFilter) -> Unit, onDismiss: () -> Unit) {
    val today = localDay(now)
    var month by remember { mutableStateOf(YearMonth.from(today)) }
    var first by remember { mutableStateOf<LocalDate?>(null) }
    val title = first?.let { "From ${longDay(it, now)} to" } ?: "Choose the first day"
    Sheet(onDismiss, title, full = false) {
        MonthDays(month, { month = it }, first, today) { day ->
            val from = first
            if (from == null) first = day else onPick(HeldFilter.Dates(minOf(from, day), maxOf(from, day)))
        }
    }
}
