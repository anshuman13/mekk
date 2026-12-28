package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.away.rememberAnswerWait
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.waiting.morningOpened
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.sentence
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.ReplyEdit
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.Sending
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.askPerson
import no.pradhan.agentview.nativeapp.codex.rememberReply
import no.pradhan.agentview.nativeapp.codex.same.TAKEN_CARE
import no.pradhan.agentview.nativeapp.codex.sendingLine
import no.pradhan.agentview.nativeapp.codex.setup.button
import no.pradhan.agentview.nativeapp.codex.setup.rememberFix
import no.pradhan.agentview.nativeapp.codex.tasks.sourceLink
import no.pradhan.agentview.nativeapp.codex.thread.sameDay
import no.pradhan.agentview.nativeapp.codex.toAsk
import no.pradhan.agentview.nativeapp.codex.togglePick
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.SaysLine
import no.pradhan.agentview.nativeapp.ui.WhereHeader

const val NEED_ROUTE = "need:"

// What every part of the page needs.
private class NeedDoes(
    val hub: Hub,
    val now: Long,
    val does: CardDoes,
    val links: NeedLinks,
    val here: Here,
    val next: () -> Unit
)

internal class NeedLinks(val back: () -> Unit, val need: (String) -> Unit, val task: (Row) -> Unit)

// One thing that needs you on its own page. After an answer it says what happened, with Undo and the way to the next.
@Composable
internal fun NeedPage(
    hub: Hub,
    st: CodexState,
    key: String,
    profile: String?,
    now: Long,
    does: CardDoes,
    links: NeedLinks
) = Column(Modifier.fillMaxSize()) {
    val cards = cardsNow(hub, st, profile, now, does.log)
    // The order at the start, so the next one is the one after this also once this is gone.
    val order = rememberSaveable(key) { ArrayList(cards.map { it.key }) }
    val next = {
        val open = cards.map { it.key }.filter { it != key }
        val after = order.drop(order.indexOf(key) + 1) + open
        val to = after.firstOrNull { it in open }
        if (to == null) links.back() else links.need(to)
    }
    val n = NeedDoes(hub, now, does, links, rememberHere(hub, key), next)
    if (key == BRIEF) return@Column BriefPage(n, st, cards, profile)
    val fresh = cards.firstOrNull { it.key == key }
    var kept by remember(key) { mutableStateOf(fresh) }
    SideEffect { if (fresh != null) kept = fresh }
    val card = fresh ?: kept
    if (card == null) {
        WhereHeader("home", "Today", links.back)
        EmptyState("This is done already", small = false)
        return@Column
    }
    CardPage(n, card, over = fresh == null)
}

// What happened on this page since it was opened.
internal class Here(private val last: LastDone, private val since: Long) {
    val line get() = last.line?.takeIf { it.at >= since }

    fun undo() = last.takeBack()
}

@Composable
private fun rememberHere(hub: Hub, key: String): Here {
    val last = hub.replies.last
    DisposableEffect(hub) {
        last.open = true
        onDispose { last.open = false }
    }
    val since = rememberSaveable(key) { System.currentTimeMillis() }
    return remember(last, since) { Here(last, since) }
}

@Composable
private fun ColumnScope.CardPage(n: NeedDoes, card: Card, over: Boolean) {
    val text = textOf(card, n.now, rememberNames(n.hub))
    val ask = (card as? Card.Waits)?.need as? Need.Ask
    val reply = ask?.let { rememberReply(n.hub, it.row) }
    val sending = reply?.sending
    val done = over || sending != null
    // The actions of a meeting that are not ticked.
    var left by rememberSaveable(card.key) { mutableStateOf(emptySet<String>()) }
    val acts = !done && reply?.busy != true
    WhereHeader(text.icon, text.where, n.links.back, if (acts) ({ HeadActions(card, n) }) else null)
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp16)) {
        NeedWords(text)
        if (ask != null && reply != null) ReplyPart(n.hub, ask.row, reply)
        if (!done) NeedBody(n.hub, card, n.does, left) { left = togglePick(left, it) }
        SaysDone(n.here.line, sending, ask?.row, over)
    }
    FootButtons(n.hub.shell.snackFloor) {
        if (done) {
            DoneButtons(n, reply?.takeIf { sending is Sending.Waits })
        } else {
            NeedButtons(n, card, reply, (card as? Card.After)?.toAdd.orEmpty().map { it.key }.toSet() - left)
        }
    }
}

@Composable
private fun NeedWords(text: NeedText) {
    LargeTitle(text.title, lines = Int.MAX_VALUE)
    if (text.by.isNotEmpty()) PageLine(text.by)
    listOf(text.why, text.said).filter { it.isNotEmpty() }.forEach { SaidText(it) }
}

// Taken care of without a reply, and Later with the time it comes back.
@Composable
private fun HeadActions(card: Card, n: NeedDoes) {
    if ((card as? Card.Waits)?.need is Need.Ask) {
        RoundAction("check", TAKEN_CARE, { n.does.press(Press.Done, card) })
    }
    val times = laterOf(card, n.now)
    if (times.isEmpty()) return
    Box {
        var open by remember { mutableStateOf(false) }
        RoundAction("clock", "Later", { open = true })
        Menu(open, { open = false }, round = true) {
            times.forEach { (label, at) ->
                val time = if (daysFrom(at, n.now) > 1) dayIn(at, n.now) else clock(at)
                MenuItem("$label, $time", if (sameDay(at, n.now)) "clock" else "calendar", {
                    open = false
                    n.does.putOff(card, at)
                })
            }
        }
    }
}

@Composable
private fun SaysDone(line: DoneLine?, sending: Sending?, row: Row?, over: Boolean) {
    when {
        sending != null && row != null -> {
            val sent = sending is Sending.Sent
            SaysLine(if (sent) sentWords(row) else sendingLine(sending), if (sent) "check" else "clock")
        }
        // Its own card says why its reply did not go out.
        line != null && (over || line.wrong && line.about != row?.key) -> SaysLine(
            sentence(line.text).trimEnd('.'),
            wrong = line.wrong
        )
        over -> SaysLine("This is done already")
    }
}

private fun sentWords(row: Row) = "Sent to ${askPerson(row)} in ${sourceLink(row).label}"

@Composable
private fun DoneButtons(n: NeedDoes, waits: ReplyEdit?) {
    val line = n.here.line
    when {
        waits != null -> FootButton("Undo", waits::undo)
        line?.undo != null && line.undoable() -> FootButton("Undo", n.here::undo)
    }
    FootButton("Next", n.next, filled = true)
}

@Composable
private fun NeedButtons(n: NeedDoes, card: Card, reply: ReplyEdit?, picked: Set<String>) {
    if (card is Card.Broken) return FixButton(n.hub, card)
    val row = ((card as? Card.Waits)?.need as? Need.Ask)?.row
    val chat = ((card as? Card.Waits)?.need as? Need.Chat)?.chat
    val first = row?.let { reply?.toAsk(it) }
    val failed = reply?.failed != null && !reply.editing
    val all = if (failed) FAILED_BUTTONS else buttonsOf(card, n.hub.readOnly, reply?.editing == true, first != null)
    val copy = rememberCopyText()
    var answers by remember { mutableStateOf(false) }
    FootPresses(n.hub, card, all, labelsOf(card, first), { canPress(it, reply, picked) }) { p ->
        when {
            p == Press.CopyIt && row != null -> copy(reply?.toCopy(row).orEmpty(), "Reply")
            p == Press.Write && chat != null -> answers = true
            else -> n.does.press(p, card, reply, picked)
        }
    }
    if (answers && chat != null) {
        TextDialog("Your answer", "", "Send", { text ->
            answers = false
            if (text.isNotBlank()) n.does.pick(chat, text.trim())
        }, { answers = false })
    }
}

// The next page comes up under the finger that pressed the last button, so they rest first.
@Composable
private fun FootPresses(
    hub: Hub,
    card: Card,
    all: List<Press>,
    labels: Map<Press, String>,
    can: (Press) -> Boolean,
    onPress: (Press) -> Unit
) {
    val away = answerWaitOf(hub, card, all) != null
    Rest(card.key) {
        all.forEach { p ->
            val on = can(p) && !(away && p in ANSWERS)
            FootButton(labels[p] ?: p.label, { onPress(p) }, filled = p == all.last(), enabled = on)
        }
    }
}

// What mends a part that broke.
@Composable
private fun FixButton(hub: Hub, card: Card.Broken) {
    val fix = card.row.button?.takeIf { !hub.readOnly }?.let { rememberFix(hub, card.row, it) } ?: return
    val works = hub.setup.busy == card.row.id
    val label = labelsOf(card)[Press.Fix] ?: Press.Fix.label
    FootButton(if (works) "Working" else label, fix, filled = true, enabled = !works)
}

private fun canPress(p: Press, reply: ReplyEdit?, picked: Set<String>) = when {
    p == Press.AddThese -> picked.isNotEmpty()
    reply == null -> true
    else -> !reply.busy && !(p == Press.Send && reply.blank)
}

// What goes to a Mac at once, so it is off while that is away.
private val ANSWERS =
    setOf(Press.Deny, Press.Allow, Press.Pick, Press.Other, Press.Write, Press.Send, Press.AskFirst, Press.Retry)

@Composable
internal fun answerWaitOf(hub: Hub, card: Card, buttons: List<Press>): String? =
    rememberAnswerWait(hub, mordins = rowOf(card) != null)
        .takeIf { (card is Card.Waits || card is Card.Other) && buttons.any(ANSWERS::contains) }

@Composable
private fun ColumnScope.BriefPage(n: NeedDoes, st: CodexState, cards: List<Card>, profile: String?) {
    val log = n.does.log
    val started = (log.away[BRIEF] ?: 0L) > n.now
    WhereHeader("home", "Mordin", n.links.back)
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp16)) {
        BriefBody(n.hub, st, cards, profile, n.now, BriefDoes(n.links.task, n.links.need, n.does::keep))
        if (started) SaysLine("Have a good day")
    }
    FootButtons(n.hub.shell.snackFloor) {
        if (started) {
            FootButton("Undo", { log.back(BRIEF) })
            FootButton("Next", n.next, filled = true)
        } else {
            FootButton("Start the day", {
                log.putOff(BRIEF, dayEnd(n.now), n.now)
                n.hub.morningOpened()
            }, filled = true)
        }
    }
}
