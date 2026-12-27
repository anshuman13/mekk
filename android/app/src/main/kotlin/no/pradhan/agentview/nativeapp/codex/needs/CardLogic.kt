package no.pradhan.agentview.nativeapp.codex.needs

import io.github.anshuman13.tilework.ButtonVariant
import no.pradhan.agentview.nativeapp.codex.AskFirst
import no.pradhan.agentview.nativeapp.codex.ReplyPlace
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.canMarkNotDone
import no.pradhan.agentview.nativeapp.codex.decides
import no.pradhan.agentview.nativeapp.codex.jobs.OpenChat
import no.pradhan.agentview.nativeapp.codex.overview.BriefLine
import no.pradhan.agentview.nativeapp.codex.overview.FULL
import no.pradhan.agentview.nativeapp.codex.overview.FullAccounts
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.NeedKind
import no.pradhan.agentview.nativeapp.codex.overview.Waiter
import no.pradhan.agentview.nativeapp.codex.overview.Waiting
import no.pradhan.agentview.nativeapp.codex.overview.briefToday
import no.pradhan.agentview.nativeapp.codex.overview.firstOf
import no.pradhan.agentview.nativeapp.codex.overview.focusOf
import no.pradhan.agentview.nativeapp.codex.overview.homeNeeds
import no.pradhan.agentview.nativeapp.codex.overview.laterTimes
import no.pradhan.agentview.nativeapp.codex.overview.taskKey
import no.pradhan.agentview.nativeapp.codex.replyPlace
import no.pradhan.agentview.nativeapp.codex.same.SameRows
import no.pradhan.agentview.nativeapp.codex.same.sameRows
import no.pradhan.agentview.nativeapp.codex.setup.SetupRow
import no.pradhan.agentview.nativeapp.codex.setup.button
import no.pradhan.agentview.nativeapp.codex.setup.fixLabel
import no.pradhan.agentview.nativeapp.codex.tasks.Shift
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.codex.tasks.oldTasks
import no.pradhan.agentview.nativeapp.codex.tasks.slidSince
import no.pradhan.agentview.nativeapp.codex.tasks.waitsForAnswer
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.sessions.hasPlan
import no.pradhan.agentview.nativeapp.sessions.rowAsk

// What needs you: which things there are, in what order, and the buttons of each. A new kind is one more Card here, its
// place in needsOf, and a branch in buttonsOf and textOf (NeedText.kt), which do not compile without it. A button of
// its own is a Press with a branch in CardDoes.press.

sealed interface Card {
    val key: String

    // Every account is at its limit.
    data class Full(val full: FullAccounts) : Card {
        override val key get() = FULL
    }

    // A part that needs a new sign-in or fails. checked is when it last worked.
    data class Broken(val row: SetupRow, val checked: Long? = null) : Card {
        override val key get() = "setup:${row.id}"
    }

    // A chat, an ask or a task to confirm.
    data class Waits(val need: Need.Home) : Card {
        override val key get() = need.key
    }

    // Several people who get one reply.
    data class Same(val rows: SameRows) : Card {
        override val key get() = rows.key
    }

    // A meeting whose summary is ready, with the actions for you. Those Mordin was sure of are tasks already.
    data class After(val row: Row, val actions: List<Row>) : Card {
        override val key get() = "after:${row.key}"
        val toAdd get() = actions.filter { it.status == "suggested" }
    }

    // About a chat, and only here because the brief has it (Elsewhere.kt).
    sealed interface OfBrief : Card

    // A chat that waits on another Mac.
    data class Other(val chat: OtherChat) : OfBrief {
        override val key get() = "chat:${chat.chat}"
    }

    data class Failed(val end: Ending) : OfBrief {
        override val key get() = "failed:${end.chat}"
    }

    data class Built(val end: Ending) : OfBrief {
        override val key get() = "built:${end.run}"
    }

    // A task that kept sliding from day to day.
    data class Old(val row: Row) : Card {
        override val key get() = taskKey(row.key)
    }

    // A task that may be done.
    data class Unsure(val row: Row) : Card {
        override val key get() = taskKey(row.key)
    }
}

// The synced rows the cards are made from. elsewhere is null until the Mac in use was asked.
data class CardRows(
    val chats: List<LiveChat>,
    val items: List<Row>,
    val meetings: List<Row>,
    val briefs: List<Row> = emptyList(),
    val elsewhere: Elsewhere? = Elsewhere()
)

// What stands beside the synced rows, and what was put off, by the key of its card.
class Around(
    val full: FullAccounts? = null,
    val broken: List<Card.Broken> = emptyList(),
    val away: Map<String, Long> = emptyMap()
)

private fun listedIn(card: Card.After) = card.toAdd.map { taskKey(it.key) }

private fun unsureOf(items: List<Row>, profile: String?, now: Long) = items.filter {
    !it.deleted && !waitsForAnswer(it) && canMarkNotDone(it) && matchesProfile(profile, it) &&
        (it.snoozedUntil ?: 0L) <= now
}

private fun kindOf(n: Need.Home) = when (n) {
    is Need.Chat -> NeedKind.Chat
    is Need.Ask -> if (n.drafted) NeedKind.Drafted else NeedKind.Ask
    is Need.Confirm -> NeedKind.Confirm
}

private fun waiterOf(n: Need.Home, same: List<SameRows>): Waiter {
    val row = (n as? Need.Ask)?.row ?: return Waiter(n.key, kindOf(n), n.at)
    val follows = same.firstOrNull { s -> s.more.any { it.key == row.key } }?.key
    return Waiter(n.key, kindOf(n), n.at, focusOf(row)?.by, follows)
}

// Each card with its place among what waits.
private fun waitersOf(
    needs: List<Need.Home>,
    after: List<Card.After>,
    unsure: List<Row>,
    same: List<SameRows>
): List<Pair<Card, Waiter>> {
    val listed = after.flatMap(::listedIn) + same.flatMap { s -> s.send.map { taskKey(it.key) } }
    val maybe = unsure.map(Card::Unsure).associateBy { it.key }
    // An ask it is unsure about keeps the place of the ask.
    val asked = needs.map { n -> (maybe[n.key] ?: Card.Waits(n)) to waiterOf(n, same) }
    val more = (maybe - needs.map { it.key }.toSet()).values
        .map { it to Waiter(it.key, NeedKind.Unsure, it.row.madeAt) }
    // The one that ended first is the first.
    val over = after.map { it to Waiter(it.key, NeedKind.After, -(it.row.endsAt ?: it.row.startsAt ?: 0L)) }
    val groups = same.map { Card.Same(it) to Waiter(it.key, NeedKind.Drafted, it.at, it.by) }
    return over + groups + (asked + more).filter { it.second.key !in listed }
}

// Everything that needs you, in its order. said: the meetings that are over and that you are done with.
fun needsOf(
    rows: CardRows,
    profile: String?,
    now: Long,
    around: Around = Around(),
    said: Set<String> = emptySet()
): List<Card> {
    val needs = homeNeeds(rows.chats, rows.items, profile, now)
    val up = needs.map { it.key }.toSet()
    // It comes up with the first of its requests.
    val same = sameRows(rows.items.filter { matchesProfile(profile, it) }, now).filter { s ->
        s.send.any { taskKey(it.key) in up }
    }
    val old = oldTasks(rows.items, profile).filter { (it.snoozedUntil ?: 0L) <= now }.map(Card::Old)
    val own = waitersOf(needs, afterCards(rows, profile, now, said), unsureOf(rows.items, profile, now), same) +
        old.map { it to Waiter(it.key, NeedKind.Old, -slidSince(it.row)) }
    val waits = byBrief(own, briefToday(rows.briefs, profile, now).orEmpty(), rows)
    val order = firstOf(
        Waiting(
            full = around.full != null,
            connections = around.broken.map { it.key },
            needs = waits.map { it.second },
            away = around.away
        ),
        now
    )
    val cards = (waits.map { it.first } + around.broken + listOfNotNull(around.full?.let(Card::Full)))
        .associateBy { it.key }
    return order.mapNotNull(cards::get)
}

private fun placed(waits: List<Pair<Card, Waiter>>, key: String, n: Int) =
    waits.map { (card, w) -> card to if (w.key == key) w.copy(brief = n) else w }

// The card of a line that nothing else makes one: a chat on another Mac and what ended.
private fun onlyHere(line: BriefLine, rows: CardRows): Pair<Card, Waiter>? {
    val card = rows.elsewhere?.card(line.key) ?: return null
    val kind = when (card) {
        is Card.Failed -> NeedKind.Failed
        is Card.Built -> NeedKind.Built
        else -> NeedKind.Chat
    }
    return card to Waiter(card.key, kind, 0L)
}

// Gives what the brief names its place there.
private fun byBrief(waits: List<Pair<Card, Waiter>>, lines: List<BriefLine>, rows: CardRows) =
    lines.fold(waits) { all, line ->
        val more = if (all.any { it.second.key == line.key }) null else onlyHere(line, rows)
        placed(all + listOfNotNull(more), line.key, line.n)
    }

enum class Press(val label: String) {
    // Its button says what mends it: "Sign in".
    Fix("Fix"),

    // The answers of a question on another Mac, which are what their buttons say.
    Pick("Answer"),
    Other("Other answer"),
    Edit("Change"),
    Cancel("Cancel"),
    Send("Send"),

    // Its button says who: "Ask Alan first".
    AskFirst("Ask first"),
    CopyIt("Copy it"),
    Retry("Send again"),
    Write("Write a reply"),
    OpenTask("Open task"),
    Deny("Deny"),
    Allow("Allow"),
    OpenChat("Open the session"),
    Look("Look at the first"),
    NotMine("Not mine"),
    Add("Add to my tasks"),
    AddThese("Add these"),
    NoneMine("None are mine"),
    Ok("OK"),
    NotDone("Not done"),
    Drop("Drop it"),
    AnotherDay("Another day"),
    DoToday("Do it today"),
    Done("Done")
}

// A reply that did not go out; a tap on its text writes it on.
val FAILED_BUTTONS = listOf(Press.CopyIt, Press.Retry)

// The buttons at the foot, from left to right; the last one is filled, so that is what you most likely want.
fun buttonsOf(card: Card, readOnly: Boolean, editing: Boolean = false, asks: Boolean = false): List<Press> =
    when (card) {
        is Card.Full, is Card.Same -> emptyList()
        is Card.Broken -> listOf(Press.Fix).filter { !readOnly && card.row.button != null }
        is Card.After -> if (card.toAdd.isEmpty()) listOf(Press.Ok) else listOf(Press.NoneMine, Press.AddThese)
        is Card.Unsure -> listOf(Press.NotDone, Press.Done)
        is Card.Old -> listOf(Press.DoToday)
        is Card.OfBrief -> pressesOf(card, readOnly).toList()
        is Card.Waits -> waitsButtons(card.need, readOnly, editing, asks)
    }

private fun waitsButtons(n: Need.Home, readOnly: Boolean, editing: Boolean, asks: Boolean) = when (n) {
    is Need.Chat -> chatButtons(n.chat, readOnly)
    is Need.Ask -> askButtons(n, editing, asks)
    is Need.Confirm -> listOf(Press.NotMine, Press.Add)
}

private fun chatButtons(c: LiveChat, readOnly: Boolean): List<Press> {
    val ask = c.rowAsk(readOnly)
    return when {
        c.pickOf(readOnly) != null -> listOf(Press.OpenChat, Press.Write)
        ask != null -> listOf(Press.Deny, if (ask.allow) Press.Allow else Press.OpenChat)
        else -> listOf(Press.OpenChat)
    }
}

// What the buttons say that name what they are about.
fun labelsOf(card: Card, first: AskFirst? = null): Map<Press, String> = buildMap {
    if (first != null) put(Press.AskFirst, first.label)
    ((card as? Card.Waits)?.need as? Need.Chat)?.chat?.let {
        put(Press.Write, "Write an answer")
        if (it.hasPlan) put(Press.OpenChat, READ_PLAN)
    }
    (card as? Card.Other)?.chat?.presses(readOnly = false)?.forEach { (press, b) -> put(press, b.label) }
    (card as? Card.Broken)?.row?.button?.let { put(Press.Fix, fixLabel(it)) }
}

// asks: somebody has to be asked before the reply is true. Change is then on the task.
private fun askButtons(n: Need.Ask, editing: Boolean, asks: Boolean): List<Press> = when {
    editing -> listOf(Press.Cancel, Press.Send)
    n.drafted && asks -> listOf(Press.AskFirst, Press.Send)
    // Its draft assumes what you would decide, so Send is not the button to press without reading.
    n.drafted && decides(n.row) -> listOf(Press.Send, Press.Edit)
    n.drafted -> listOf(Press.Edit, Press.Send)
    replyPlace(n.row) == ReplyPlace.None -> listOf(Press.OpenTask)
    else -> listOf(Press.Write)
}

// By when an answer is needed.
fun neededBy(card: Card): Long? = when (card) {
    is Card.Same -> card.rows.by
    is Card.Waits -> (card.need as? Need.Ask)?.row?.let(::focusOf)?.by
    else -> null
}

// Until when it can be put off, with next week when nobody waits for it by a time.
fun laterOf(card: Card, now: Long): List<Pair<String, Long>> {
    if (card is Card.Full) return emptyList()
    val by = neededBy(card)
    val week = Shift.NextWeek.at(now)?.takeIf { by == null }
    return laterTimes(now, by) + listOfNotNull(week?.let { "Next week" to it })
}

// The last is filled and the one before it outlined; a third is only its text.
fun variantOf(index: Int, count: Int) = when (count - index) {
    1 -> ButtonVariant.Filled
    2 -> ButtonVariant.Outlined
    else -> ButtonVariant.Plain
}
