package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.Dialog
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.serialization.json.add
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.pulls.keepPull
import no.pradhan.agentview.nativeapp.app.hub.pulls.mergePull
import no.pradhan.agentview.nativeapp.app.hub.send
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.chats.id
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.chat.composer.Reply
import no.pradhan.agentview.nativeapp.chat.composer.says
import no.pradhan.agentview.nativeapp.chat.waiting.shown
import no.pradhan.agentview.nativeapp.codex.wiki.Change
import no.pradhan.agentview.nativeapp.finance.markets.Line
import no.pradhan.agentview.nativeapp.finance.summary
import no.pradhan.agentview.nativeapp.sessions.row
import no.pradhan.agentview.nativeapp.ui.Big
import no.pradhan.agentview.nativeapp.ui.FootRow
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.workspace.CommentSheet

// Your review: a text, what it says, and the comments that go with it. The button at the foot sends it.
@Composable
internal fun ReviewPage(p: PullReading) = LazyColumn(Modifier.fillMaxSize()) {
    val r = p.review
    item {
        LargeTitle("Your review")
        HintLine(r.summary)
    }
    item { NewerNote(p) }
    r.failed?.let { item { NotSent(p, it) } }
    item {
        Column(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
            TextField(
                p.text,
                { p.text = it },
                placeholder = "What you think of it",
                enabled = !p.sending,
                minLines = 4,
                maxLines = 10,
            )
        }
    }
    if (!r.mine) item { Group { Says(p) } }
    if (r.comments.isNotEmpty()) item { GroupName("Goes with it", first = true) }
    items(r.comments, key = { it.id }) { MineRow(p, it, listed = true) }
}

// One of the three ways to send it.
@Composable
private fun Says(p: PullReading) = SAYS.forEach { (event, label, icon) ->
    val tint = when (event) {
        PullEvent.APPROVE -> palette.ok
        PullEvent.REQUEST_CHANGES -> palette.err
        PullEvent.COMMENT -> palette.fgMuted
    }
    ChoiceRow(
        label,
        checked = p.says == event,
        onClick = { p.says = event },
        leading = { TileworkIcon(icon, null, Tokens.icon, tint = tint) }
    )
}

private val SAYS = listOf(
    Triple(PullEvent.APPROVE, "Approve", "check"),
    Triple(PullEvent.REQUEST_CHANGES, "Ask for changes", "close"),
    Triple(PullEvent.COMMENT, "Only comment", "comment")
)

@Composable
private fun NotSent(p: PullReading, failed: PullFailed) {
    val link = openLink()
    val onGitHub = failed.why == "open"
    Banner(
        failed.text,
        Edge.padding(vertical = Tokens.sp4),
        status = Status.Err,
        // Newer commits come first.
        action = if (onGitHub) "Open on GitHub" else "Retry".takeIf { p.newer == null },
        onAction = { if (onGitHub) link(p.shown?.d?.url.orEmpty()) else p.send(failed.event) }
    )
}

@Composable
internal fun ReviewFoot(p: PullReading) = FootRow {
    val r = p.review
    val event = if (r.mine) PullEvent.COMMENT else p.says
    val free = p.newer == null && !p.sending && p.open
    val written = p.text.isNotBlank() || r.comments.isNotEmpty()
    val on = free && (event == PullEvent.APPROVE || written)
    val label = when (event) {
        PullEvent.APPROVE -> "Approve"
        PullEvent.REQUEST_CHANGES -> "Ask for changes"
        PullEvent.COMMENT -> "Send the comment"
    }
    // After a try that failed the button is Retry.
    Big(label, { if (event == PullEvent.APPROVE) p.approve() else p.send(event) }, main = r.failed == null, on = on)
}

// The question before an approval of what you did not read, and the field of a comment.
@Composable
internal fun PullQuestions(p: PullReading) {
    val ask = p.review.approve
    val about = p.asks
    if (about != null && ask != null) {
        val close = { p.asks = null }
        Dialog(ask.title, close, detail = ask.text, actions = {
            Button("Approve", {
                close()
                p.send(PullEvent.APPROVE, about)
            })
            Button("Cancel", close, variant = ButtonVariant.Filled)
        })
    }
    p.writing?.let { on ->
        val (title, quote, add) = when (on) {
            is WriteOn.Line -> Triple(placeText(on.path, on.row.no), on.row.line.text.trim(), "Add comment")
            is WriteOn.Reply -> Triple("Reply", "", "Send")
            is WriteOn.Change -> Triple(on.comment.where, on.comment.quote.trim(), "Save")
        }
        CommentSheet(
            title,
            quote,
            { if (on is WriteOn.Reply) p.reply(on, it) else p.add(on, it) },
            { p.writing = null },
            initial = p.typed(on),
            sendLabel = add,
            onText = { p.type(on, it) }
        )
    }
}

// What stands in the way and how it is merged. Only the commit that showed when it opened is merged.
@Composable
internal fun MergeQuestion(hub: Hub, p: PullReading, onMerge: (ActedPull) -> Unit, onDismiss: () -> Unit) {
    val sha = remember { p.sha }
    val asks = p.review.merge ?: return
    val way = wayOf(asks.way)
    val merge = {
        onDismiss()
        p.refused = null
        hub.mergePull(p.number, mergeBody(way.id, sha)) { got ->
            got.onSuccess(onMerge).onFailure {
                p.refused = it.message ?: "Could not merge it"
                // There may be commits you have not read.
                p.reload()
            }
        }
    }
    val base = p.shown?.d?.base.orEmpty().ifEmpty { "the main branch" }
    val stops = asks.stops || p.step != "ready"
    val title = if (stops) "Merge without waiting?" else "Merge into $base?"
    Dialog(title, onDismiss, detail = "${asks.text} ${way.label}.", actions = {
        if (stops) {
            Button("Merge anyway", merge)
            Button("Cancel", onDismiss, variant = ButtonVariant.Filled)
        } else {
            Button("Cancel", onDismiss)
            Button("Merge", merge, variant = ButtonVariant.Filled)
        }
    })
}

// How the project is merged, which is kept for the next time.
@Composable
internal fun WaySheet(hub: Hub, p: PullReading, onDismiss: () -> Unit) {
    val now = wayOf(p.review.merge?.way)
    Sheet(onDismiss, "How to merge", padded = false, full = false) {
        MERGE_WAYS.forEach { way ->
            ChoiceRow(way.label, checked = way.id == now.id, onClick = {
                onDismiss()
                hub.keepPull(p.number, "way", wayBody(way.id)) { p.reload() }
            })
        }
    }
}
