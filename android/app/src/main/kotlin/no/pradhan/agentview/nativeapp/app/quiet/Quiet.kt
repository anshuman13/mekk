package no.pradhan.agentview.nativeapp.app.quiet

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.NoticeKind
import java.time.Instant
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

private const val DEFAULT_FROM = 22
private const val DEFAULT_TO = 7
private const val LAST_HOUR = 23
val HOURS = 0..LAST_HOUR

// Quiet nights: from `from` to `to` nothing rings or shows, on any device. One setting for all of them, and the newest
// `at` wins. shared/quiet.ts is the same for the Macs, and shared/fixtures/quiet-nights.json holds the cases of both.
@Serializable
data class Quiet(val on: Boolean, val from: Int, val to: Int, val ring: Boolean, val at: Long) {
    val valid get() = from in HOURS && to in HOURS && from != to && at >= 0
}

val DEFAULT_QUIET = Quiet(on = true, from = DEFAULT_FROM, to = DEFAULT_TO, ring = false, at = 0)

// Older versions had two choices, "22:00-07:00" and "20:00-08:00", or none. It wins over hours nobody chose.
fun oldQuiet(window: String): Quiet {
    val hours = window.split("-").mapNotNull { it.substringBefore(":").toIntOrNull() }
    val old = DEFAULT_QUIET.copy(at = 1)
    return if (hours.size == 2) old.copy(from = hours[0], to = hours[1]) else old.copy(on = false)
}

data class Night(val from: Long, val to: Long)

private fun ZonedDateTime.atHour(hour: Int) = with(LocalTime.of(hour, 0))
private fun ZonedDateTime.millis() = toInstant().toEpochMilli()
private fun at(now: Long, zone: ZoneId) = Instant.ofEpochMilli(now).atZone(zone)

private fun begun(q: Quiet, now: Long, zone: ZoneId): ZonedDateTime {
    val today = at(now, zone).atHour(q.from)
    return if (today.millis() > now) today.minusDays(1).atHour(q.from) else today
}

// The last night that has begun, also when it goes on. Null when the nights are off.
fun lastNight(q: Quiet, now: Long, zone: ZoneId = ZoneId.systemDefault()): Night? {
    if (!q.on || q.from == q.to) return null
    val begin = begun(q, now, zone)
    val end = if (q.to < q.from) begin.plusDays(1) else begin
    return Night(begin.millis(), end.atHour(q.to).millis())
}

fun atNight(q: Quiet, now: Long, zone: ZoneId = ZoneId.systemDefault()) =
    lastNight(q, now, zone)?.let { now < it.to } == true

// When the next night begins, or this one ends.
fun nextTurn(q: Quiet, now: Long, zone: ZoneId = ZoneId.systemDefault()): Long? {
    val night = lastNight(q, now, zone) ?: return null
    return if (now < night.to) night.to else begun(q, now, zone).plusDays(1).atHour(q.from).millis()
}

// Whether a chat that waits for you may show now.
fun waitsShow(q: Quiet, now: Long) = q.ring || !atNight(q, now)

// Whether a notification may show now. What ended in the night is in the message of the morning, also when its push
// comes late.
fun noticeShows(n: Notice, q: Quiet, now: Long): Boolean {
    val rings = q.ring && n.chatId.isNotEmpty() && n.kind != NoticeKind.Finished
    val night = lastNight(q, now)
    return rings || night == null || (now >= night.to && (n.mordin || n.at !in night.from until night.to))
}

fun hourText(hour: Int) = "%02d:00".format(java.util.Locale.ROOT, hour)
