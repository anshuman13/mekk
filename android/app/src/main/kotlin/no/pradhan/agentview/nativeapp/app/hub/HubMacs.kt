package no.pradhan.agentview.nativeapp.app.hub

import android.content.SharedPreferences
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.launch
import kotlinx.serialization.builtins.ListSerializer
import no.pradhan.agentview.nativeapp.app.KnownMac
import no.pradhan.agentview.nativeapp.app.MacOption
import no.pradhan.agentview.nativeapp.app.away.followAddresses
import no.pradhan.agentview.nativeapp.app.knownAfter
import no.pradhan.agentview.nativeapp.app.macName
import no.pradhan.agentview.nativeapp.app.mordinMacOf
import no.pradhan.agentview.nativeapp.app.parseMacs
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.Reach
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson
import java.util.concurrent.TimeUnit

// A Mac that sleeps does not answer at all.
private const val LOOK_S = 6L
private const val MACS_KEY = "macs"
private const val MORDIN_KEY = "mordinMac"
private val knownList = ListSerializer(KnownMac.serializer())

// The Macs that answer now. They are kept on the phone, so one that is off later still has its row.
suspend fun Hub.macs(origin: String): List<MacOption> =
    api.get("/api/connect", slow = true).let { body ->
        mordinMacOf(body)?.let { prefs.edit().putString(MORDIN_KEY, it).apply() }
        parseMacs(body, origin).also(::keepAnswered)
    }

// Asks for the name of the Mac in use and of Mordin's once, so a notification or the line over a page can say it.
internal suspend fun Hub.learnMac() {
    val mac = origin.value
    val known = knownMacs().any { it.url == mac } && prefs.contains(MORDIN_KEY)
    if (!readOnly && !known) attempt { macs(mac) }
}

fun Hub.mordinMac(): String = prefs.getString(MORDIN_KEY, null) ?: "Mordin's Mac"

// When the Mac in use last sent anything, 0 when that is not known.
fun Hub.seenAt(): Long = maxOf(stream.lastSeen, knownMacs().firstOrNull { it.url == origin.value }?.seen ?: 0L)

internal fun Hub.saveSeen() {
    val at = stream.lastSeen
    val macs = knownMacs()
    if (macs.any { it.url == origin.value && it.seen < at }) {
        keepMacs(macs.map { if (it.url == origin.value) it.copy(seen = at) else it })
    }
}

internal fun Hub.nameMac() { Reach.mac = macName(knownMacs(), origin.value) }

// Looks for the Mac and Mordin now, in place of at the next try.
fun Hub.lookAgain() {
    if (!connected.value) retry()
    viewModelScope.launch { codex.sync() }
}

fun Hub.knownMacs(): List<KnownMac> = knownMacs(prefs)

fun knownMacs(prefs: SharedPreferences): List<KnownMac> = prefs.getString(MACS_KEY, null)?.let {
    runCatching { protocolJson.decodeFromString(knownList, it) }.getOrNull()
}.orEmpty()

// What waits for it goes too, which the app asks about first.
fun Hub.forgetMac(url: String) {
    outbox.items.value.filter { it.mac == url }.forEach { outbox.cancel(it.id) }
    keepMacs(knownMacs().filter { it.url != url })
}

// Asks this Mac itself, as the one in use can't tell.
internal suspend fun Hub.macAnswers(url: String): Boolean {
    val quick = client.newBuilder().callTimeout(LOOK_S, TimeUnit.SECONDS).build()
    val answers = Api({ url }, quick).answers()
    val now = System.currentTimeMillis()
    if (answers) keepMacs(knownMacs().map { if (it.url == url) it.copy(seen = now) else it })
    return answers
}

internal fun Hub.keepAnswered(macs: List<MacOption>) {
    keepMacs(knownAfter(knownMacs(), macs, System.currentTimeMillis()))
    viewModelScope.launch { followAddresses() }
}

internal fun Hub.keepMacs(macs: List<KnownMac>) {
    prefs.edit().putString(MACS_KEY, protocolJson.encodeToString(knownList, macs)).apply()
    nameMac()
}
