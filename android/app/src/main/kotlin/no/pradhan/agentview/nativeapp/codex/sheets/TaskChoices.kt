package no.pradhan.agentview.nativeapp.codex.sheets

import androidx.compose.runtime.Composable
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.PickItem
import io.github.anshuman13.tilework.Picker
import io.github.anshuman13.tilework.Sheet
import no.pradhan.agentview.nativeapp.codex.NOT_MINE
import no.pradhan.agentview.nativeapp.codex.PERSONAL
import no.pradhan.agentview.nativeapp.codex.WORK
import no.pradhan.agentview.nativeapp.codex.board.DeleteItem
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.profileLabel
import no.pradhan.agentview.nativeapp.codex.repeatChoices
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.codex.tasks.LENGTHS
import no.pradhan.agentview.nativeapp.codex.tasks.cadenceLine
import no.pradhan.agentview.nativeapp.codex.tasks.cadenceOf
import no.pradhan.agentview.nativeapp.codex.tasks.estimateOf
import no.pradhan.agentview.nativeapp.codex.tasks.lengthWords
import no.pradhan.agentview.nativeapp.codex.tasks.moveRule
import no.pradhan.agentview.nativeapp.codex.tasks.skipTarget
import no.pradhan.agentview.nativeapp.codex.tasks.whenWords
import no.pradhan.agentview.nativeapp.codex.tasks.withEstimate
import no.pradhan.agentview.nativeapp.codex.withRule

// What a task's page opens: its menu, and one list of choices for each fact.

@Composable
internal fun TaskChoices(choice: TaskChoice, c: TaskCtx, close: () -> Unit) = when (choice) {
    TaskChoice.Move -> MoveSheet(c.now, { at, said -> move(c, at, said) }, onDismiss = close)
    TaskChoice.Length -> LengthSheet(c, close)
    TaskChoice.Repeat -> RepeatSheet(c, close)
    TaskChoice.Person -> PersonPicker(c, close)
    TaskChoice.Profile -> ProfilePicker(c, close)
    TaskChoice.Delete -> ConfirmDialog(
        "Delete this task?",
        "It goes away on all your devices.",
        "Delete",
        { c.leave { c.actions.delete(it) } },
        onDismiss = close
    )
}

@Composable
internal fun TaskMenu(c: TaskCtx, close: () -> Unit, open: (TaskChoice) -> Unit) {
    val entry = @Composable { label: String, icon: String, run: () -> Unit ->
        MenuItem(label, icon, {
            close()
            run()
        })
    }
    entry("Give it to Mordin", "sparkle") { c.leave(c.to.give) }
    entry("Repeat", "sync") { open(TaskChoice.Repeat) }
    c.to.source?.let { entry(it.label, it.icon, it.open) }
    if (toConfirm(c.row)) entry("Done", "check") { c.leave { c.actions.done(it) } }
    if (asked(c.row) && !toConfirm(c.row)) {
        entry("Not mine", "circle-slash") { c.leave { c.actions.dismiss(it, NOT_MINE) } }
    }
    MenuSeparator()
    DeleteItem("Delete", close) { open(TaskChoice.Delete) }
}

private const val YOU = "you"
private const val MORDIN = "mordin"

// Somebody else than you puts the task under Waiting on others, and Mordin starts a session with it.
@Composable
private fun PersonPicker(c: TaskCtx, close: () -> Unit) {
    val now = c.row.str("assignee")?.trim().orEmpty()
    val names = (listOf(now) + c.to.people).filter { it.isNotEmpty() }.distinct()
    val items = listOf(PickItem(YOU, "You", "person"), PickItem(MORDIN, "Mordin", "sparkle")) +
        names.map { PickItem("p:$it", it, "person") }
    Picker("Who does it?", items, setOf(if (now.isEmpty()) YOU else "p:$now"), { id ->
        close()
        val who = id.removePrefix("p:").takeIf { id != YOU }
        when {
            id == MORDIN -> c.leave(c.to.give)
            who.orEmpty() == now -> Unit
            else -> {
                c.draft.save()
                c.actions.change(
                    c.latest,
                    mapOf("assignee" to who),
                    who?.let { "You wait for $it now" } ?: "It is yours"
                )
            }
        }
    }, close, search = names.size > MANY)
}

private const val MANY = 8

@Composable
private fun ProfilePicker(c: TaskCtx, close: () -> Unit) {
    val items = listOf(WORK, PERSONAL).map { PickItem(it, profileLabel(it), "folder") }
    Picker("Work or personal", items, setOf(c.row.profile), { to ->
        close()
        if (to != c.row.profile) {
            c.draft.save()
            val row = c.latest
            c.actions.move(row, to)
            // It has another key there.
            c.to.back()
            c.to.open(row.copy(profile = to))
        }
    }, close)
}

// The page stays, and the rule of a task that repeats moves along.
private fun move(c: TaskCtx, at: Long?, said: String) {
    c.draft.save()
    val r = c.latest
    c.actions.reschedule(listOf(r), at, said)
    c.draft.text.rewritten { moveRule(it, r.at, at, c.now) ?: it }
}

@Composable
private fun LengthSheet(c: TaskCtx, onDismiss: () -> Unit) {
    val title = c.draft.title
    val set = estimateOf(title.typed)
    val pick = { n: Int? ->
        onDismiss()
        c.rewrite(title, "title", n?.let { "Takes ${lengthWords(it).lowercase()}" } ?: "Has no length now") {
            withEstimate(it.ifBlank { shownTitle(c.row) }, n)
        }
    }
    Sheet(onDismiss, "How long does it take?", padded = false) {
        LENGTHS.forEach { n -> ChoiceRow(lengthWords(n), checked = n == set, onClick = { pick(n) }) }
        if (set != null) ListRow("No length", onClick = { pick(null) })
    }
}

// The text carries the repeat rule, so a pick rewrites its first line.
@Composable
private fun RepeatSheet(c: TaskCtx, onDismiss: () -> Unit) {
    val text = c.draft.text
    val at = c.row.at
    val set = cadenceOf(text.typed, at, c.now)
    val pick = { key: String?, said: String ->
        onDismiss()
        c.rewrite(text, "text", said) { withRule(it, key?.let { k -> cadenceLine(k, at, c.now) }) }
    }
    Sheet(onDismiss, "Repeat", padded = false) {
        repeatChoices(at, c.now).forEach { (key, label) ->
            ChoiceRow(label, checked = key == set, onClick = {
                pick(key, "Repeats ${label.replaceFirstChar(Char::lowercase)}")
            })
        }
        if (set == "never") return@Sheet
        ListRow("Does not repeat", onClick = { pick(null, "Does not repeat now") })
        // Done makes the next copy of an open task; this moves the task itself on.
        val skip = skipTarget(c.row, c.now)?.takeIf { at != null && c.row.status == "open" }
        if (skip != null) {
            ListRow("Skip to ${whenWords(skip, c.now).replace("To", "to")}", onClick = {
                onDismiss()
                c.actions.skip(c.latest, skip)
            })
        }
    }
}
