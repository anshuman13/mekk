package no.pradhan.agentview.nativeapp.app

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.app.away.notAnsweredLine
import no.pradhan.agentview.nativeapp.net.protocolJson

// A Mac that answered.
data class MacOption(val name: String, val url: String)

enum class MacButton { Use, Retry }

data class MacRow(
    val name: String,
    val url: String,
    val under: String,
    val button: MacButton?,
    // The Mac in use.
    val on: Boolean
)

// A Mac this phone has listed before. The server names only the Macs that answer it, so the phone keeps the rest.
// seen is when it last answered and used when it was last in use, 0 when that is not known. was: its old addresses.
@Serializable
data class KnownMac(
    val name: String,
    val url: String,
    val seen: Long = 0,
    val used: Long = 0,
    val was: List<String> = emptyList()
)

private const val OLD_ADDRESSES = 5

fun macUrl(address: String) =
    address.trim().trimEnd('/').let { if (it.isEmpty() || "://" in it) it else "http://$it" }

// Each keeps its place in the list, also with another name or address.
fun knownAfter(known: List<KnownMac>, answered: List<MacOption>, now: Long): List<KnownMac> {
    val new = answered.toMutableList()
    val kept = known.mapNotNull { k ->
        val a = answered.firstOrNull { it.url == k.url } ?: answered.firstOrNull { it.name == k.name }
        when {
            a == null -> k
            new.remove(a) -> {
                val was = if (a.url == k.url) k.was else (k.was - a.url + k.url).takeLast(OLD_ADDRESSES)
                k.copy(name = a.name, url = a.url, seen = now, was = was)
            }
            else -> null
        }
    }
    return kept + new.map { KnownMac(it.name, it.url, now) }
}

// As mac_rows on the desktop, both by shared/fixtures/mac-rows.json: the Mac in use, then the others in the order they
// were first seen. answers lacks a Mac that was not heard yet, and away is of the one in use.
fun macRows(
    known: List<KnownMac>,
    used: MacOption,
    away: Boolean,
    answers: Map<String, Boolean>,
    now: Long
): List<MacRow> {
    val seen = known.firstOrNull { it.url == used.url }?.seen ?: 0L
    val under = if (away) "In use. ${notAnsweredLine(seen, now)}" else "In use"
    val first = MacRow(used.name, used.url, under, MacButton.Retry.takeIf { away }, on = true)
    return listOf(first) + known.filter { it.url != used.url }.map { m ->
        val (line, button) = when (answers[m.url]) {
            null -> "Looking" to null
            true -> "Answers" to MacButton.Use
            false -> notAnsweredLine(m.seen, now) to MacButton.Retry
        }
        MacRow(m.name, m.url, line, button, on = false)
    }
}

// Of the question before a Mac is taken out of the list. Null when nothing waits for it, and then nothing is asked.
fun removeAsks(waiting: Int): String? = when (waiting) {
    0 -> null
    1 -> "A message that waits for it is deleted."
    else -> "$waiting messages that wait for it are deleted."
}

// What to call the Mac in use: its name when it was seen before, else the host of its address.
fun macName(known: List<KnownMac>, origin: String): String = known.firstOrNull { it.url == origin }?.name
    ?: origin.substringAfter("://").substringBefore('/').substringBefore(':')

fun parseMacs(body: String, origin: String): List<MacOption> {
    val o = protocolJson.parseToJsonElement(body).jsonObject
    fun str(j: JsonObject, k: String) = j[k]?.jsonPrimitive?.contentOrNull.orEmpty()
    val here = MacOption(macLabel(str(o, "hostname")), origin)
    val others = (o["macs"] as? JsonArray).orEmpty().mapNotNull { e ->
        val m = e as? JsonObject ?: return@mapNotNull null
        val url = str(m, "url").ifEmpty { return@mapNotNull null }
        MacOption(macLabel(str(m, "name")), url)
    }
    return listOf(here) + others
}

fun mordinMacOf(body: String): String? =
    protocolJson.parseToJsonElement(body).jsonObject["hub"]?.jsonPrimitive?.contentOrNull?.ifEmpty { null }

private fun macLabel(name: String) = name.removeSuffix(".local").ifEmpty { "This Mac" }
