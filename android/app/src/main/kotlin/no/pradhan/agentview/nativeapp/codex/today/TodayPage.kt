package no.pradhan.agentview.nativeapp.codex.today

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.flow.map
import no.pradhan.agentview.nativeapp.app.DeepLink
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.LocalMeetingTitles
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.overview.ANY_FIRST
import no.pradhan.agentview.nativeapp.codex.overview.DayEntries
import no.pradhan.agentview.nativeapp.codex.overview.DayRowDoes
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.homeDayOf
import no.pradhan.agentview.nativeapp.codex.thread.Card
import no.pradhan.agentview.nativeapp.codex.thread.CardLog
import no.pradhan.agentview.nativeapp.codex.thread.brokenNow
import no.pradhan.agentview.nativeapp.codex.thread.cardsNow
import no.pradhan.agentview.nativeapp.codex.thread.rowsNow
import no.pradhan.agentview.nativeapp.folders.folderOf
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.ops.pulls.PullIn
import no.pradhan.agentview.nativeapp.ops.pulls.allPulls
import no.pradhan.agentview.nativeapp.ops.pulls.isReady
import no.pradhan.agentview.nativeapp.ops.pulls.openPull
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.ChatSign
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.MordinMark
import no.pradhan.agentview.nativeapp.ui.SignIcon
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select

// How many of what needs you show before "Show N more".
private const val NEEDS_SHOWN = 5

// Where the page of today leads. card opens the conversation with that card on top.
internal class TodayLinks(
    val row: (Row) -> Unit,
    val meeting: (Row) -> Unit,
    val card: (String) -> Unit,
    val day: () -> Unit
)

// Where the app opens: what needs you, then the meetings and tasks of today.
@Composable
internal fun TodayPage(
    hub: Hub,
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    links: TodayLinks
) {
    val needs = needsNow(hub, st, profile, now)
    val day = remember(st.items, st.meetings, profile, now / MINUTE_MS) {
        homeDayOf(st.items, st.meetings, profile, now)
    }
    val entries = day.late + day.before + day.after + day.any.take(ANY_FIRST)
    val open = { r: Row -> if (r.table == "meetings") links.meeting(r) else links.row(r) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp16)) {
        NeedsGroup(needs) { hub.openNeed(it, links) }
        GroupName("Today", first = needs.isEmpty(), inset = Tokens.listPad)
        if (entries.isEmpty()) {
            HintLine("Nothing is planned for today")
        } else {
            DayEntries(entries, st, now, DayRowDoes(open, actions, plain = true))
        }
        MoreRow("All of today", links.day, icon = "chevron-right", start = Tokens.listPad)
    }
}

@Composable
private fun NeedsGroup(needs: List<NeedLine>, open: (NeedLine) -> Unit) {
    if (needs.isEmpty()) return
    var all by rememberSaveable { mutableStateOf(false) }
    GroupName("Needs you", first = true, inset = Tokens.listPad)
    needs.take(if (all) needs.size else NEEDS_SHOWN).forEach { n -> NeedRow(n) { open(n) } }
    if (!all && needs.size > NEEDS_SHOWN) {
        MoreRow("Show ${needs.size - NEEDS_SHOWN} more", { all = true }, start = Tokens.listPad)
    }
}

private fun Hub.openNeed(n: NeedLine, links: TodayLinks) = when (n) {
    is NeedLine.Session -> link.value = DeepLink(chat = n.chat.id)
    is NeedLine.Pull -> openPull(n.pull)
    is NeedLine.Card -> links.card(n.key)
}

@Composable
private fun needsNow(hub: Hub, st: CodexState, profile: String?, now: Long): List<NeedLine> {
    val connected by hub.connected.collectAsStateWithLifecycle()
    WhileStarted(connected) { if (connected) hub.setup.look() }
    val live by hub.store.state.select { s -> s.live.map { it.id } }
    val (pulls, _) = rememberLoad(live) { hub.allPulls(false) }
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val rows = rowsNow(hub, st)
    val broken = brokenNow(hub, st)
    val log = remember(hub) { CardLog(PrefsKeyValue(hub.prefs)) }
    val titles = LocalMeetingTitles.current
    val (said, away) = log.said to log.away
    return remember(rows, broken, pulls.data, ws, profile, now / MINUTE_MS, said, away) {
        val cards = cardsNow(rows, profile, now, said, away)
        // The sessions of both profiles: they are on Code, which has no filter either.
        val waiting = cards.mapNotNull { ((it as? Card.Waits)?.need as? Need.Chat)?.chat }
        val ready = pulls.data.orEmpty().flatMap { at -> at.prs.filter(::isReady).map { PullIn(at, it) } }
        val rest = broken.filter { (away[it.key] ?: 0L) <= now } +
            cards.filter { (it as? Card.Waits)?.need !is Need.Chat }
        waiting.map { sessionLine(it, folderName(ws.folderOf(it.cwd)), now) } + ready.map { pullLine(it, now) } +
            rest.mapNotNull { cardLine(it, now, titles) }
    }
}

// Its mark in a circle, its name, and what it wants.
@Composable
private fun NeedRow(n: NeedLine, onOpen: () -> Unit) = ListRow(
    n.title,
    n.line.ifEmpty { null },
    leading = {
        Box(
            Modifier.size(Tokens.controlMd).background(palette.sunken, CircleShape),
            contentAlignment = Alignment.Center
        ) { NeedMark(n) }
    },
    clamp = 2,
    metaClamp = 1,
    dense = true,
    onClick = onOpen
)

@Composable
private fun NeedMark(n: NeedLine) = when (n) {
    is NeedLine.Session -> SignIcon(ChatSign.NeedsYou)
    is NeedLine.Pull -> TileworkIcon("git-pull-request", null, Tokens.icon, tint = palette.ok)
    is NeedLine.Card -> MordinMark()
}
