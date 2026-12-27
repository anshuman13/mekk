package no.pradhan.agentview.nativeapp.codex.slack

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.anshuman13.tilework.BadgeTone
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import no.pradhan.agentview.nativeapp.app.ActionResult
import no.pradhan.agentview.nativeapp.codex.AssistantRemote
import no.pradhan.agentview.nativeapp.codex.NOON
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.atHour
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayLabel
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.ymd
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.net.Writes
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.loadErrorText
import java.time.LocalDate

// Replies in Slack while you are away: the part of the hub's GET /autopilot the phone shows (docs/autopilot.md).
// backup is who to ask meanwhile.
@Serializable
data class SlackAway(
    val from: String = "",
    val to: String = "",
    val backup: String = "",
    val note: String = ""
)

@Serializable
data class SlackConfig(
    val enabled: Boolean = false,
    @SerialName("auto_send") val autoSend: Boolean = false,
    @SerialName("dry_run") val dryRun: Boolean = false,
    val away: SlackAway = SlackAway(),
    // Who never gets a reply.
    val escalate: List<String> = emptyList(),
    val channels: List<String> = emptyList(),
    val dms: Boolean = true
)

@Serializable
data class SlackCheck(val ok: Long? = null, val failed: Long? = null)

@Serializable
data class SlackAsk(
    val id: String = "",
    val who: String? = null,
    val chat: String? = null,
    val status: String = "",
    val text: String? = null,
    val url: String? = null,
    val at: Long = 0,
    val why: String? = null,
    // It could not be sent, and Mordin tries again.
    val trying: Boolean = false
)

// The two replies as people get them: that you are away, and what stands before an answer.
@Serializable
data class SlackTexts(val hold: String = "", val marker: String = "")

@Serializable
data class SlackState(
    val config: SlackConfig = SlackConfig(),
    val mode: String = "off",
    val watched: List<String> = emptyList(),
    val scan: SlackCheck? = null,
    val replies: List<SlackAsk> = emptyList(),
    val texts: SlackTexts? = null
) {
    // A try: replies are written, and nobody gets one.
    val trying get() = config.enabled && config.autoSend && config.dryRun

    // Replies go out, or will from the first day.
    val replying get() = config.enabled && config.autoSend && !config.dryRun
}

fun parseSlack(body: String): SlackState = protocolJson.decodeFromString(SlackState.serializer(), body)

fun slackWhen(t: Long, now: Long): String = if (t >= dayStart(now)) clock(t) else dayLabel(t)

internal fun awayDay(d: String) = runCatching { dayLabel(atHour(LocalDate.parse(d), NOON)) }.getOrDefault(d)

private fun heldText(r: SlackAsk) = if (r.why == "urgent") "Left for you" else "Held"

private fun endBadge(item: Row) =
    if (item.status == "dismissed") "Skipped" to BadgeTone.Quiet else "Done" to BadgeTone.Done

// A held ask that was handled on its task shows how it ended.
fun askBadge(r: SlackAsk, items: List<Row>): Pair<String, BadgeTone> {
    val item = if (r.status == "held") items.firstOrNull { it.id == r.id && it.source == "slack" } else null
    if (item != null && item.status != "suggested" && item.status != "open") return endBadge(item)
    return when (r.status) {
        "held" -> heldText(r) to BadgeTone.Waiting
        "sent" -> "Sent" to BadgeTone.Done
        "error" -> "Not sent" to BadgeTone.Failed
        "dry" -> "Not sent" to BadgeTone.Quiet
        "skipped" -> "Skipped" to BadgeTone.Quiet
        else -> r.status to BadgeTone.Quiet
    }
}

fun askTask(r: SlackAsk, items: List<Row>): Row? = items.firstOrNull {
    !it.deleted && ((r.id.isNotEmpty() && it.id == r.id) || (r.url != null && it.sourceUrl == r.url))
}

const val STOP_WAITS = "The stop waits. Replies may still go out until Mordin answers."

// Reads the hub's settings and saves one key at a time; the hub keeps every key that is not sent. Nothing is saved
// before a tap, and a load that ran beside a save is dropped, since it may hold the value from before it.
// A stop is kept until Mordin has it.
class SlackReplies(
    private val remote: AssistantRemote,
    private val writes: Writes,
    private val stops: SlackStops,
    private val snack: (String, (() -> Unit)?) -> Unit = { _, _ -> }
) {
    var state by mutableStateOf<SlackState?>(null)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var saving by mutableStateOf(false)
        private set
    var waits by mutableStateOf(stops.waits())
        private set
    private var saves = 0

    suspend fun load() {
        waits = stops.waits()
        val at = saves
        val got = attempt { remote.autopilot(null).let { it to parseSlack(it) } }
        if (at != saves || saving) return
        got.onSuccess { (body, s) -> show(body, s) }.onFailure {
            error = loadErrorText(it.message ?: "Could not load")
            if (state == null) state = lastReplying()
        }
    }

    // Without an answer the page still opens when replies go out, to stop them.
    private fun lastReplying() =
        stops.last()?.let { runCatching { parseSlack(it) }.getOrNull() }?.takeIf { it.replying }

    fun setEnabled(on: Boolean) = set(ENABLED, on)
    fun setAutoSend(on: Boolean) = set(AUTO_SEND, on)

    // Replies for these days. Without real it is a try: Mordin writes what he would send, and nobody gets it.
    fun start(c: SlackConfig, real: Boolean) = write(
        if (real) "Mordin replies until ${awayDay(c.away.to)}" else "It is a try, nobody gets a reply"
    ) {
        remote.autopilot(startPatch(c, real))
    }

    fun leaveOut(id: String) = write { remote.leaveReply(id) }

    private fun set(key: String, on: Boolean) {
        when {
            saving -> Unit
            on && key in waits && writes.allowed() && stops.takeBack(key) -> waits = stops.waits()
            !on && state?.replying == true -> stop(key)
            else -> save(slackPatch(key, on))
        }
    }

    private fun stop(key: String) {
        saving = true
        writes.run("Could not save", {
            val result = stops.stop(key)
            if (result is ActionResult.Failed && !result.away) throw ApiError(result.text)
            waits = stops.waits()
            if (result == ActionResult.Sent) {
                state = state?.let { it.copy(config = it.config.off(key), mode = "assist") }
                snack("Nothing more will be sent") { set(key, true) }
            }
        }) { ok ->
            saves++
            saving = false
            if (ok && waits.isEmpty()) writes.run("Could not load", { load() })
        }
    }

    private fun save(patch: String) = write { remote.autopilot(patch) }

    private fun write(says: String? = null, call: suspend () -> String) {
        if (saving) return
        saving = true
        var saved: Pair<String, SlackState>? = null
        writes.run("Could not save", { saved = call().let { it to parseSlack(it) } }) {
            saves++
            saving = false
            saved?.let { (body, s) ->
                show(body, s)
                if (says != null) snack(says, null)
            }
        }
    }

    private fun show(body: String, s: SlackState) {
        state = s
        error = null
        stops.remember(body)
    }
}

// Every key is in it, as the hub keeps what is not sent.
internal fun startPatch(c: SlackConfig, real: Boolean) = buildJsonObject {
    put(ENABLED, true)
    put(AUTO_SEND, true)
    put("dry_run", !real)
    putJsonObject("away") {
        put("from", c.away.from)
        put("to", c.away.to)
        put("backup", c.away.backup)
        put("note", c.away.note)
    }
    putJsonArray("escalate") { c.escalate.forEach { add(it) } }
    put("dms", true)
    putJsonArray("channels") { c.channels.forEach { add(it) } }
}.toString()

// What stands over the page while replies are set, null when they are not. Stop is beside it.
fun awayLine(s: SlackState, waits: Set<String>, now: Long): String? {
    val c = shown(s.config, waits)
    return when {
        waits.isNotEmpty() -> STOP_WAITS
        !c.enabled || !c.autoSend || c.away.to.isEmpty() || c.away.to < ymd(now) -> null
        c.dryRun -> "It is a try, nobody gets a reply"
        c.away.from > ymd(now) -> "Mordin replies for you from ${awayDay(c.away.from)}"
        else -> "Mordin replies for you until ${awayDay(c.away.to)}"
    }
}

internal const val ENABLED = "enabled"
internal const val AUTO_SEND = "auto_send"

private fun SlackConfig.off(key: String) = if (key == ENABLED) copy(enabled = false) else copy(autoSend = false)

// The switches as you left them, with a stop that waits.
fun shown(c: SlackConfig, waits: Set<String>) = waits.fold(c, SlackConfig::off)
