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
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.Dialog
import io.github.anshuman13.tilework.FieldLabel
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.keepPull
import no.pradhan.agentview.nativeapp.app.hub.mergePull
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.workspace.CommentSheet

// Your review: a text, the comments that wait and, at the foot, the three ways to send it.
@Composable
internal fun ReviewPage(p: PullReading) = LazyColumn(Modifier.fillMaxSize()) {
    val r = p.review
    item { PageTitle("Your review", r.summary) }
    item { NewerNote(p, button = true) }
    r.failed?.let { item { NotSent(p, it) } }
    item {
        Column(Edge.padding(vertical = Tokens.sp4)) {
            FieldLabel("What you think of it")
            TextField(
                p.text,
                { p.text = it },
                enabled = !p.sending,
                minLines = 2,
                maxLines = 8,
            )
        }
    }
    items(r.comments, key = { it.id }) { MinePanel(p, it, "${it.where}. ${it.note}") }
}

@Composable
private fun NotSent(p: PullReading, failed: PullFailed) {
    val link = openLink()
    val onGitHub = failed.why == "open"
    Banner(
        failed.text,
        Edge.padding(vertical = Tokens.sp4),
        status = Status.Err,
        // Newer commits come first.
        action = if (onGitHub) "Open on GitHub" else "Retry".takeIf { p.review.newer == null },
        onAction = { if (onGitHub) link(p.shown?.d?.url.orEmpty()) else p.send(failed.event) }
    )
}

@Composable
internal fun ReviewFoot(p: PullReading) = Column {
    val r = p.review
    val on = r.newer == null && !p.sending && p.open
    val says = on && (p.text.isNotBlank() || r.comments.isNotEmpty())
    if (!r.mine) {
        // After a try that failed the button is Retry.
        val variant = if (r.failed == null) ButtonVariant.Filled else ButtonVariant.Outlined
        val wide = Edge.padding(top = Tokens.sp4)
        Button("Approve", p::approve, wide, variant, ButtonSize.Lg, enabled = on, fill = true)
    }
    FootRow {
        val each = Modifier.weight(1f)
        if (!r.mine) SendButton(p, "Ask for changes", PullEvent.REQUEST_CHANGES, says, each)
        SendButton(p, "Only comment", PullEvent.COMMENT, says, each, main = r.mine)
    }
}

@Composable
private fun SendButton(
    p: PullReading,
    label: String,
    event: PullEvent,
    on: Boolean,
    modifier: Modifier = Modifier,
    main: Boolean = false
) {
    val variant = if (main) ButtonVariant.Filled else ButtonVariant.Outlined
    Button(label, { p.send(event) }, modifier, variant, ButtonSize.Lg, enabled = on, fill = true)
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
            is WriteOn.Reply -> Triple("Your reply", "", "Add reply")
            is WriteOn.Change -> Triple(on.comment.where, on.comment.quote.trim(), "Save")
        }
        CommentSheet(
            title,
            quote,
            { p.add(on, it) },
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
    Dialog("${way.asks} #${p.number}?", onDismiss, detail = asks.text, actions = {
        if (asks.stops) {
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
