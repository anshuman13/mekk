package no.pradhan.agentview.nativeapp.codex.today

import no.pradhan.agentview.nativeapp.app.asked
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.askPerson
import no.pradhan.agentview.nativeapp.codex.overview.askWords
import no.pradhan.agentview.nativeapp.codex.overview.focusOf
import no.pradhan.agentview.nativeapp.codex.overview.needTitle
import no.pradhan.agentview.nativeapp.codex.overview.shortPerson
import no.pradhan.agentview.nativeapp.codex.thread.Card
import no.pradhan.agentview.nativeapp.codex.thread.cardWords
import no.pradhan.agentview.nativeapp.codex.thread.chatName
import no.pradhan.agentview.nativeapp.codex.thread.sentenceOf
import no.pradhan.agentview.nativeapp.codex.thread.whereLine
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.Pending
import no.pradhan.agentview.nativeapp.net.asked
import no.pradhan.agentview.nativeapp.ops.pulls.PullIn
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.sessions.hasPlan
import no.pradhan.agentview.nativeapp.sessions.row
import no.pradhan.agentview.nativeapp.sessions.rowAge
import no.pradhan.agentview.nativeapp.ui.isoMillis

// What needs you, as rows of the page of today: the sessions that wait, the pull requests to merge, and what Mordin has
// a card for in his conversation.
sealed interface NeedLine {
    val key: String
    val title: String
    val line: String

    class Session(val chat: LiveChat, override val line: String) : NeedLine {
        override val key get() = "chat:${chat.id}"
        override val title get() = chatName(chat)
    }

    class Pull(val pull: PullIn, override val line: String) : NeedLine {
        override val key get() = "pull:${pull.at.folder}#${pull.pr.number}"
        override val title get() = pull.pr.title
    }

    class Card(override val key: String, override val title: String, override val line: String) : NeedLine
}

private fun asks(c: LiveChat) = when {
    c.hasPlan -> "has a plan"
    c.asked is Pending.Question -> "asks a question"
    c.asked is Pending.Permission -> "asks for permission"
    else -> "waits for you"
}

// "bakery-till asks a question · 4m".
internal fun sessionLine(c: LiveChat, folder: String, now: Long) =
    NeedLine.Session(c, "$folder ${asks(c)} \u00b7 ${rowAge(c.lastActive, now)}")

internal fun pullLine(p: PullIn, now: Long) =
    NeedLine.Pull(p, "${folderName(p.at.folder)}, ready to merge \u00b7 ${rowAge(isoMillis(p.pr.updatedAt), now)}")

// What a person asks, and where.
private fun askLine(key: String, n: Need.Ask): NeedLine.Card {
    val (head, body) = askWords(shortPerson(n.row), askPerson(n.row), needTitle(n), n.row.text.orEmpty())
    return NeedLine.Card(key, focusOf(n.row)?.ask ?: body.ifEmpty { head }, whereLine(n.row))
}

// A card says it in its title, or in a sentence when that is all it has.
internal fun cardLine(c: Card, now: Long, titles: (String) -> String?): NeedLine.Card? {
    val words = cardWords(c, now, readOnly = false, titles)
    val said = sentenceOf(c, now, titles)
    val title = words?.title ?: said?.substringBefore(". ")?.trimEnd('.')
    val rest = words?.line?.ifEmpty { said } ?: said?.substringAfter(". ", "")
    val ask = (c as? Card.Waits)?.need as? Need.Ask
    return if (ask != null) askLine(c.key, ask) else title?.let { NeedLine.Card(c.key, it, rest.orEmpty()) }
}
