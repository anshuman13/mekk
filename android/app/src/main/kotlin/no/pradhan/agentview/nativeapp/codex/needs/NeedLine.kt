package no.pradhan.agentview.nativeapp.codex.needs

import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.ops.pulls.PullRequest
import no.pradhan.agentview.nativeapp.sessions.rowAge
import no.pradhan.agentview.nativeapp.ui.isoMillis

// One thing that needs you, as a row of Today.
sealed interface NeedLine {
    val key: String
    val title: String
    val line: String
    val icon: String

    class Pull(val pull: PullRequest, override val line: String) : NeedLine {
        override val key get() = "pull:${pull.dir}#${pull.number}"
        override val title get() = pull.title
        override val icon get() = "git-pull-request"
    }

    // It has a page of its own. fault is something that stopped working.
    class Card(
        override val key: String,
        override val title: String,
        override val line: String,
        override val icon: String,
        val fault: Boolean = false
    ) : NeedLine
}

internal fun pullLine(p: PullRequest, now: Long) =
    NeedLine.Pull(p, "${p.project}, ready to merge \u00b7 ${rowAge(isoMillis(p.updatedAt), now)}")

internal fun cardLine(c: Card, now: Long, names: NeedNames): NeedLine.Card {
    val text = textOf(c, now, names)
    val icon = if ((c as? Card.Waits)?.need is Need.Chat) "question" else text.icon
    return NeedLine.Card(
        c.key,
        if (c is Card.After) text.where else text.title,
        text.line,
        icon,
        fault = c is Card.Broken || c is Card.Failed
    )
}
