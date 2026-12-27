package no.pradhan.agentview.nativeapp.workspace

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Dialog
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.ui.CodeBlock
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead

// The box that says what comes next, with its buttons and what stands under them. `onAct` asks before an abort.
@Composable
fun StepBox(
    s: CommitStep,
    c: Committing,
    opens: CommitOpens,
    onAct: (StepDoes) -> Unit,
    modifier: Modifier = Modifier
) = Column(modifier) {
    val push = c.next.push
    StepWords(s, onAct, enabled = c.idle) {
        if (s.shows == StepShows.LINE) push?.line?.let { HintLine(it) }
        if (s.shows == StepShows.TORN) outsideText(c.status.outside.conflicts)?.let { HintLine(it) }
    }
    when (s.shows) {
        StepShows.TAIL -> push?.tail?.let {
            LastLines(it, Modifier.padding(horizontal = Tokens.listPad).padding(bottom = Tokens.sp8))
        }
        StepShows.COMMITS -> Unpushed(c.next, opens.commits)
        StepShows.TORN -> c.tornRows.forEach { TornRow(it, c, opens) }
        else -> Unit
    }
}

// What a check or git printed. It opens at the end, where they say why.
@Composable
private fun LastLines(text: String, modifier: Modifier = Modifier) =
    Column(modifier.heightIn(max = Tokens.scrollShort).verticalScroll(rememberScrollState(Int.MAX_VALUE))) {
        CodeBlock(text, runnable = false)
    }

@Composable
fun StepWords(
    s: CommitStep,
    onAct: (StepDoes) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    more: @Composable () -> Unit = {}
) {
    val press = { p: StepPress -> NamedPress(p.label) { onAct(p.does) } }
    StepWords(s.title, s.under, s.main?.let(press), listOfNotNull(s.second?.let(press)), modifier, enabled, more = more)
}

class NamedPress(val label: String, val icon: String? = null, val run: () -> Unit)

// The title of a step with `end` beside it, its line with `more` under it, and its buttons. `main` is filled.
@Composable
fun StepWords(
    title: String,
    under: String?,
    main: NamedPress?,
    others: List<NamedPress>,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    end: (@Composable RowScope.() -> Unit)? = null,
    more: @Composable () -> Unit = {}
) = Column(modifier) {
    SectionHeader(title, action = end)
    under?.let { HintLine(it) }
    more()
    if (main == null && others.isEmpty()) return@Column
    ButtonRow(Modifier.padding(vertical = Tokens.sp4)) {
        main?.let { Button(it.label, it.run, variant = ButtonVariant.Filled, icon = it.icon, enabled = enabled) }
        others.forEach { Button(it.label, it.run, icon = it.icon, enabled = enabled) }
    }
}

@Composable
private fun Unpushed(next: GitNext, onOpen: (String?) -> Unit) {
    val now = System.currentTimeMillis()
    next.commits.forEach { commit ->
        ItemRow(
            commit.subject,
            { onOpen(commit.hash) },
            RowLead.None,
            line = commitLine(commit, now),
            trailing = { Chevron() }
        )
    }
    val more = next.unpushed - next.commits.size
    if (more > 0) MoreRow("And $more more", { onOpen(null) }, start = Tokens.listPad)
}

@Composable
private fun TornRow(row: ChangeRow, c: Committing, opens: CommitOpens) {
    val path = row.file.path
    ItemRow(
        path.substringAfterLast('/'),
        { opens.torn(path) },
        RowLead.None,
        line = parentOf(path).ifEmpty { null },
        time = rowEnd(row.file, null),
        trailing = { Chevron() }
    ) { close ->
        MenuItem("Mark as solved", "check", {
            close()
            c.flip(row)
        })
    }
}

// The message with its buttons. The filled one commits and pushes, unless another box stands over it.
@Composable
fun CommitFields(c: Committing, onFiles: () -> Unit, modifier: Modifier = Modifier) = Column(modifier) {
    val draft = c.draft
    if (c.amends) AmendLine(draft::endAmend)
    TextField(
        draft.text,
        { draft.text = it },
        Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad),
        label = "What you changed",
        hint = draft.busy?.said,
        error = if (draft.unwritten) UNWRITTEN else null,
        maxLines = FIELD_LINES,
        trailing = { IconBtn("sparkle", "Write the message", c::write, enabled = c.canWrite) }
    )
    CommitButtons(c, onFiles)
    pickedBefore(draft.ticks, c.ticks, c.halted)?.let { HintLine(it) }
    alsoCommits(c.status.outside.staged, c.next.operation != null)?.let { HintLine(it) }
}

@Composable
private fun CommitButtons(c: Committing, onFiles: () -> Unit) = ButtonRow(Modifier.padding(vertical = Tokens.sp8)) {
    val main = if (c.field == CommitField.MAIN && c.idle) ButtonVariant.Filled else ButtonVariant.Outlined
    when {
        c.amends -> {
            val label = amendLabel(c.ticks, c.status.outside.staged.size)
            Button(label, { c.commit(push = false) }, variant = main, enabled = c.canWrite)
        }
        c.count == 0 -> Button("Choose files", onFiles, variant = main)
        c.field == CommitField.MAIN && c.next.remote -> {
            Button("Commit and push", { c.commit(push = true) }, variant = main, enabled = c.canWrite)
            Button("Commit", { c.commit(push = false) }, enabled = c.canWrite)
        }
        else -> Button("Commit", { c.commit(push = false) }, variant = main, enabled = c.canWrite)
    }
}

@Composable
private fun AmendLine(onCancel: () -> Unit) = Row(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad),
    verticalAlignment = Alignment.CenterVertically
) {
    Text("Changing the last commit", Modifier.weight(1f))
    Button("Cancel", onCancel, variant = ButtonVariant.Plain, size = ButtonSize.Sm)
}

// The quiet line with its button, while the filled one is Commit and push.
@Composable
fun AlsoLine(also: AlsoStep, c: Committing, modifier: Modifier = Modifier) = ListRow(
    also.title,
    modifier = modifier,
    trailing = {
        Button(
            also.press.label,
            { c.act(also.press.does) },
            variant = ButtonVariant.Plain,
            size = ButtonSize.Sm,
            enabled = c.idle
        )
    }
)

@Composable
fun FilesRow(c: Committing, onOpen: () -> Unit, modifier: Modifier = Modifier) = ItemRow(
    "Files",
    onOpen,
    RowLead.None,
    modifier,
    line = halfLine(c.rows, c.ticks, c.status),
    time = "${c.count} of ${c.rows.size}",
    trailing = { Chevron() }
)

// Why the last write did not go through, with what goes on from there.
@Composable
fun StopDialog(c: Committing, onOpen: (ConflictMarks) -> Unit) {
    val close = { c.draft.stop = null }
    when (val stop = c.draft.stop) {
        null -> Unit
        is CommitStop.Marked -> MarkedDialog(stop.marks, { onOpen(stop.marks) }, stop.anyway, close)
        is CommitStop.Refused -> Dialog(stop.title, close, actions = { Button("Close", close) }) {
            LastLines(stop.text)
        }
        is CommitStop.InTheWay -> Dialog(
            "Not pulled",
            close,
            detail = "Your changes are in the way: ${stop.files.joinToString()}. " +
                "They can be set aside for the pull and put back after it.",
            actions = {
                Button("Cancel", close)
                Button("Pull and keep my changes", {
                    close()
                    c.pull(keeping = true)
                }, variant = ButtonVariant.Filled)
            }
        )
    }
}

// A commit was refused for a mark of a conflict: go to it, or commit a text that only looks like one.
@Composable
private fun MarkedDialog(m: ConflictMarks, onOpen: () -> Unit, onCommit: () -> Unit, onDismiss: () -> Unit) = Dialog(
    "Not committed",
    onDismiss,
    detail = "${m.text}. Commit anyway only when the text just looks like such marks, as in a manual.",
    actions = {
        if (!m.opens) Button("Cancel", onDismiss)
        Button("Commit anyway", {
            onDismiss()
            onCommit()
        })
        if (m.opens) {
            Button("Go to line ${m.line}", {
                onDismiss()
                onOpen()
            }, variant = ButtonVariant.Filled)
        }
    }
)

private const val UNWRITTEN = "The message could not be written. Write it yourself, or try again."
private const val FIELD_LINES = 6
