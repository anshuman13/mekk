package no.pradhan.agentview.nativeapp.chat.findings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.SwipeRow
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.FINDINGS_ROUTE
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.fixFinding
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.leaveFinding
import no.pradhan.agentview.nativeapp.chat.allwork.Missing
import no.pradhan.agentview.nativeapp.chat.buildpage.Mark
import no.pradhan.agentview.nativeapp.chat.buildpage.WorkLine
import no.pradhan.agentview.nativeapp.net.Finding
import no.pradhan.agentview.nativeapp.net.ReviewFindings
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.DiffCodeLine
import no.pradhan.agentview.nativeapp.workspace.ReadFindings
import no.pradhan.agentview.nativeapp.workspace.findingKey
import no.pradhan.agentview.nativeapp.workspace.langOf
import no.pradhan.agentview.nativeapp.workspace.rememberFindings

private const val ALL = "all "

// `all` opens the list of them instead of the first.
fun Hub.openFindings(chat: String, target: String, all: Boolean = false) =
    go(Place(FINDINGS_ROUTE, if (all) ALL + target else target, chat))

// What a review found, one at a time and the most serious first. Leave it leads to the next one, Fix it to the chat,
// which starts on it.
@Composable
internal fun FindingsPage(hub: Hub, chat: String, id: String, onBack: () -> Unit) {
    val read = rememberFindings(hub, id.removePrefix(ALL))
    val review = read.review
    // The key of the one on the page, null for the first that waits.
    var at by rememberSaveable(id) { mutableStateOf<String?>(null) }
    var list by rememberSaveable(id) { mutableStateOf(id.startsWith(ALL)) }
    // The list was opened from one of them.
    var over by rememberSaveable(id) { mutableStateOf(false) }
    val one = review?.findings?.let { all -> all.firstOrNull { findingKey(it) == at } ?: all.firstOrNull() }
    if (one != null && !list) {
        val steps = remember(hub, chat) { Steps(hub, chat) }
        OneFinding(hub, review, one, onBack, {
            steps.leave(review, one, { to -> at = findingKey(to) }, onBack)
        }, { steps.fix(review, one, onBack) }) {
            over = true
            list = true
        }
        return
    }
    val back = { if (over && one != null) list = false else onBack() }
    BackHandler(onBack = back)
    // A search begun while they load stays when they are there.
    AllFindings(hub, chat, read, back, { list = true }) {
        at = findingKey(it)
        list = false
    }
}

// Sends one answer at a time and goes on once the server has it. Why it could not be done shows over the buttons, and
// you stay.
private class Steps(val hub: Hub, val chat: String) {
    private var going = false

    fun leave(review: ReviewFindings, f: Finding, onGo: (Finding) -> Unit, onLast: () -> Unit) {
        if (going) return
        going = true
        val next = nextFinding(review.findings, findingKey(f))
        hub.leaveFinding(chat, review, f, onBack = { onGo(f) }) { ok ->
            going = false
            if (ok) next?.let(onGo) ?: onLast()
        }
    }

    fun fix(review: ReviewFindings, f: Finding, onBack: () -> Unit) {
        if (going) return
        going = true
        hub.fixFinding(chat, review, f) { ok ->
            going = false
            if (ok) {
                onBack()
                hub.showChat(chat)
            }
        }
    }
}

@Composable
private fun OneFinding(
    hub: Hub,
    review: ReviewFindings,
    f: Finding,
    onBack: () -> Unit,
    onLeave: () -> Unit,
    onFix: () -> Unit,
    onAll: () -> Unit
) = Column(Modifier.fillMaxSize()) {
    val at = review.findings.indexOf(f) + review.done + 1
    WhereHeader(null, "$at of ${review.findings.size + review.done}", onBack) {
        RoundAction("list-unordered", "All findings", onAll)
    }
    key(findingKey(f)) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp12)) {
            PageLine(weightWord(f))
            LargeTitle(f.summary, lines = Int.MAX_VALUE)
            f.failure?.takeIf { it.isNotBlank() }?.let {
                val words = Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp4)
                Text(it, words, style = Type.body, color = palette.fg)
            }
            Lines(f)
        }
    }
    if (!hub.readOnly) {
        FootButtons(hub.shell.snackFloor) {
            FootButton("Leave it", onLeave)
            FootButton("Fix it", onFix, filled = true)
        }
    }
}

@Composable
private fun Lines(f: Finding) {
    val lines = f.code?.let { code -> code.lines.mapIndexed { i, line -> code.start + i to line } }.orEmpty()
    Column(
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4).fillMaxWidth()
            .clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.groupCard)
    ) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = Tokens.touch).padding(horizontal = Tokens.sp6),
            Arrangement.spacedBy(Tokens.sp4),
            Alignment.CenterVertically
        ) {
            TileworkIcon("file", null, Tokens.iconSm, tint = palette.fgMuted)
            OneLine(f.file, style = Type.subheadline, color = palette.fg)
        }
        val lang = langOf(f.file)
        val wide = rememberScrollState()
        lines.forEach { (n, line) ->
            DiffCodeLine(DiffLine(' ', line), lang, wrap = true, scroll = wide, number = "$n")
        }
        if (lines.isNotEmpty()) Spacer(Modifier.height(Tokens.sp4))
    }
}

// The lines around a finding.
@Composable
internal fun FoundLines(lines: List<DiffLine>, path: String) {
    val lang = langOf(path)
    val wide = rememberScrollState()
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.sunken)
            .padding(vertical = Tokens.sp4)
    ) {
        lines.forEach { DiffCodeLine(it, lang, wrap = true, scroll = wide, gutter = Tokens.sp8) }
    }
}

@Composable
private fun AllFindings(
    hub: Hub,
    chat: String,
    read: ReadFindings,
    onBack: () -> Unit,
    onSearch: () -> Unit,
    onOpen: (Finding) -> Unit
) = Column(Modifier.fillMaxSize()) {
    val title by hub.store.state.select { st -> st.live.firstOrNull { it.id == chat }?.title ?: "Session" }
    var query by rememberSaveable { mutableStateOf<String?>(null) }
    val close = { query = null }
    BackHandler(query != null, close)
    val typed = query
    val review = read.review
    if (review == null && read.failed) {
        WhereHeader(null, title, onBack)
        return@Column Missing(NOT_LOADED, read.retry)
    }
    if (typed == null) {
        val search = {
            onSearch()
            query = ""
        }
        WhereHeader(null, title, onBack) { RoundAction("search", "Search the findings", search) }
        LargeTitle("All findings")
    } else {
        WhereHeader(null, "All findings", close)
        SearchField(typed, { query = it }, "Search the findings", focus = true)
    }
    when {
        review != null -> FoundFindings(hub, chat, review, typed.orEmpty(), { query = "" }, onOpen)
        read.loading -> Loading("Loading\u2026", small = false)
        else -> EmptyState(noFindings(0), small = false)
    }
}

@Composable
private fun FoundFindings(
    hub: Hub,
    chat: String,
    review: ReviewFindings,
    typed: String,
    onClear: () -> Unit,
    onOpen: (Finding) -> Unit
) {
    val found = remember(review, typed) { findFindings(review.findings, typed) }
    when {
        review.findings.isEmpty() -> EmptyState(noFindings(review.done), small = false)
        found.isEmpty() -> EmptyState("Nothing found", small = false) { Button("Clear search", onClear) }
        else -> Column(Modifier.fillMaxSize()) {
            LazyColumn(Modifier.weight(1f)) {
                found.groupBy(::weightWord).forEach { (weight, own) ->
                    item(key = weight) { GroupName(weight, first = true) }
                    items(own) { f ->
                        val leave = SwipeAction("Leave", "close") { hub.leaveFinding(chat, review, f) }
                        key(findingKey(f)) { WeightRow(f, leave.takeIf { !hub.readOnly }) { onOpen(f) } }
                    }
                }
            }
            if (!hub.readOnly && typed.isEmpty()) FixAll(hub, chat, review)
        }
    }
}

@Composable
private fun WeightRow(f: Finding, leave: SwipeAction?, onOpen: () -> Unit) =
    SwipeRow(null, leave) { WorkLine(f.summary, null, onOpen, weightMark(f), f.file) }

private fun weightMark(f: Finding) = if (f.weight == "serious") Mark.NotBuilt else Mark.Waiting

@Composable
private fun FixAll(hub: Hub, chat: String, review: ReviewFindings) = FootButtons(hub.shell.snackFloor) {
    var going by remember(review) { mutableStateOf(false) }
    FootButton("Fix all", {
        going = true
        hub.fixFinding(chat, review, null) { ok ->
            going = false
            if (ok) hub.showChat(chat)
        }
    }, filled = true, enabled = !going)
}
