package no.pradhan.agentview.nativeapp.app

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.net.protocolJson

// offline: seen before and not answering now.
data class MacOption(
    val name: String,
    val url: String,
    val running: Int,
    val current: Boolean,
    val offline: Boolean = false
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

private fun List<KnownMac>.without(answered: List<MacOption>) =
    filter { k -> answered.none { it.url == k.url || it.name == k.name } }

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

// The rows of the Mac page: the Macs that answered, then the known ones that did not. When the Mac in use gave no
// list (answered is null), it is the only one known to be offline, and only once that is sure (failed).
fun macRows(known: List<KnownMac>, answered: List<MacOption>?, origin: String, failed: Boolean): List<MacOption> {
    if (answered != null) {
        return answered + known.without(answered).map { MacOption(it.name, it.url, 0, current = false, offline = true) }
    }
    val inUse = if (known.any { it.url == origin }) emptyList() else listOf(KnownMac(macName(known, origin), origin))
    return (inUse + known).map { k ->
        MacOption(k.name, k.url, 0, current = k.url == origin, offline = failed && k.url == origin)
    }
}

// What to call the Mac in use: its name when it was seen before, else the host of its address.
fun macName(known: List<KnownMac>, origin: String): String = known.firstOrNull { it.url == origin }?.name
    ?: origin.substringAfter("://").substringBefore('/').substringBefore(':')

fun parseMacs(body: String, origin: String): List<MacOption> {
    val o = protocolJson.parseToJsonElement(body).jsonObject
    fun str(j: JsonObject, k: String) = j[k]?.jsonPrimitive?.contentOrNull.orEmpty()
    fun count(j: JsonObject) = j["running"]?.jsonPrimitive?.intOrNull ?: 0
    val here = MacOption(macLabel(str(o, "hostname")), origin, count(o), true)
    val others = (o["macs"] as? JsonArray).orEmpty().mapNotNull { e ->
        val m = e as? JsonObject ?: return@mapNotNull null
        val url = str(m, "url").ifEmpty { return@mapNotNull null }
        MacOption(macLabel(str(m, "name")), url, count(m), false)
    }
    return listOf(here) + others
}

fun mordinMacOf(body: String): String? =
    protocolJson.parseToJsonElement(body).jsonObject["hub"]?.jsonPrimitive?.contentOrNull?.ifEmpty { null }

private fun macLabel(name: String) = name.removeSuffix(".local").ifEmpty { "This Mac" }
