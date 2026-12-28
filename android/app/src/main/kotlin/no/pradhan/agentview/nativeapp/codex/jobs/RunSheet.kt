package no.pradhan.agentview.nativeapp.codex.jobs

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetings.markSegments
import no.pradhan.agentview.nativeapp.codex.meetings.matchLabel
import no.pradhan.agentview.nativeapp.codex.meetings.stepMatch
import no.pradhan.agentview.nativeapp.sessions.queryWords
import no.pradhan.agentview.nativeapp.ui.Markdown
import androidx.compose.foundation.layout.Row as LayoutRow

// One run: its result, when and how long it ran, and what it wrote with a search, Copy and Ask.
@Composable
internal fun RunSheet(r: Row, now: Long, ask: ((String) -> Unit)?, onDismiss: () -> Unit) {
    val copyText = rememberCopyText()
    val output = r.str("output").orEmpty()
    Sheet(onDismiss, runTitle(r), padded = false) {
        val at = listOfNotNull(runTime(r, now), runMeta(r).ifEmpty { null }).joinToString(", ")
        Footnote(at)
        if (output.isEmpty()) return@Sheet
        LayoutRow(Modifier.padding(horizontal = Tokens.sp4), horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
            Button("Copy output", { copyText(output, "Output") }, size = ButtonSize.Sm, icon = "copy")
            if (ask != null) {
                Button("Ask about it", { ask(output) }, size = ButtonSize.Sm, icon = "sparkle")
            }
        }
        SearchedOutput(output)
    }
}

private val OutputPad = Modifier.padding(start = Tokens.sp8, end = Tokens.sp8, bottom = Tokens.sp6)

// A run's output with a search, as the meeting transcript has: every match marked, Previous and Next bring the current
// one into view. A blank query shows the output as Markdown.
@Composable
private fun SearchedOutput(output: String) = Column {
    var query by remember { mutableStateOf("") }
    var cur by remember { mutableStateOf(-1) }
    val lines = remember(output, query) {
        queryWords(query).let { words -> output.lines().map { markSegments(it, words) } }
    }
    val starts = lines.runningFold(0) { n, line -> n + line.count { it.hit } }
    val views = remember(lines.size) { List(lines.size) { BringIntoViewRequester() } }
    val scope = rememberCoroutineScope()
    val step = { dir: Int ->
        val n = stepMatch(cur, dir, starts.last())
        cur = n
        scope.launch { views[starts.indexOfLast { it <= n }].bringIntoView() }
        Unit
    }
    SearchField(query, {
        query = it
        cur = -1
    }, "Search output")
    if (query.isBlank()) return@Column Markdown(output, OutputPad)
    Matches(starts.last(), step)
    Column(OutputPad) {
        lines.forEachIndexed { i, line ->
            val marked = marked(line.map { it.text to it.hit }, cur - starts[i])
            Text(marked, Modifier.bringIntoViewRequester(views[i]), style = Type.body, color = palette.fg)
        }
    }
}

@Composable
private fun Matches(count: Int, step: (Int) -> Unit) = LayoutRow(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad),
    verticalAlignment = Alignment.CenterVertically
) {
    Text(matchLabel(count), Modifier.weight(1f), style = Type.subheadline, color = palette.fgMuted)
    IconBtn("arrow-up", "Previous match", { step(-1) }, enabled = count > 0)
    IconBtn("arrow-down", "Next match", { step(1) }, enabled = count > 0)
}

// A line with its matches marked, the one at `cur` stronger.
@Composable
private fun marked(line: List<Pair<String, Boolean>>, cur: Int): AnnotatedString {
    val soft = SpanStyle(background = palette.accentSoft)
    val strong = SpanStyle(background = palette.primaryContainer, color = palette.onPrimaryContainer)
    var at = 0
    return buildAnnotatedString {
        for ((text, hit) in line) {
            if (hit) withStyle(if (at++ == cur) strong else soft) { append(text) } else append(text)
        }
    }
}
