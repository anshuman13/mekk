package no.pradhan.agentview.nativeapp.workspace

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Dialog
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.ui.CodeBlock
import no.pradhan.agentview.nativeapp.ui.NamedPress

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

// What git or a hook printed. It opens at the end, where they say why.
@Composable
private fun LastLines(text: String) =
    Column(Modifier.heightIn(max = Tokens.scrollShort).verticalScroll(rememberScrollState(Int.MAX_VALUE))) {
        CodeBlock(text, runnable = false)
    }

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
