package no.pradhan.agentview.nativeapp.codex.wiki

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.codex.pageTitle
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.WordsBox

private const val FLASH_MS = 1600L
private const val TITLE_MAX = 120
private const val FEW = 6

// Where a page leads.
class WikiPageNav(
    val back: () -> Unit,
    val chat: (String) -> Unit,
    val task: (Row) -> Unit,
    val meeting: (Row) -> Unit,
    // Sends a question to a new chat, null when it cannot.
    val ask: ((String) -> Unit)?
)

private enum class PageOver { Rename, Ask, Add, Before, ApproveAll, RefuseAll }

@Stable
private class PageOpens {
    var over by mutableStateOf<PageOver?>(null)
    var fact by mutableStateOf<Row?>(null)
}

private class PageRows(st: CodexState, page: Row) {
    val facts = st.facts.filter { it.profile == page.profile }
    val groups = pageClaims(facts, page.id, ANY_AGE)
        .map { g -> ClaimGroup(g.heading, g.claims.filter { it.fact.str("state") != "proposed" }) }
        .filter { it.claims.isNotEmpty() }
    val waits = pageProposals(facts, page.id)
    val before = beforeClaims(facts, page.id, groups)
    val from = groups.flatMap { it.claims }.map { it.fact }.sortedByDescending { it.long("at") ?: 0L }
        .flatMap { f -> sourcesOf(f).filter { it.label.isNotBlank() }.map { it to f } }.distinctBy { it.first.label }
    val used = mentionables(st.items, st.meetings).let { all ->
        groups.flatMap { it.claims }.flatMap { mentionsOf(all, it.fact, page.title) }
            .distinctBy { if (it.table == "meetings") meetingTitle(it) else it.key }
    }
    val spots = listOf("top") + waits.map { it.id } +
        groups.flatMap { g -> listOf(g.heading) + g.claims.map { it.fact.id } }
}

// A page of the Library: what waits for a yes, the facts by heading, where they come from and where they are used.
@Composable
fun WikiPageView(
    st: CodexState,
    page: Row,
    now: Long,
    actions: TaskActions,
    review: ReviewOps,
    readOnly: Boolean,
    nav: WikiPageNav,
    modifier: Modifier = Modifier,
    anchor: String? = null
) {
    val rows = remember(st.facts, st.items, st.meetings, page) { PageRows(st, page) }
    val opens = remember(page.key) { PageOpens() }
    val list = rememberLazyListState()
    var flash by remember(page.key, anchor) { mutableStateOf<String?>(null) }
    LaunchedEffect(page.key, anchor) {
        if (rows.before.any { it.first.id == anchor }) opens.over = PageOver.Before
        val at = rows.spots.indexOf(anchor)
        if (at < 0) return@LaunchedEffect
        flash = anchor
        list.scrollToItem(at)
        delay(FLASH_MS)
        flash = null
    }
    Column(modifier.fillMaxSize()) {
        WhereHeader("book", "Library", nav.back) {
            if (!readOnly) RoundAction("plus", "Add a fact", { opens.over = PageOver.Add })
            val does = PageDoes(st.pages, actions, review, readOnly, nav)
            RoundMore { close -> MenuEntries(pageEntries(page, rows, does, st.reached, opens), close) }
        }
        LazyColumn(Modifier.fillMaxWidth(), list) {
            item(key = "top") { PageTop(page, rows, now) }
            items(rows.waits, key = { it.key }) { f ->
                Rest(remember(rows) { rows.waits.map { it.key } }) {
                    WaitsBox(st, f, now, review.takeIf { st.reached && !readOnly })
                }
            }
            facts(rows, pageTitle(page), now, flash, FactDoes(actions, readOnly, nav.chat) { opens.fact = it })
            comesFrom(rows, now, nav)
            usedIn(rows, nav)
            item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
        }
    }
    PageOverlay(page, rows, now, PageDoes(st.pages, actions, review, readOnly, nav), opens)
    opens.fact?.let { f -> FactSheet(f, actions) { opens.fact = null } }
}

@Composable
private fun PageTop(page: Row, rows: PageRows, now: Long) = Column {
    LargeTitle(pageTitle(page))
    val changed = rows.groups.flatMap { it.claims }.maxOfOrNull { factTime(it.fact) }
    val about = listOfNotNull(
        page.str("summary")?.trim()?.trimEnd('.')?.ifEmpty { null },
        "Put away".takeIf { page.str("state") == "retired" },
        changed?.let { "Changed ${shortDate(maxOf(it, page.updatedAt), now)}" }
    )
    PageLine(about.joinToString(". "), Modifier.padding(bottom = Tokens.sp4))
    if (rows.groups.isEmpty() && rows.waits.isEmpty()) EmptyState("No facts yet", small = false)
}

// A fact that waits for a yes, on top of its page.
@Composable
private fun WaitsBox(
    st: CodexState,
    f: Row,
    now: Long,
    review: ReviewOps?
) = WordsBox("Is this true?", saidLine(f, now)) {
    Text(f.str("text").orEmpty(), style = Type.body, color = palette.fgStrong)
    inPlaceOf(f, st.facts)?.let { (label, old) ->
        Text("$label: ${old.str("text").orEmpty()}", style = Type.subheadline, color = palette.fgMuted)
    }
    if (review != null) {
        ButtonRow {
            NoButton({ reason -> review.reject(listOf(f), reason) }) { open -> Button("No", open) }
            Button("Yes, add it", { review.approve(listOf(f)) }, variant = ButtonVariant.Filled)
        }
    }
}

internal const val SIMILAR_TO = "Similar to"

// What a fact takes the place of, or what it is like.
internal fun inPlaceOf(f: Row, facts: List<Row>): Pair<String, Row>? =
    replacedClaim(f, facts)?.let { "In place of" to it } ?: similarLive(f, facts)?.let { SIMILAR_TO to it }

// No, with the reasons it asks for.
@Composable
internal fun NoButton(onNo: (String?) -> Unit, button: @Composable (open: () -> Unit) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        button { open = true }
        Menu(open, { open = false }, round = true) {
            MenuEntries(NO_REASONS.map { (label, reason) -> MenuEntry(label, "") { onNo(reason) } }, { open = false })
        }
    }
}

private fun LazyListScope.facts(
    rows: PageRows,
    title: String,
    now: Long,
    flash: String?,
    does: FactDoes
) = rows.groups.forEachIndexed { i, g ->
    item(key = "head:${g.heading}") { GroupName(g.heading, first = i == 0) }
    items(g.claims, key = { it.fact.key }) { c ->
        MenuRow(
            c.fact.str("text").orEmpty(),
            factEntries(c.fact, title, now, does),
            line = contestLine(c.fact),
            time = c.fact.long("at")?.let { agoShortText(it, now) },
            selected = c.fact.id == flash
        )
    }
}

private fun LazyListScope.comesFrom(rows: PageRows, now: Long, nav: WikiPageNav) {
    if (rows.from.isEmpty()) return
    item(key = "from") { GroupName("Comes from", first = false) }
    items(rows.from.take(FEW), key = { "from:${it.first.label}" }) { (s, f) ->
        val uri = LocalUriHandler.current
        val href = safeHref(s.url)
        val chat = chatOf(f).takeIf { s.kind == "chat" }
        ItemRow(
            s.label,
            { if (href != null) uri.openUri(href) else chat?.let(nav.chat) },
            RowLead.Icon(s.icon),
            time = f.long("at")?.let { shortDate(it, now) }
        )
    }
}

private fun LazyListScope.usedIn(rows: PageRows, nav: WikiPageNav) {
    if (rows.used.isEmpty()) return
    item(key = "used") { GroupName("Used in", first = false) }
    items(rows.used.take(FEW), key = { "used:${it.key}" }) { r ->
        if (r.table == "meetings") {
            ItemRow(meetingTitle(r), { nav.meeting(r) }, RowLead.Icon("calendar"))
        } else {
            ItemRow(shownTitle(r), { nav.task(r) }, RowLead.Icon("checklist"))
        }
    }
}

@Composable
private fun pageEntries(
    page: Row,
    rows: PageRows,
    does: PageDoes,
    reached: Boolean,
    opens: PageOpens
): List<MenuEntry> {
    val (nav, readOnly) = does.nav to does.readOnly
    val copyText = rememberCopyText()
    val over = { label: String, icon: String, what: PageOver -> MenuEntry(label, icon) { opens.over = what } }
    val n = rows.waits.size
    val title = pageTitle(page)
    val away = page.str("state") == "retired"
    return listOfNotNull(
        over("Ask about this", "sparkle", PageOver.Ask).takeIf { nav.ask != null },
        over("What was true before", "history", PageOver.Before).takeIf { rows.before.isNotEmpty() },
        over("Approve all $n", "check", PageOver.ApproveAll).takeIf { n > 1 && reached && !readOnly },
        over("No to all $n", "close", PageOver.RefuseAll).takeIf { n > 1 && reached && !readOnly },
        over("Rename", "edit", PageOver.Rename).takeIf { !readOnly },
        MenuEntry("Copy as text", "copy") { copyText(wikiMarkdown(page.title, rows.groups), "Page") },
        MenuEntry(if (away) "Restore" else "Put away", if (away) "history" else "archive") {
            val said = if (away) "$title is back" else "$title is put away"
            does.actions.change(page, mapOf("state" to if (away) null else "retired"), said)
            if (!away) nav.back()
        }.takeIf { !readOnly }
    )
}

private class PageDoes(
    val pages: List<Row>,
    val actions: TaskActions,
    val review: ReviewOps,
    val readOnly: Boolean,
    val nav: WikiPageNav
)

@Composable
private fun PageOverlay(page: Row, rows: PageRows, now: Long, does: PageDoes, opens: PageOpens) {
    val close = { opens.over = null }
    val title = pageTitle(page)
    val all = plural(rows.waits.size, "fact")
    when (opens.over) {
        PageOver.Rename -> TextDialog("Rename", title, "Save", { t ->
            editedClaimText(page.title, t)?.let { does.actions.change(page, mapOf("title" to it), "Renamed") }
        }, close, maxLength = TITLE_MAX)
        PageOver.Ask -> ClaimTextSheet("Ask about this", "", "Ask", close, "What do you want to know?") { q ->
            does.nav.ask?.invoke(wikiAskText(q, does.pages, rows.facts, page.id, now))
        }
        PageOver.Add -> ClaimTextSheet("Add a fact", "", "Add it", close, claim = true) { text ->
            // A fact you write yourself needs no other yes.
            newFact(text, page.id, page.profile, System.currentTimeMillis(), state = "live")
                ?.let { does.actions.create(it, "Added") }
        }
        PageOver.Before -> BeforeSheet(title, rows, now, does, opens, close)
        PageOver.ApproveAll -> ConfirmDialog(
            "Approve $all?",
            "They go to $title.",
            "Approve",
            { does.review.approve(rows.waits) },
            onDismiss = close
        )
        PageOver.RefuseAll -> ConfirmDialog(
            "Say no to $all?",
            "They are not added to $title.",
            "No to all",
            { does.review.reject(rows.waits) },
            onDismiss = close
        )
        null -> {}
    }
}

@Composable
private fun BeforeSheet(
    title: String,
    rows: PageRows,
    now: Long,
    does: PageDoes,
    opens: PageOpens,
    close: () -> Unit
) = Sheet(close, "What was true before", padded = false) {
    rows.before.forEach { (f, until) ->
        val line = "Until ${shortDate(until, now)}"
        if (f.str("state") == "retired") {
            val fact = FactDoes(does.actions, does.readOnly, does.nav.chat) { opens.fact = it }
            MenuRow(f.str("text").orEmpty(), factEntries(f, title, now, fact), line = line)
        } else {
            ListRow(f.str("text").orEmpty(), line)
        }
    }
}

// Other words for a fact. Not sure keeps them beside it, and every session hears that both are said.
@Composable
private fun FactSheet(f: Row, actions: TaskActions, onDismiss: () -> Unit) {
    val old = f.str("text").orEmpty()
    val unsure = { text: String ->
        val note = contestText(text.trim().takeIf { it != old }.orEmpty(), System.currentTimeMillis())
        actions.change(f, mapOf("contested" to note), "Marked as not settled")
    }
    val save = { text: String ->
        editedClaimText(old, text)?.let { actions.change(f, mapOf("text" to it), "Saved") } ?: Unit
    }
    ClaimTextSheet(
        "Change the fact",
        old,
        "Save",
        onDismiss,
        claim = true,
        other = "Not sure" to unsure,
        onSave = save
    )
}
