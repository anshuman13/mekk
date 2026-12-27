package no.pradhan.agentview.nativeapp.codex.needs

import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.sentence
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.maybeDone
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.dayInLine
import no.pradhan.agentview.nativeapp.codex.overview.FullAccounts
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.askPerson
import no.pradhan.agentview.nativeapp.codex.overview.askPlace
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.overview.focusOf
import no.pradhan.agentview.nativeapp.codex.overview.isCalendar
import no.pradhan.agentview.nativeapp.codex.overview.joined
import no.pradhan.agentview.nativeapp.codex.overview.lastRead
import no.pradhan.agentview.nativeapp.codex.overview.originOf
import no.pradhan.agentview.nativeapp.codex.overview.shortPerson
import no.pradhan.agentview.nativeapp.codex.same.SameRows
import no.pradhan.agentview.nativeapp.codex.tasks.noteOf
import no.pradhan.agentview.nativeapp.codex.tasks.oldDate
import no.pradhan.agentview.nativeapp.codex.tasks.slidSince
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.thread.sameDay
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.Pending
import no.pradhan.agentview.nativeapp.net.asked
import no.pradhan.agentview.nativeapp.sessions.askText
import no.pradhan.agentview.nativeapp.sessions.hasPlan
import no.pradhan.agentview.nativeapp.sessions.rowAge
import no.pradhan.agentview.nativeapp.ui.agoShort

// The words of what needs you, with fixed wording and no model. The desktop has the same in hub/home/inbox/card.rs.

// where is what it is about, at the top of its page, with icon before it. by is the muted line under the title, why it
// matters now, and said what was written. line is what its row says under the title.
data class NeedText(
    val icon: String,
    val where: String,
    val title: String,
    val line: String,
    val by: String = "",
    val why: String = "",
    val said: String = ""
)

private const val READ_IT = "Read it before it starts."
internal const val READ_PLAN = "Read the plan"

fun chatName(c: LiveChat) = c.title.ifBlank { "A chat" }

private fun said(vararg parts: String?) = parts.filterNot { it.isNullOrBlank() }.joinToString(", ")

private fun aged(line: String, at: Long, now: Long) = joined(line, rowAge(at, now))

// "09:29", or "22 Dec 09:29" on another day.
internal fun stampOf(at: Long, now: Long) = if (sameDay(at, now)) clock(at) else "${dayIn(at, now)} ${clock(at)}"

private fun sayAt(at: Long, now: Long) = if (sameDay(at, now)) "Today at ${clock(at)}" else stampOf(at, now)

// folder gives the name of the folder a session works in, titles that of a meeting.
class NeedNames(val folder: (String) -> String, val titles: (String) -> String?)

fun textOf(card: Card, now: Long, names: NeedNames): NeedText = when (card) {
    is Card.Full -> NeedText(
        "clock",
        "Accounts",
        fullHead(card.full),
        "Slack, meetings and routines wait",
        said = "Slack, meetings and routines wait. They go on by themselves then."
    )
    is Card.Broken -> brokenText(card)
    is Card.After -> afterText(card, now)
    is Card.Unsure -> unsureText(card.row, now)
    is Card.Old -> oldText(card.row, now)
    is Card.Same -> sameText(card.rows, now)
    is Card.OfBrief -> otherText(card, now)
    is Card.Waits -> when (val n = card.need) {
        is Need.Chat -> chatText(n.chat, now, names.folder)
        is Need.Ask -> askText(n.row, n.drafted, now)
        is Need.Confirm -> foundText(n.row, now, names.titles)
    }
}

private fun fullHead(full: FullAccounts): String {
    val who = when (full.accounts) {
        1 -> "Your account is"
        2 -> "Both accounts are"
        else -> "All accounts are"
    }
    return "$who full until ${clock(full.until)}"
}

// "The work calendar does not sync: no answer" is what is wrong and why. A calendar says what it means for you.
private fun brokenText(card: Card.Broken): NeedText {
    val title = card.row.text.substringBefore(": ")
    val calendar = isCalendar(card.row.id)
    val said = if (calendar && card.checked != null) {
        "Meetings are as they were at ${clock(card.checked)}. New ones are missing until then."
    } else {
        card.row.text.substringAfter(": ", "").trim().replaceFirstChar(Char::uppercase)
    }
    val name = if (calendar) "Calendar" else title
    return NeedText(if (calendar) "calendar" else "plug", name, title, said, said = said)
}

private fun asksWhat(c: LiveChat) = when {
    c.hasPlan -> "has a plan"
    c.asked is Pending.Question -> "asks a question"
    c.asked is Pending.Permission -> "asks for permission"
    else -> "waits for you"
}

// What a permission wants to run is code, so it is not among the words.
private fun chatText(c: LiveChat, now: Long, folder: (String) -> String): NeedText {
    val name = folder(c.cwd)
    val said = if (c.hasPlan) READ_IT else c.askText()
    val line = aged("$name ${asksWhat(c)}", c.lastActive, now)
    return NeedText("folder", name, chatName(c), line, agoShort(c.lastActive, now, " ago"), said = said)
}

// "#shop", "Direct message", "Slack" or "Mail".
private fun placeOf(r: Row) = when (val place = askPlace(r)) {
    "DM" -> "Direct message"
    "" -> if (r.source == "slack") "Slack" else "Mail"
    else -> place
}

private fun appOf(r: Row) = if (r.source == "slack") "Slack" else "a mail"

private fun bodyOf(r: Row, title: String) =
    noteOf(r.text.orEmpty()).trim().takeIf { it != title && it != r.title?.trim() }.orEmpty()

private fun askText(r: Row, ready: Boolean, now: Long): NeedText {
    val focus = focusOf(r)?.takeIf { it.ask != null }
    val title = focus?.ask ?: taskTitle(r)
    val place = placeOf(r)
    val reply = if (ready) ", a reply is ready" else ""
    return NeedText(
        if (r.source == "slack") "comment" else "mail",
        "${askPerson(r)} in ${if (place.startsWith("#")) place else appOf(r)}",
        title,
        aged("${shortPerson(r)} asks in ${appOf(r)}$reply", r.madeAt, now),
        if (place.startsWith("#")) sayAt(r.madeAt, now) else said(place, stampOf(r.madeAt, now)),
        focus?.why?.let(::sentence).orEmpty(),
        bodyOf(r, title)
    )
}

private fun foundText(r: Row, now: Long, titles: (String) -> String?): NeedText {
    if (asked(r)) {
        val place = placeOf(r).takeIf { it.startsWith("#") } ?: appOf(r)
        return askText(r, false, now).copy(
            title = taskTitle(r),
            line = aged("${shortPerson(r)} asked in $place, is it yours?", r.madeAt, now),
            why = "",
            said = bodyOf(r, taskTitle(r))
        )
    }
    val from = originOf(r, titles).ifEmpty { "Mordin found it" }
    return NeedText(
        "checklist",
        from,
        taskTitle(r),
        aged("$from, is it yours?", r.madeAt, now),
        sayAt(r.madeAt, now),
        said = bodyOf(r, taskTitle(r))
    )
}

private fun afterText(card: Card.After, now: Long): NeedText {
    val m = card.row
    val n = card.toAdd.size
    val line = if (n == 0) "See what was decided" else "${plural(n, "task")} from the meeting"
    val title = if (n == 0) meetingTitle(m) else "Are these yours?"
    val by = m.startsAt?.let { "Meeting ${dayInLine(it, now)} at ${clock(it)}" }.orEmpty()
    return NeedText("calendar", meetingTitle(m), title, aged(line, m.endsAt ?: m.startsAt ?: now, now), by)
}

private fun oldText(r: Row, now: Long): NeedText {
    val first = oldDate(slidSince(r), now)
    val moved = "moved ${plural((r.rolls ?: 0).toInt(), "time")}"
    return NeedText(
        "checklist",
        "Tasks",
        taskTitle(r),
        "${moved.replaceFirstChar(Char::uppercase)}, first due $first",
        "First due $first, $moved",
        said = said(bodyOf(r, taskTitle(r))).let { if (it.isEmpty()) STILL else "$it\n\n$STILL" }
    )
}

private const val STILL = "Do you still want to do it?"

private fun unsureText(r: Row, now: Long): NeedText {
    val why = maybeDone(r.tags, r.text)?.reason?.ifEmpty { null }?.let(::sentence).orEmpty()
    return NeedText(
        "checklist",
        "Tasks",
        taskTitle(r),
        aged("Is this done?", r.madeAt, now),
        "Is this done?",
        said = why
    )
}

private fun sameText(rows: SameRows, now: Long) = NeedText(
    "comment",
    rows.group.same.name,
    rows.group.same.ask,
    aged("${rows.group.count} people ask the same", rows.at, now),
    rows.group.people,
    rows.why?.let(::sentence).orEmpty()
)

private fun otherText(card: Card.OfBrief, now: Long): NeedText = when (card) {
    is Card.Other -> card.chat.let { o ->
        val on = "On ${o.mac}"
        val ask = o.text.removePrefix("$on. ")
        NeedText("vm", o.mac, o.title, o.head, on, said = ask)
    }
    is Card.Failed -> card.end.let { e ->
        val why = e.line.trim().ifEmpty { null }?.let(::sentence)
        val at = "It stopped at ${clock(e.at)}."
        NeedText("error", "Session", e.title, aged("Failed", e.at, now), at, said = why.orEmpty())
    }
    is Card.Built -> card.end.let { e ->
        NeedText(
            "rocket",
            "Build",
            e.title,
            aged("It is built", e.at, now),
            "It ended at ${clock(e.at)}",
            said = e.line
        )
    }
}

// What fails of the calendar in the morning, for the brief.
fun notRead(broken: Card.Broken, now: Long): String {
    val (row, checked) = broken.row to broken.checked
    return if (isCalendar(row.id) && checked != null) {
        "${lastRead(row.id.substringAfterLast(':'), checked, now)} A meeting made since then is missing here."
    } else {
        sentence(row.text)
    }
}
