package no.pradhan.agentview.nativeapp.app.waiting

import android.app.AlarmManager
import android.app.Application
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import no.pradhan.agentview.nativeapp.NoticeReceiver
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.NoticeOp
import no.pradhan.agentview.nativeapp.app.Notifier
import no.pradhan.agentview.nativeapp.app.keptOf
import no.pradhan.agentview.nativeapp.app.minuteOfDay
import no.pradhan.agentview.nativeapp.app.push.pushOf
import no.pradhan.agentview.nativeapp.app.quietWindow
import no.pradhan.agentview.nativeapp.app.silentNotice
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.net.decodeOrKeep
import no.pradhan.agentview.nativeapp.net.protocolJson

private const val KEY = "waitingChats"

// The chats that wait for you on all Macs, from the event stream and from pushes, and their two notifications. Kept in
// the preferences, so they are still known after Android stopped the app.
class WaitingChats(private val app: Application) {
    private val prefs = app.getSharedPreferences("agentview", Context.MODE_PRIVATE)
    private val kv = PrefsKeyValue(prefs)
    private val notifier by lazy { Notifier(app) }

    private fun state() = kv.decodeOrKeep(KEY, WaitingState.serializer(), WaitingState())

    val chats: List<WaitingChat> @Synchronized get() = state().chats

    private fun pushes(mac: String) = pushOf(app).state.value.registeredAt(mac)

    // `seen`: what waits in a chat you look at. It is no news once you leave.
    fun heard(mac: String, now: List<WaitingChat>, seen: List<String>, quiet: Boolean) =
        change(quiet) { it.noted(seen).heard(mac, now, ::pushes, System.currentTimeMillis()) }

    // Which of these would make a sound.
    @Synchronized fun news(now: List<WaitingChat>) = state().let { s -> now.any(s::rings) }

    fun pushed(c: WaitingChat, quiet: Boolean, minute: Int) = change(quiet, minute) { it.pushed(c) }

    // Answered here or on another device.
    fun over(ask: String, at: Long = System.currentTimeMillis()) = change { it.over(ask, at) }

    fun back(n: Notice) = change { it.back(n, System.currentTimeMillis()) }

    // What came of a press, for a minute. The next chat has the place after it.
    private fun note(n: Notice, text: String, detail: String, offer: Offer) =
        Note(n, text, detail, offer, System.currentTimeMillis() + NOTE_MS)

    fun notSent(n: Notice, why: String, said: String, again: Offer) =
        change { it.copy(note = note(n, why, said, again)) }

    // It arrived, or the request was gone.
    fun done(n: Notice) = change { it.pressed(n.waits, System.currentTimeMillis(), null) }

    fun done(n: Notice, text: String, detail: String = "", offer: Offer = Offer.Nothing) =
        change { it.pressed(n.waits, System.currentTimeMillis(), note(n, text, detail, offer)) }

    // The answer waits for its Mac, which the place says in place of the note it was given in.
    fun kept(n: Notice) = change { s -> s.copy(note = s.note?.takeIf { it.notice.waits != n.waits }) }

    fun moved(mac: String) = change { it.onlyOf(mac, ::pushes) }

    // It stays away until something new waits.
    fun swiped(place: Int, asks: List<String>) = change { it.swipedAway(place, asks) }

    fun show() = change { it }

    // Only one place rings: the first when its own chat is new, else the line.
    @Synchronized private fun change(
        quiet: Boolean = false,
        minute: Int = minuteOfDay(),
        step: (WaitingState) -> WaitingState
    ) {
        val was = state()
        val at = System.currentTimeMillis()
        val next = step(was).let { s -> s.copy(note = s.note?.takeIf { it.until > at }) }
        val news = next.chats.filter(next::rings)
        val now = next.noted(next.chats.flatMap { it.asks })
            .let { if (news.isEmpty()) it else it.copy(swiped = emptyMap()) }
        if (now != was) kv.put(KEY, protocolJson.encodeToString(WaitingState.serializer(), now))
        if (now.note != null && now.note != was.note) wake(now.note.until - at)

        val night = quietWindow(prefs.getString("quietHours", null))
        val loud = news.filterNot { quiet || silentNotice(it.notice, minute, night) }.map { it.ask }
        val given = keptOf(app).all().map { it.notice.waits }.toSet()
        val places = placesOf(now.chats.filterNot { it.ask in given }, keptOf(app).waiting(), now.note)
        val rings = places.entries.firstOrNull { (_, p) -> p.asks.any { it in loud } }?.key
        for (id in listOf(FIRST_PLACE, LINE_PLACE)) {
            val hidden = now.swiped[id].orEmpty()
            notifier.place(id, places[id]?.takeUnless { p -> hidden.containsAll(p.asks) }, loud = id == rings)
        }
    }

    // Android can have stopped the app by the time the note goes.
    private fun wake(after: Long) {
        val intent = Intent(NoticeOp.PLACES).setClass(app, NoticeReceiver::class.java)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val due = PendingIntent.getBroadcast(app, 0, intent, flags)
        val at = SystemClock.elapsedRealtime() + after
        app.getSystemService(AlarmManager::class.java)
            ?.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, due)
    }
}

private var current: Pair<Context, WaitingChats>? = null

// One per process, as the stream and pushes come at the same time.
@Synchronized fun waitingOf(context: Context): WaitingChats {
    val app = context.applicationContext as Application
    current?.let { (of, chats) -> if (of === app) return chats }
    return WaitingChats(app).also { current = app to it }
}
