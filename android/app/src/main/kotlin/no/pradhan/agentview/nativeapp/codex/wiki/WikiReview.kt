package no.pradhan.agentview.nativeapp.codex.wiki

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.SnackFloor
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.SaysLine
import no.pradhan.agentview.nativeapp.ui.WhereHeader

private const val TITLE_LINES = 12

// Where the pages of what waits lead. floor keeps the lines at the foot over the buttons.
class ReviewNav(
    val back: () -> Unit,
    val claim: (Row) -> Unit,
    val chat: (String) -> Unit,
    val old: () -> Unit,
    val floor: SnackFloor
)

// What was decided on the fact that shows, with what takes it back.
private class Answered(val fact: Row, val yes: Boolean, val undo: () -> Unit)

// What waits for your yes: the list, and one fact on a page of its own with the answers at the foot.
@Composable
fun ReviewListPage(st: CodexState, profile: String?, now: Long, ops: ReviewOps, readOnly: Boolean, nav: ReviewNav) {
    val sections = remember(st.pages, st.facts, profile) {
        reviewList(st.pages.filter { matchesProfile(profile, it) }, st.facts.filter { matchesProfile(profile, it) })
    }
    val order = sections.flatMap { s -> s.claims.map { it to s.title } }
    var at by remember { mutableStateOf<String?>(null) }
    var done by remember { mutableStateOf<Answered?>(null) }
    val shown = done?.fact ?: order.firstOrNull { it.first.key == at }?.first
    val leave = {
        at = null
        done = null
    }
    if (shown == null) return WaitingList(sections, ops.takeIf { st.reached && !readOnly }, nav) { at = it.key }
    androidx.activity.compose.BackHandler(onBack = leave)
    val title = order.firstOrNull { it.first.key == shown.key }?.second
        ?: st.pages.firstOrNull { it.id == shown.str("page_id") && it.profile == shown.profile }?.title.orEmpty()
    OneFact(
        OneCtx(st, shown, title, now, done, ops.takeIf { st.reached && !readOnly }, nav, last = at == null),
        OneDoes(
            leave,
            { yes, undo ->
                // The one after it, for Next.
                val i = order.indexOfFirst { it.first.key == shown.key }
                val rest = order.drop(i + 1) + order.take(i.coerceAtLeast(0))
                at = rest.firstOrNull()?.first?.key
                done = undo?.let { Answered(shown, yes, it) }
            },
            {
                done?.undo?.invoke()
                at = done?.fact?.key
                done = null
            },
            { done = null }
        )
    )
}

@Composable
private fun WaitingList(sections: List<ReviewSection>, ops: ReviewOps?, nav: ReviewNav, onOpen: (Row) -> Unit) {
    val all = sections.flatMap { it.claims }
    var asks by remember { mutableStateOf<ReviewSection?>(null) }
    Column(Modifier.fillMaxSize()) {
        WhereHeader("book", "Library", nav.back) {
            RoundMore { close ->
                val every = ReviewSection("", plural(sections.size, "page"), all)
                val entries = listOf(every).filter { all.size > 1 && ops != null }
                    .map { MenuEntry("Approve all ${all.size}", "check") { asks = it } } +
                    sections.filter { it.claims.size > 1 && sections.size > 1 && ops != null }
                        .map { s -> MenuEntry("Approve ${s.claims.size} of ${s.title}", "check") { asks = s } } +
                    MenuEntry("Facts that may be old", "history", onClick = nav.old)
                MenuEntries(entries, close)
            }
        }
        LazyColumn(Modifier.fillMaxWidth()) {
            item(key = "title") { LargeTitle("Wait for your yes") }
            if (all.isEmpty()) {
                item(key = "none") {
                    val from = "New facts come from your meetings and Slack."
                    EmptyState("Nothing to approve", hint = from, small = false)
                }
            }
            sections.forEach { s ->
                items(s.claims, key = { it.key }) { f ->
                    ItemRow(f.str("text").orEmpty(), { onOpen(f) }, RowLead.None, line = s.title)
                }
            }
        }
    }
    asks?.let { s ->
        val names = if (s.key.isEmpty()) ": ${sections.joinToString { it.title }}" else ""
        val title = "Approve ${plural(s.claims.size, "fact")}?"
        ConfirmDialog(title, "They go to ${s.title}$names.", "Approve", { ops?.approve(s.claims) }) { asks = null }
    }
}

private class OneDoes(
    val back: () -> Unit,
    val answered: (yes: Boolean, undo: (() -> Unit)?) -> Unit,
    val undo: () -> Unit,
    val next: () -> Unit
)

// The fact that shows. ops is null while nothing can be decided, and last says that no other waits.
private class OneCtx(
    val st: CodexState,
    val f: Row,
    val title: String,
    val now: Long,
    val done: Answered?,
    val ops: ReviewOps?,
    val nav: ReviewNav,
    val last: Boolean = false
) {
    val old = if (done == null) inPlaceOf(f, st.facts) else null
}

@Composable
private fun OneFact(c: OneCtx, does: OneDoes) = Column(Modifier.fillMaxSize()) {
    var editing by remember(c.f.key) { mutableStateOf(false) }
    WhereHeader("file", c.title, does.back) {
        if (c.done == null && c.ops != null) RoundAction("edit", "Edit", { editing = true })
        OneMenu(c, does)
    }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) { OneText(c) }
    Rest(c.f.key) { OneFoot(c, does) }
    if (editing && c.ops != null) {
        ClaimTextSheet(
            "Change it before you approve",
            c.f.str("text").orEmpty(),
            "Approve",
            { editing = false },
            claim = true
        ) { does.answered(true, c.ops.answer(c.f, true, text = it)) }
    }
}

@Composable
private fun OneMenu(c: OneCtx, does: OneDoes) {
    val uri = LocalUriHandler.current
    val like = c.old?.takeIf { it.first == SIMILAR_TO }?.second
    RoundMore { close ->
        val replace = if (c.ops == null || like == null) {
            null
        } else {
            MenuEntry("Replace the similar one", "arrow-swap") { does.answered(true, c.ops.replaceOne(c.f, like)) }
        }
        val entries = listOfNotNull(replace, MenuEntry("Open the page", "book") { c.nav.claim(c.f) }) +
            waysOf(c.f, uri::openUri, c.nav.chat)
        MenuEntries(entries, close)
    }
}

@Composable
private fun OneText(c: OneCtx) {
    LargeTitle(c.f.str("text").orEmpty(), lines = TITLE_LINES)
    PageLine(saidLine(c.f, c.now))
    c.f.str("why")?.trim()?.ifEmpty { null }?.let { SaidText("> $it") }
    if (c.old != null) {
        GroupName(c.old.first, first = true)
        PageLine(c.old.second.str("text").orEmpty(), Modifier.padding(bottom = Tokens.sp8))
    }
    if (c.done != null) SaysLine(if (c.done.yes) "Every session knows this now" else "Not in the Library")
}

@Composable
private fun OneFoot(c: OneCtx, does: OneDoes) {
    val ops = c.ops
    when {
        c.done != null -> FootButtons(c.nav.floor) {
            FootButton("Undo", does.undo)
            FootButton(if (c.last) "Done" else "Next", does.next, filled = true)
        }
        ops != null -> FootButtons(c.nav.floor) {
            NoButton({ reason -> does.answered(false, ops.answer(c.f, false, reason)) }) {
                Button("No", it, variant = ButtonVariant.Raised, size = ButtonSize.Lg, fill = true)
            }
            FootButton("Approve", { does.answered(true, ops.answer(c.f, true)) }, filled = true)
        }
    }
}
