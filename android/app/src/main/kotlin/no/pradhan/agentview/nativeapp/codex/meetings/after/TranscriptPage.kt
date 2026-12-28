package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.Segment
import no.pradhan.agentview.nativeapp.codex.meetings.markSegments
import no.pradhan.agentview.nativeapp.codex.meetings.matchLabel
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.meetings.stepMatch
import no.pradhan.agentview.nativeapp.sessions.queryWords
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import androidx.compose.foundation.layout.Row as LRow

// What was said, with its own search that goes from match to match.

private const val NAME_MAX = 60

// text is null while it loads, and holds null when none was kept.
private class Transcript(val text: Result<String?>?, val reload: () -> Unit)

// starts holds how many matches are before each line, and at the end how many there are.
private class MarkedTranscript(val lines: List<List<Segment>>, val starts: List<Int>) {
    val count get() = starts.last()

    fun lineOf(match: Int) = starts.indexOfLast { it <= match }.coerceAtMost(lines.lastIndex)
}

private fun markedTranscript(text: String, query: String): MarkedTranscript {
    val words = queryWords(query)
    val lines = text.lines().filter { it.isNotBlank() }.map { markSegments(it, words) }
    return MarkedTranscript(lines, lines.runningFold(0) { n, line -> n + line.count { it.hit } })
}

@Composable
private fun rememberTranscript(hub: Hub, m: Row): Transcript {
    var text by remember(m.key) { mutableStateOf<Result<String?>?>(null) }
    var tries by remember(m.key) { mutableIntStateOf(0) }
    LaunchedEffect(m.key, m.str("summary"), tries) { text = hub.meetings.transcript(m.profile, m.id) }
    return Transcript(text) {
        text = null
        tries++
    }
}

// said is what a search found in it: the page opens at the first match.
@Composable
internal fun TranscriptPart(c: MeetingCtx, said: String?) {
    val got = rememberTranscript(c.hub, c.m)
    val text = got.text?.getOrNull().orEmpty()
    val copyText = rememberCopyText()
    var query by rememberSaveable(c.m.key) { mutableStateOf(said.orEmpty()) }
    // The match the search is at, -1 for none.
    var match by rememberSaveable(c.m.key) { mutableIntStateOf(-1) }
    var leads by rememberSaveable(c.m.key) { mutableStateOf(said != null) }
    val marked = remember(text, query) { markedTranscript(text, query) }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    LaunchedEffect(text) {
        if (text.isEmpty() || !leads) return@LaunchedEffect
        leads = false
        if (marked.count > 0) {
            match = 0
            list.scrollToItem(marked.lineOf(0))
        }
    }
    val copy = @Composable { IconBtn("copy", "Copy all", { copyText(text, "Transcript") }) }
    PartPage(c, AfterPart.Transcript, actions = { if (text.isNotEmpty()) copy() }) {
        if (text.isEmpty()) return@PartPage NoTranscript(got)
        SearchField(query, {
            query = it
            match = -1
        }, "Search transcript")
        if (query.isNotBlank()) {
            Steps(match, marked.count) { dir ->
                match = stepMatch(match, dir, marked.count)
                scope.launch { list.animateScrollToItem(marked.lineOf(match)) }
            }
        }
        Lines(marked, match, list)
    }
}

@Composable
private fun NoTranscript(t: Transcript) {
    val text = t.text
    when {
        text == null -> Loading("Loading the transcript…")
        text.isFailure -> NotLoaded(
            "Could not load the transcript",
            small = true,
            raw = text.exceptionOrNull()?.message,
            onRetry = t.reload
        )
        else -> EmptyState("No transcript kept for this meeting")
    }
}

// "3 of 10" with the way to the one before and the next.
@Composable
private fun Steps(match: Int, count: Int, onStep: (Int) -> Unit) = LRow(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad),
    verticalAlignment = Alignment.CenterVertically
) {
    val label = if (match in 0 until count) "${match + 1} of $count" else matchLabel(count)
    Text(label, Modifier.padding(end = Tokens.sp4), style = Type.body, color = palette.fg)
    IconBtn("arrow-up", "Previous match", { onStep(-1) }, enabled = count > 0)
    IconBtn("arrow-down", "Next match", { onStep(1) }, enabled = count > 0)
}

@Composable
private fun Lines(marked: MarkedTranscript, match: Int, list: LazyListState) =
    LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        itemsIndexed(marked.lines) { i, line -> TranscriptLine(line, match - marked.starts[i]) }
    }

@Composable
private fun hitText(line: List<Segment>, current: Int): AnnotatedString {
    val soft = SpanStyle(background = palette.accentSoft)
    val strong = SpanStyle(background = palette.primary, color = palette.onPrimary)
    var hit = 0
    return buildAnnotatedString {
        for (s in line) {
            if (s.hit) withStyle(if (hit++ == current) strong else soft) { append(s.text) } else append(s.text)
        }
    }
}

// How long the name of who said a line is, 0 when it has none.
fun nameLength(line: String): Int {
    val at = line.indexOf(": ")
    val name = line.take(maxOf(at, 0))
    return if (at in 1..NAME_MAX && name.none { it in ".?!" }) at else 0
}

// Who said it over the words. current is which match of this line the search is at, another number when it is in
// another line.
@Composable
private fun TranscriptLine(line: List<Segment>, current: Int) {
    val shown = hitText(line, current)
    val name = nameLength(shown.text)
    Column(Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)) {
        if (name > 0) Text(shown.subSequence(0, name), style = Type.body, color = palette.fg)
        val words = if (name > 0) shown.subSequence(name + 2, shown.length) else shown
        Text(words, style = Type.subheadline, color = palette.fgMuted)
    }
}
