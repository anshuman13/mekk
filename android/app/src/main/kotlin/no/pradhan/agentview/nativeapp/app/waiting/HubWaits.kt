@file:Suppress("MatchingDeclarationName")

package no.pradhan.agentview.nativeapp.app.waiting

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.transformLatest
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.NoticeKind
import no.pradhan.agentview.nativeapp.app.PLAN_READY
import no.pradhan.agentview.nativeapp.app.asked
import no.pradhan.agentview.nativeapp.app.buildAsk
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.knownMacs
import no.pradhan.agentview.nativeapp.app.macName
import no.pradhan.agentview.nativeapp.app.noticeAsk
import no.pradhan.agentview.nativeapp.app.pushedChatLink
import no.pradhan.agentview.nativeapp.app.quickHttp
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.BuildApi
import no.pradhan.agentview.nativeapp.net.ChatRun
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.ServerMessage
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.parsePending
import no.pradhan.agentview.nativeapp.sessions.mutedIds

// The last lists of the Mac the event stream is open to, which after a switch is for a moment not the one in use.
// `runs` is null until they came.
internal data class Heard(val mac: String, val live: List<LiveChat>, val runs: List<ChatRun>?)

internal fun Hub.hear(m: ServerMessage, mac: String) {
    when (m) {
        is ServerMessage.Live -> lists.update { Heard(mac, m.chats, it?.runs?.takeIf { _ -> it.mac == mac }) }
        is ServerMessage.Runs -> lists.update { it?.takeIf { h -> h.mac == mac }?.copy(runs = m.runs) }
        else -> Unit
    }
}

private data class Look(val mac: String, val waits: List<Waits>, val onScreen: String)

// Tells the list of waiting chats what the event stream says, also while the app is open. A dropped stream says
// nothing.
@OptIn(ExperimentalCoroutinesApi::class)
internal fun Hub.watchWaits() {
    val onScreen = combine(store.state.map { it.shownId }, shell.chatShows, foregroundNow) { chat, shows, up ->
        if (shows && up) chat else ""
    }
    val silenced = combine(muted, workspace.map { it.saved }.distinctUntilChanged(), ::mutedIds)
    viewModelScope.launch(Dispatchers.IO) {
        combine(lists, silenced, onScreen, origin) { heard, mutes, chat, mac -> Triple(heard, mutes, chat) to mac }
            .transformLatest { (now, mac) ->
                val (heard, mutes, chat) = now
                val runs = heard?.runs
                if (runs == null || heard.mac != mac) return@transformLatest
                emit(Look(mac, waitsOf(heard.live, runs, mutes, System.currentTimeMillis()), chat))
                // A stop time that passes changes no message.
                val stops = runs.filter { isQuiet(it, System.currentTimeMillis()) }.mapNotNull { it.until }
                for (stop in stops.sorted()) {
                    delay(stop - System.currentTimeMillis() + 1)
                    emit(Look(mac, waitsOf(heard.live, runs, mutes, System.currentTimeMillis()), chat))
                }
            }.distinctUntilChanged().conflate().collect { tell(it) }
    }
    viewModelScope.launch(Dispatchers.IO) { origin.collect { waitingOf(app).moved(it) } }
}

// You started the day or went through the message of the morning, so it goes from all your devices.
internal fun Hub.morningOpened() {
    viewModelScope.launch(Dispatchers.IO) {
        waitingOf(app).opened()
        if (!readOnly) attempt { api.morningOpened() }
    }
}

private suspend fun Hub.tell(look: Look) {
    val chats = waitingOf(app)
    val was = chats.chats.filter { it.isOn(look.mac) }.associateBy { it.notice.chatId }
    val (seen, away) = look.waits.partition { it.chat == look.onScreen }
    val now = away.map { w -> waitingChat(w, look.mac, was[w.chat]) }
    // While you use the Mac app there, the phone makes no sound.
    val quiet = chats.news(now) && Api({ look.mac }, quickHttp).desktopInUse()
    // You switched Macs while it was read.
    if (look.mac == origin.value) chats.heard(look.mac, now, seen.flatMap { it.asks }, quiet)
}

private suspend fun Hub.waitingChat(w: Waits, mac: String, was: WaitingChat?): WaitingChat {
    val name = macName(knownMacs(), mac)
    if (was != null && was.from == w.from) {
        return was.copy(notice = was.notice.copy(chat = w.title, mac = name), asks = w.asks, since = w.since)
    }
    val n = Notice(
        NoticeKind.Approval,
        w.chat,
        title = "",
        body = PLAN_READY,
        origin = mac,
        mac = name,
        chat = w.title,
        link = pushedChatLink(w.chat, w.session, mac),
        waits = w.asks.first(),
        ofTask = w.ofTask
    )
    val api = Api({ mac }, quickHttp)
    val open = w.request?.let(::parsePending)
    val run = w.run.takeUnless { n.waits.startsWith("plan:") }
    val full = when {
        open != null -> if (wasCut(w.request)) noticeAsk(api, n, open) else asked(n, listOf(open))
        run != null -> runAsk(api, n, run)
        else -> n
    }
    // Read again at the next change when it could not be read.
    val unread = open == null && run?.engine == true && full.build == null
    return WaitingChat(full, w.asks, w.since, if (unread) "" else w.from)
}

private suspend fun runAsk(api: Api, n: Notice, run: ChatRun): Notice {
    val said = run.rounds.lastOrNull()?.line?.takeIf { run.asked && it.isNotEmpty() } ?: run.why
    val told = n.copy(body = said, run = true, runId = run.id)
    return if (run.engine) buildAsk(BuildApi(api), told) else told
}
