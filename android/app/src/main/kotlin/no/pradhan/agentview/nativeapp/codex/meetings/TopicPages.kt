package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.FormSheet
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import no.pradhan.agentview.nativeapp.app.hub.resolveQuestion
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.name
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RoundMenu
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead

// The topics you follow and the meetings that repeat. Each opens a page with its open questions, what was decided and
// its meetings.

@Composable
private fun FindPage.rememberQuestions(): List<Question> {
    val resolved by hub.resolvedQuestions.collectAsStateWithLifecycle()
    return remember(meetings, resolved, minute) { visibleQuestions(openQuestions(meetings, now), resolved) }
}

@Composable
internal fun TopicsPage(p: FindPage, onSeries: (String) -> Unit) {
    var naming by rememberSaveable { mutableStateOf(false) }
    val topics = remember(p.briefs) { followedTopics(p.briefs) }
    val fresh = rememberFresh(p, topics)
    val repeats = remember(p.meetings, p.minute) { repeatingMeetings(p.meetings, p.now) }
    val follow = { naming = true }.takeUnless { p.hub.readOnly }
    val add = follow?.let { run ->
        @Composable { RoundMore { close -> MenuItem("Follow a topic", "add", { close().also { run() } }) } }
    }
    TitledPage("Topics", "", p.links.pop, menu = add) {
        topicRows(p, topics, fresh)
        if (topics.isEmpty()) item(key = "none") { NoTopics(small = repeats.isNotEmpty(), follow) }
        if (repeats.isNotEmpty()) item(key = "repeats") { GroupName("Meetings that repeat", first = topics.isEmpty()) }
        items(repeats, key = { "repeat-${it.key}" }) { r ->
            ItemRow(r.title, { onSeries(r.key) }, RowLead.None, time = r.often.ifEmpty { null })
        }
    }
    if (naming) {
        NameSheet("Follow a topic", "Follow", "", { naming = false }) { typed ->
            newTopic(typed, p.briefs, p.now)?.let { t -> if (p.hub.codex.add(t)) p.links.push(TOPIC_ROUTE + t.key) }
        }
    }
}

// How much is new on each topic, by its key.
@Composable
private fun rememberFresh(p: FindPage, topics: List<Row>): Map<String, Int> {
    val log = p.rememberLog()
    val questions = p.rememberQuestions()
    return remember(topics, p.meetings, p.facts, log, questions) {
        topics.associate { t ->
            val facts = topicFacts(topicName(t), p.meetings, p.facts, log, questions, emptySet())
            t.key to freshOn(t, facts, p.now)
        }
    }
}

private fun LazyListScope.topicRows(p: FindPage, topics: List<Row>, fresh: Map<String, Int>) {
    if (topics.isEmpty()) return
    item(key = "followed") { GroupName("You follow", first = true) }
    items(topics, key = { it.key }) { t ->
        val new = fresh[t.key] ?: 0
        val time = if (new > 0) "$new new" else "Nothing new"
        ItemRow(topicName(t), { p.links.push(TOPIC_ROUTE + t.key) }, RowLead.None, time = time)
    }
}

@Composable
private fun NoTopics(small: Boolean, onFollow: (() -> Unit)?) = EmptyState(
    "No topics yet",
    hint = "Follow a word such as rye flour, and see every meeting and decision about it",
    small = small
) { if (onFollow != null) Button("Follow a topic", onFollow, variant = ButtonVariant.Filled) }

@Composable
private fun NameSheet(title: String, action: String, start: String, onDismiss: () -> Unit, onName: (String) -> Unit) {
    var typed by rememberSaveable { mutableStateOf(start) }
    val name = typed.trim()
    FormSheet(title, action, name.isNotEmpty(), name != start, {
        onName(name)
        onDismiss()
    }, onDismiss) {
        Column(Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad)) {
            val focus = remember { FocusRequester() }
            LaunchedEffect(focus) { focus.requestFocus() }
            TextField(
                typed,
                { typed = it },
                Modifier.focusRequester(focus),
                singleLine = true,
                placeholder = "A word or two"
            )
            Text(
                "Looks in names, decisions and what was said",
                Modifier.padding(top = Tokens.sp4),
                style = Type.meta,
                color = palette.fgMuted
            )
        }
    }
}

// The meetings where the words were said, once the hub answers.
@Composable
private fun rememberSaid(p: FindPage, name: String): Set<String> {
    val said by produceState(emptySet<String>(), name) {
        value = attempt { p.hub.meetings.searchTranscripts(name, p.profile, null) }.getOrNull().orEmpty()
            .map { "${it.profile}:${it.id}" }.toSet()
    }
    return said
}

@Composable
internal fun TopicPage(p: FindPage, key: String, onClaim: (Row) -> Unit) {
    val topic = p.briefs.firstOrNull { it.key == key && !it.deleted } ?: return GonePage(p.links.pop)
    val name = topicName(topic)
    val heard = rememberSaid(p, name)
    val (log, questions) = p.rememberLog() to p.rememberQuestions()
    val t = remember(name, p.meetings, p.facts, log, questions, heard) {
        topicFacts(name, p.meetings, p.facts, log, questions, heard)
    }
    LaunchedEffect(key) {
        if (!p.hub.readOnly && freshOn(topic, t, p.now) > 0) p.hub.codex.update(topic, mapOf("to_at" to p.now))
    }
    var naming by rememberSaveable(key) { mutableStateOf(false) }
    val line = topicLine(t.meetings, p.now)
    val copyText = rememberCopyText()
    val copy = { copyText(topicText(name, line, t.questions, t.decided, t.meetings, p.now), "Topic") }
    val menu = @Composable {
        RoundMore { close ->
            if (!p.hub.readOnly) MenuItem("Rename", "edit", { close().also { naming = true } })
            MenuItem("Copy as text", "copy", { close().also { copy() } })
            if (!p.hub.readOnly) {
                MenuSeparator()
                MenuItem("Stop following", "close", {
                    close()
                    p.hub.codex.update(topic, mapOf("deleted" to true))
                    p.links.pop()
                })
            }
        }
    }
    TitledPage(name, line, p.links.pop, menu = menu) {
        askedRows(p, t.questions)
        decidedRows(p, t.decided, first = t.questions.isEmpty())
        metRows(p, t.meetings, null)
        if (t.claims.isNotEmpty()) item(key = "claims") { GroupName("In the Library", first = false) }
        items(t.claims, key = { "claim-${it.key}" }) { f ->
            ItemRow(f.str("text").orEmpty(), { onClaim(f) }, RowLead.Icon("book"), wraps = true)
        }
    }
    if (naming) {
        NameSheet("Rename the topic", "Save", name, { naming = false }) {
            p.hub.codex.update(topic, mapOf("text" to it))
        }
    }
}

private fun LazyListScope.askedRows(p: FindPage, questions: List<Question>) {
    if (questions.isEmpty()) return
    item(key = "asked") { GroupName("Not answered yet", first = true) }
    items(questions, key = { "asked-${questionKey(it)}" }) { q ->
        QuestionRow(q, p.now, p.links::meeting, RowLead.Icon("question")) {
            p.hub.resolveQuestion(it, p.meetings, p.now)
        }
    }
}

private fun LazyListScope.decidedRows(p: FindPage, decided: List<LoggedDecision>, first: Boolean) {
    if (decided.isEmpty()) return
    item(key = "decided") { GroupName("Decided", first) }
    items(decided, key = { "decided-${it.key}" }) { DecisionRow(it, p, named = false) }
}

private fun LazyListScope.metRows(p: FindPage, meetings: List<Row>, next: Row?) {
    if (meetings.isEmpty() && next == null) return
    item(key = "met") { GroupName("Meetings", first = false) }
    if (next != null) {
        item(key = "next") {
            ItemRow("Next one", { p.links.meeting(next) }, RowLead.Icon("calendar"), time = heldTime(next, p.now))
        }
    }
    items(meetings, key = { "met-${it.key}" }) { m ->
        ItemRow(meetingTitle(m), { p.links.meeting(m) }, RowLead.Icon("calendar"), time = heldTime(m, p.now))
    }
}

private fun topicText(
    name: String,
    line: String,
    questions: List<Question>,
    decided: List<LoggedDecision>,
    meetings: List<Row>,
    now: Long
): String {
    fun part(label: String, rows: List<String>) =
        if (rows.isEmpty()) null else "## $label\n\n${rows.joinToString("\n") { "- $it" }}"
    val on = { m: Row -> m.startsAt?.let { " (${shortDay(it, now)})" }.orEmpty() }
    val parts = listOfNotNull(
        "# $name",
        line,
        part("Not answered yet", questions.map { it.text }),
        part("Decided", decided.map { it.text + on(it.meeting) }),
        part("Meetings", meetings.map { meetingTitle(it) + on(it) })
    )
    return parts.joinToString("\n\n") + "\n"
}

// The meetings of the series that were held, newest first. One that was held once and comes back has no series among
// the held.
private class Series(st: CodexState, key: String, now: Long) {
    private val of = parseSeriesKey(key)
    val members = seriesMeetings(heldMeetings(st.meetings, now), of.first, of.second, now)
        .ifEmpty { seriesMeetings(st.meetings, of.first, of.second, now) }
    val next = nextInSeries(st.meetings, of.first, of.second, now)
    val title = (members.firstOrNull() ?: next)?.let(::meetingTitle)
    val rhythm = rhythmOf(members + listOfNotNull(next), next)
    val todos = seriesTodos(members, st.items)
    val decided = settled(loggedDecisions(members), st.briefs)
    val questions = openQuestions(members, now)
}

// A meeting that repeats has the same page as a topic, with what is still to do.
@Composable
internal fun SeriesPage(p: FindPage, st: CodexState, key: String, actions: TaskActions?, to: MeetingMoves) {
    val s = remember(st.meetings, st.items, st.briefs, key, p.now / MINUTE_MS) { Series(st, key, p.now) }
    val title = s.title ?: return GonePage(to.back)
    val resolved by p.hub.resolvedQuestions.collectAsStateWithLifecycle()
    val asked = remember(s, resolved) { visibleQuestions(s.questions, resolved) }
    val copyText = rememberCopyText()
    val menu = @Composable {
        RoundMenu("dots", "More") { close ->
            MenuItem("Copy as text", "copy", {
                close()
                copyText(topicText(title, s.rhythm, asked, s.decided, s.members, p.now), "Topic")
            })
        }
    }
    TitledPage(title, s.rhythm, to.back, menu = menu) {
        askedRows(p, asked)
        if (s.todos.isNotEmpty()) item(key = "to-do") { GroupName("Still to do", first = asked.isEmpty()) }
        itemsIndexed(s.todos, key = { i, t -> "to-do-${t.task?.key ?: i}" }) { _, t -> TodoRow(t, actions, to) }
        decidedRows(p, s.decided, first = asked.isEmpty() && s.todos.isEmpty())
        metRows(p, s.members, s.next)
    }
}

// The ring finishes one of mine. What someone else took on opens its meeting.
@Composable
private fun TodoRow(t: SeriesTodo, actions: TaskActions?, to: MeetingMoves) = ItemRow(
    t.text,
    { if (t.task != null) to.task(t.task) else to.meeting(t.meeting) },
    RowLead.Ring(RingState.Task),
    time = t.who,
    onRing = if (t.task != null && actions != null) ({ actions.done(t.task) }) else null
)
