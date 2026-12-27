package no.pradhan.agentview.nativeapp.codex.thread

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.overview.briefToGreet
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead

// So many messages from the oldest one shown, the ones before it are added.
private const val NEAR_OLDEST = 10

// The thread with Mordin, the oldest message at the top. The list is laid out from the bottom, so it opens there and
// stays there when older messages are added.
@Composable
fun ThreadPage(
    st: CodexState,
    profile: String?,
    now: Long,
    does: ThreadDoes,
    find: String,
    onExample: (String) -> Unit,
    modifier: Modifier = Modifier
) {
    val all = remember(st.thread, st.items, st.briefs, profile, does.take.gone, dayStart(now)) {
        threadOf(st.thread, st.items, profile, briefToGreet(st.briefs, profile, now), does.take.gone.values.toList())
    }
    val messages = remember(all, find) { if (find.isBlank()) all else all.filter { it.says(find.trim()) } }
    if (all.isEmpty()) return Examples(onExample)
    if (messages.isEmpty()) return EmptyState("Nothing was said about that", small = false)
    var limit by rememberSaveable(profile) { mutableIntStateOf(THREAD_PAGE) }
    val shown = remember(messages, limit) { messages.takeLast(limit).asReversed() }
    val list = rememberLazyListState()
    LaunchedEffect(list, messages.size, profile) {
        snapshotFlow { list.lastShown() }.collect {
            if (it >= limit - NEAR_OLDEST) limit = moreMessages(limit, messages.size)
        }
    }
    ShowNewest(list, messages.lastOrNull())
    Column(modifier.fillMaxSize()) {
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth(),
            list,
            contentPadding = PaddingValues(bottom = Tokens.sp4),
            reverseLayout = true,
            verticalArrangement = Arrangement.spacedBy(Tokens.sp6, Alignment.Bottom)
        ) {
            items(shown, key = { it.key }) { MessageView(it, st, now, profile == null, does) }
        }
    }
}

private fun LazyListState.lastShown() = layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0

// A message that comes in, or was sent from another tab, is shown even when the reader was further up.
@Composable
private fun ShowNewest(list: LazyListState, newest: Message?) {
    var seen by rememberSaveable { mutableLongStateOf(newest?.at ?: 0L) }
    LaunchedEffect(newest?.key) {
        val at = newest?.at ?: return@LaunchedEffect
        if (at <= seen) return@LaunchedEffect
        seen = at
        // A request holds until the new rows are laid out.
        list.requestScrollToItem(0)
    }
}

private class Example(val icon: String, val title: String, val words: String)

// What can be written, each of which goes in the box to be finished.
private val EXAMPLES = listOf(
    Example("search", "Ask what was decided", "What was decided about "),
    Example("checklist", "Call the bank tomorrow at 10", "Call the bank tomorrow at 10"),
    Example("sparkle", "Give Mordin a job", "Can you look up ")
)

@Composable
private fun Examples(onPick: (String) -> Unit) = Column(Modifier.fillMaxSize(), Arrangement.Bottom) {
    Text(
        "Such as",
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        style = Type.body,
        color = palette.fgMuted
    )
    EXAMPLES.forEach { e -> ItemRow(e.title, { onPick(e.words) }, RowLead.Icon(e.icon), low = true) }
}
