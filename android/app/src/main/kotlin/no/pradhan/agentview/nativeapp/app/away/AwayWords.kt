package no.pradhan.agentview.nativeapp.app.away

import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.daysFrom

// The words about a Mac that does not answer. The desktop has the same in shell/away.rs, and both run
// shared/fixtures/away-line.json. seen is when the Mac last sent anything, 0 when that is not known.

private fun dayAnd(seen: Long, now: Long, on: String = "") = when (daysFrom(seen, now)) {
    0L -> ""
    -1L -> "yesterday at "
    else -> "$on${dayIn(seen, now)} at "
} + clock(seen)

private fun asItWas(seen: Long, now: Long): String {
    if (seen == 0L) return ""
    val at = if (daysFrom(seen, now) == 0L) "at " else ""
    return " As it was $at${dayAnd(seen, now, "on ")}."
}

fun awayLine(mac: String, seen: Long, now: Long) = "$mac does not answer.${asItWas(seen, now)}"

fun noNetworkLine(seen: Long, now: Long) = "No network.${asItWas(seen, now)}"

// mac is null while the phone has no network.
fun answerLine(mac: String?) =
    if (mac == null) "You can answer when you are online again." else "You can answer when $mac is back."

fun goesLine(mac: String?) = if (mac == null) "Goes when you are online again" else "Goes when $mac is back"

// waiting: how many messages wait for the first Mac.
fun nowOnLine(mac: String, first: String, waiting: Int) = "Now on $mac" + when (waiting) {
    0 -> ""
    1 -> ". A message waits for $first."
    else -> ". $waiting messages wait for $first."
}

fun refusedLine(synced: Long, now: Long) = "Mordin could not sync.${asItWas(synced, now)}"

fun sinceLine(seen: Long, now: Long) = if (seen == 0L) "" else "Since ${dayAnd(seen, now)}"

fun notAnsweredLine(seen: Long, now: Long) =
    if (seen == 0L) "Does not answer" else "Has not answered since ${dayAnd(seen, now)}"
