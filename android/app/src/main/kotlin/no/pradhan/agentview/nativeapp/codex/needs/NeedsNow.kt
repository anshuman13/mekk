package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.pulls.pullList
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.LocalMeetingTitles
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Sending
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.overview.briefToday
import no.pradhan.agentview.nativeapp.codex.overview.isFault
import no.pradhan.agentview.nativeapp.folders.folderOf
import no.pradhan.agentview.nativeapp.net.asked
import no.pradhan.agentview.nativeapp.ops.pulls.PullRequest
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select

private val NOT_YOURS = setOf("others", "done")

// What needs you at this moment, for the list on Today and the page of each.

@Composable
private fun rowsNow(hub: Hub, st: CodexState): CardRows {
    val live by hub.store.state.select { it.live }
    val sends = hub.replies.wait
    // A reply that went out is done before the sync says so.
    val items = st.items.filterNot { it.key in sends.leaving || sends.of(it.key) is Sending.Sent }
    // One you answered goes on once its Undo is over.
    val chats = live.filter { c -> c.asked?.id?.let(hub.answers::of) == null }
    val elsewhere = hub.elsewhere.now?.let { e -> e.copy(rows = e.rows.filter { hub.answers.of(it.request) == null }) }
    return CardRows(chats, items, st.meetings, st.briefs, elsewhere)
}

// What fails or needs a new sign-in, with when it last worked.
@Composable
internal fun brokenNow(hub: Hub, st: CodexState): List<Card.Broken> {
    val rows = hub.setup.rows
    return remember(rows, st.scans) {
        val worked = st.scans.associate { "scan:${it.scan}" to it.ok }
        rows.filter(::isFault).map { Card.Broken(it, worked[it.id]) }
    }
}

// Reads the chats on other Macs that the brief names.
@Composable
private fun LookElsewhere(hub: Hub, st: CodexState, profile: String?, now: Long) {
    val names = remember(st.briefs, profile, now / MINUTE_MS) {
        briefToday(st.briefs, profile, now).orEmpty().any(::aboutChat)
    }
    val mac by hub.origin.collectAsStateWithLifecycle()
    WhileStarted(names, mac) {
        while (names) {
            hub.elsewhere.look()
            delay(ELSEWHERE_MS)
        }
    }
}

@Composable
internal fun cardsNow(hub: Hub, st: CodexState, profile: String?, now: Long, log: CardLog): List<Card> {
    val connected by hub.connected.collectAsStateWithLifecycle()
    WhileStarted(connected) { if (connected) hub.setup.look() }
    LookElsewhere(hub, st, profile, now)
    val rows = rowsNow(hub, st)
    val broken = brokenNow(hub, st)
    val full = st.full?.takeIf { it.until > now }
    val (said, away) = log.said to log.away
    return remember(rows, broken, full, profile, now / MINUTE_MS, said, away) {
        needsOf(rows, profile, now, Around(full, broken, away), said)
    }
}

@Composable
internal fun rememberNames(hub: Hub): NeedNames {
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val titles = LocalMeetingTitles.current
    return remember(ws, titles) { NeedNames({ folderName(ws.folderOf(it)) }, titles) }
}

// What needs you, and the pull requests that are yours or wait for your review.
class NeedsNow(val lines: List<NeedLine>, val pulls: List<PullRequest>)

// The rows of Home: the morning, the sessions that wait, the pull requests to merge, then the rest.
@Composable
internal fun needsNow(hub: Hub, st: CodexState, profile: String?, now: Long, log: CardLog): NeedsNow {
    val live by hub.store.state.select { s -> s.live.map { it.id } }
    val (pulls, _) = rememberLoad(live) { hub.pullList(fresh = false) }
    val cards = cardsNow(hub, st, profile, now, log)
    val names = rememberNames(hub)
    val brief = remember(st.briefs, st.items, cards, profile, now / MINUTE_MS, log.away) {
        briefLine(st, cards, profile, now).takeIf { (log.away[BRIEF] ?: 0L) <= now }
    }
    return remember(cards, brief, pulls.data, names, now / MINUTE_MS) {
        val yours = pulls.data?.pulls.orEmpty().filter { it.group !in NOT_YOURS }
        val ready = yours.filter { it.group == "ready" }
        val lines = cards.map { cardLine(it, now, names) }
        val sessions = lines.filter { it.key.startsWith("chat:") }
        val all = listOfNotNull(brief) + sessions + ready.map { pullLine(it, now) } + (lines - sessions.toSet())
        NeedsNow(all, yours)
    }
}
