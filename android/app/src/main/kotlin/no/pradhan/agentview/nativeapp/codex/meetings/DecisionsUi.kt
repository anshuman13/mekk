package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Tokens
import kotlinx.serialization.json.add
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.codex.bolded
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.finance.words
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// Every decision by month, with a search, and the question which one holds when a later one may have changed it.

// named has the meeting under the decision, marks the words of a search.
@Composable
internal fun DecisionRow(d: LoggedDecision, p: FindPage, named: Boolean = true, marks: String = "") {
    var asks by rememberSaveable(d.key) { mutableStateOf(false) }
    val of = meetingTitle(d.meeting).takeIf { named }
    val changed = "May have changed".takeIf { d.newer != null }
    val line = listOfNotNull(of, changed).joinToString(". ").ifEmpty { null }
    ItemRow(
        bolded(d.text, marks),
        { if (d.newer == null) p.links.decided(d) else asks = true },
        RowLead.Icon("check"),
        line = line?.let { bolded(it, marks) },
        wraps = true,
        time = d.meeting.startsAt?.let { shortDay(it, p.now) },
        menu = if (p.hub.readOnly) null else ({ close -> DecisionMenu(d, p, close) })
    )
    if (asks && d.newer != null) WhichHolds(d, d.newer, p) { asks = false }
}

@Composable
private fun DecisionMenu(d: LoggedDecision, p: FindPage, close: () -> Unit) {
    val raises = remember(p.meetings, d.key) { raiseEntries(p.hub, d.text, d.meeting, p.meetings, p.now) }
    MenuEntries(listOf(libraryEntry(p.hub, d.text, d.meeting)) + raises, close)
}

@Composable
private fun WhichHolds(d: LoggedDecision, newer: LoggedDecision, p: FindPage, onDismiss: () -> Unit) {
    val open = { to: LoggedDecision ->
        onDismiss()
        p.links.decided(to)
    }
    val answer = { holds: String ->
        onDismiss()
        p.hub.codex.add(settleDecision(d, holds, p.now))
        Unit
    }
    Sheet(onDismiss, "This may have changed", padded = false, full = false) {
        listOf(d, newer).forEach { said ->
            val day = said.meeting.startsAt?.let { longDay(it, p.now) }.orEmpty()
            val line = "${meetingTitle(said.meeting)}, $day"
            ItemRow(said.text, { open(said) }, RowLead.Icon("check"), line = line, wraps = true)
        }
        if (!p.hub.readOnly) {
            ButtonRow(Modifier.padding(vertical = Tokens.sp6)) {
                Button("Both hold", { answer(BOTH_HOLD) }, Modifier.weight(1f))
                Button("The later one", { answer(LATER_HOLDS) }, Modifier.weight(1f), ButtonVariant.Filled)
            }
        }
    }
}

// The newest two months are open; a search shows all it found.
@Composable
internal fun AllDecisions(p: FindPage) {
    var query by rememberSaveable { mutableStateOf("") }
    var open by rememberSaveable(query) { mutableIntStateOf(MONTHS) }
    val log = p.rememberLog()
    val words = query.trim()
    val months = remember(log, words) { byMonth(findDecisions(log, words), p.now) { it.meeting.startsAt ?: 0L } }
    Column(Modifier.fillMaxSize()) {
        WhereHeader("calendar", "Meetings", p.links.pop)
        LargeTitle("Decisions")
        SearchField(query, { query = it }, "Find a decision, a meeting or a person", raised = true)
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            val shown = if (words.isEmpty()) open else months.size
            monthRows(months, shown, { it.key }, { GroupName(it, first = it == months[0].label) }, { open++ }) { d ->
                DecisionRow(d, p, marks = words)
            }
            if (months.isEmpty()) {
                item(key = "none") { if (words.isEmpty()) NoDecisions() else NoDecision(words) { query = "" } }
            }
        }
    }
}

@Composable
private fun NoDecisions() =
    EmptyState("No decisions yet", hint = "Decisions from your meeting summaries appear here", small = false)

@Composable
private fun NoDecision(words: String, onClear: () -> Unit) =
    Column(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp6)) {
        NothingSaid("No decision has ${if (' ' in words) "these words" else "this word"}.")
        Button("Clear", onClear, variant = ButtonVariant.Raised)
    }
