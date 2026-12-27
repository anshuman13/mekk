package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.anshuman13.tilework.plural
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.encodeToString
import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.DAY_MS
import no.pradhan.agentview.nativeapp.codex.NOT_MINE
import no.pradhan.agentview.nativeapp.codex.ReplyEdit
import no.pradhan.agentview.nativeapp.codex.ReplyOps
import no.pradhan.agentview.nativeapp.codex.ReplyPlace
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.hourWord
import no.pradhan.agentview.nativeapp.codex.overview.isCalendar
import no.pradhan.agentview.nativeapp.codex.overview.needTitle
import no.pradhan.agentview.nativeapp.codex.overview.shortPerson
import no.pradhan.agentview.nativeapp.codex.replyPlace
import no.pradhan.agentview.nativeapp.codex.tasks.OldAnswer
import no.pradhan.agentview.nativeapp.codex.tasks.answerSaid
import no.pradhan.agentview.nativeapp.codex.tasks.notSaved
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.thread.Opens
import no.pradhan.agentview.nativeapp.codex.weekday
import no.pradhan.agentview.nativeapp.net.KeyValue
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.decodeOrKeep
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.sessions.RowAsk
import no.pradhan.agentview.nativeapp.sessions.rowAsk

// Where a card, or a line under it, leads.
interface CardOpens {
    fun open(to: Opens)

    // mac is the address of another Mac it is on, run the build whose page shows.
    fun chat(id: String, mac: String? = null, run: String = "")
    fun page(route: String)
    fun retry()
}

// What the buttons of a card do. Only Send posts a reply, and only AskFirst a question.
class CardDoes(
    val log: CardLog,
    val opens: CardOpens,
    val tasks: TaskActions,
    private val replies: ReplyOps,
    private val answer: (RowAsk, Boolean) -> Unit,
    val pick: (LiveChat, String) -> Unit,
    private val answerOther: (OtherChat, CardButton) -> Unit,
    private val now: () -> Long = System::currentTimeMillis
) {
    // reply is the draft of an ask's card, picked the actions ticked on a meeting's.
    internal fun press(press: Press, card: Card, reply: ReplyEdit? = null, picked: Set<String>? = null) = when (card) {
        is Card.Full, is Card.Broken -> Unit
        is Card.After -> onAfter(press, card, picked)
        is Card.Same -> openCard(card)
        is Card.Unsure -> if (press == Press.Done) tasks.done(card.row) else tasks.notDone(card.row)
        is Card.Old -> onOld(press, card.row)
        is Card.OfBrief -> onBrief(press, card)
        is Card.Waits -> onNeed(press, card.need, reply)
    }

    private fun onOld(press: Press, row: Row) = when (press) {
        Press.Drop -> answerOld(row, OldAnswer.Drop)
        Press.DoToday -> answerOld(row, OldAnswer.Today)
        else -> Unit
    }

    fun answerOld(row: Row, answer: OldAnswer) {
        val failed = tasks.answerOld(listOf(row), answer) { answerSaid(answer, it, now()) }
        if (failed.isNotEmpty()) tasks.say(notSaved(listOf(taskTitle(row))))
    }

    // Gives a task of the brief the free time that was found for it.
    fun keep(row: Row, slot: Pair<Long, Long>) {
        val said = "${clock(slot.first)} to ${clock(slot.second)} is kept for ${taskTitle(row)}"
        tasks.change(row, mapOf("at" to slot.first, "rolls" to null, "rolled_from" to null), said)
    }

    private fun onNeed(press: Press, n: Need.Home, reply: ReplyEdit?) = when (n) {
        is Need.Chat -> onChat(press, n)
        is Need.Ask -> onAsk(press, n.row, reply)
        is Need.Confirm -> onTask(press, n.row)
    }

    // Takes the card away until then. A task is put off on every device, the rest only here.
    fun putOff(card: Card, until: Long) {
        val day = when (val days = daysFrom(until, now())) {
            0L -> ""
            1L -> "tomorrow "
            else -> if (days < DAYS_PER_WEEK) "${weekday(until)} " else "${dayIn(until, now())} "
        }
        val by = neededBy(card)?.takeIf { it > until && daysFrom(it, now()) == 0L }
        val before = by?.let { ", before ${hourWord(it)}" }.orEmpty()
        val said = "${awayName(card)} comes back ${day}at ${clock(until)}$before"
        if (card is Card.Same) return putOffAll(card.rows.all, until, said)
        rowOf(card)?.let { return tasks.change(it, mapOf("snoozed_until" to until), said) }
        log.putOff(card.key, until, now())
        tasks.undoable(said) { log.back(card.key) }
    }

    private fun putOffAll(rows: List<Row>, until: Long, said: String) {
        val put = rows.filter { tasks.edit(it, mapOf("snoozed_until" to until)) }
        if (put.isEmpty()) return
        tasks.undoable(said) { put.forEach { tasks.edit(it, mapOf("snoozed_until" to it.snoozedUntil)) } }
    }

    // Where more of it is, null when all of it is here.
    fun openCard(card: Card) = when (card) {
        is Card.Full, is Card.Broken -> Unit
        is Card.Same -> opens.page(card.key)
        is Card.After -> opens.open(Opens.Meeting(card.row))
        is Card.Unsure -> opens.open(Opens.Task(card.row))
        is Card.Old -> opens.open(Opens.Task(card.row))
        is Card.OfBrief -> openChatOf(card)
        is Card.Waits -> openNeed(card.need)
    }

    private fun openNeed(n: Need.Home) = when (n) {
        is Need.Chat -> opens.chat(n.chat.id)
        is Need.Ask -> opens.open(Opens.Task(n.row))
        is Need.Confirm -> opens.open(Opens.Task(n.row))
    }

    private fun onBrief(press: Press, card: Card.OfBrief) {
        val chat = (card as? Card.Other)?.chat
        val button = chat?.presses(readOnly = false)?.get(press)
        if (button == null || button.open) openCard(card) else answerOther(chat, button)
    }

    private fun openChatOf(card: Card.OfBrief) = when (card) {
        is Card.Other -> opens.chat(card.chat.chat, card.chat.from)
        is Card.Failed -> openEnded(card, card.end)
        is Card.Built -> openEnded(card, card.end)
    }

    // You have seen it, so its card does not come back.
    private fun openEnded(card: Card, end: Ending) {
        log.putOff(card.key, now() + DAY_MS, now())
        opens.chat(end.chat, end.from, end.run)
    }

    // You are done with a meeting: the ticked actions become tasks, the others are not yours, and it stays away.
    private fun onAfter(press: Press, card: Card.After, picked: Set<String>?) {
        val mine = card.toAdd.filter { press == Press.AddThese && it.key in picked.orEmpty() }
        val said = when {
            mine.isNotEmpty() -> "Added ${plural(mine.size, "task")}"
            card.toAdd.isEmpty() -> "Read"
            else -> "Your tasks are up to date"
        }
        val saved = tasks.settle(mine, card.toAdd - mine.toSet(), said) { log.unsay(card.row.key) }
        if (saved) log.say(card.row.key, now())
    }

    private fun onChat(press: Press, n: Need.Chat) {
        val ask = n.chat.rowAsk(readOnly = false)
        if (ask != null && press in listOfNotNull(Press.Deny, Press.Allow.takeIf { ask.allow })) {
            answer(ask, press == Press.Allow)
        } else {
            opens.chat(n.chat.id)
        }
    }

    private fun onAsk(press: Press, row: Row, reply: ReplyEdit?) {
        when (press) {
            Press.Send -> reply?.send(replies, row)
            Press.AskFirst -> reply?.ask(replies, row)
            Press.Retry -> reply?.again(replies, row)
            Press.Edit -> reply?.edit(reply.text(row))
            Press.Cancel -> reply?.cancel(row.draft)
            Press.Write -> write(row, reply)
            Press.Done -> tasks.done(row)
            else -> onTask(press, row)
        }
    }

    // The hub posts to a Slack thread; a mail is answered in its own app.
    private fun write(row: Row, reply: ReplyEdit?) {
        if (replyPlace(row) == ReplyPlace.Here) {
            reply?.edit("")
        } else {
            safeHref(row.sourceUrl)?.let { opens.open(Opens.Link(it)) }
        }
    }

    private fun onTask(press: Press, row: Row) {
        when (press) {
            Press.NotMine -> tasks.dismiss(row, NOT_MINE)
            Press.Add -> tasks.accept(row)
            else -> opens.open(Opens.Task(row))
        }
    }
}

// The ask or the task a card is about.
internal fun rowOf(card: Card): Row? = when (card) {
    is Card.Old -> card.row
    is Card.Unsure -> card.row
    is Card.Waits -> when (val n = card.need) {
        is Need.Chat -> null
        is Need.Ask -> n.row
        is Need.Confirm -> n.row
    }
    else -> null
}

private fun awayName(card: Card): String = when (card) {
    is Card.Same -> card.rows.group.same.name
    is Card.After -> meetingTitle(card.row)
    is Card.OfBrief -> chatOf(card)
    is Card.Broken -> if (isCalendar(card.row.id)) "The calendar" else card.row.text.substringBefore(": ")
    is Card.Full -> "It"
    is Card.Old, is Card.Unsure -> rowOf(card)?.let(::taskTitle).orEmpty()
    is Card.Waits -> when (val n = card.need) {
        is Need.Chat -> chatName(n.chat)
        is Need.Ask -> shortPerson(n.row)
        is Need.Confirm -> needTitle(n)
    }
}

private fun chatOf(card: Card.OfBrief) = when (card) {
    is Card.Other -> card.chat.title
    is Card.Failed -> card.end.title
    is Card.Built -> card.end.title
}

private const val MAX_KEPT = 50

// What was put off on this phone and the meetings you are done with, kept over a restart of the app.
class CardLog(private val kv: KeyValue) {
    private val serializer = MapSerializer(String.serializer(), Long.serializer())

    // What was put off on this phone, by card, and until when.
    var away by mutableStateOf(kv.decodeOrKeep("thread.away", serializer, emptyMap()))
        private set

    // The meetings that are over and that you are done with.
    private var over by mutableStateOf(kv.decodeOrKeep("thread.said", serializer, emptyMap()))
    val said get() = over.keys

    fun putOff(key: String, until: Long, now: Long) = saveAway(away.filterValues { it > now } + (key to until))

    fun back(key: String) = saveAway(away - key)

    private fun saveAway(next: Map<String, Long>) {
        away = next
        kv.put("thread.away", protocolJson.encodeToString(serializer, next))
    }

    fun say(meeting: String, now: Long) {
        val kept = (over - meeting + (meeting to now)).entries.toList().takeLast(MAX_KEPT)
        saveOver(kept.associate { it.key to it.value })
    }

    fun unsay(meeting: String) = saveOver(over - meeting)

    private fun saveOver(next: Map<String, Long>) {
        over = next
        kv.put("thread.said", protocolJson.encodeToString(serializer, next))
    }
}
