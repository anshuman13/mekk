package no.pradhan.agentview.nativeapp.codex.memory

import no.pradhan.agentview.nativeapp.codex.CodexStore
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.wiki.Change
import no.pradhan.agentview.nativeapp.codex.wiki.rejectChanges

// What the Undo of a memory that was saved at once writes, so the hub does not learn the same rule again.
const val UNDONE = "Undone"

internal const val TOLD_ALL = "Every new session is told this"

// Each change of a memory, with one Undo.
class MemoryOps(
    private val store: CodexStore,
    private val snack: (String, (() -> Unit)?) -> Unit,
    private val now: () -> Long = System::currentTimeMillis
) {
    private val actions = TaskActions(store, snack)

    // All of them with one Undo. False when nothing can be written here.
    internal fun run(changes: List<Change>, text: String): Boolean {
        val undo = answer(changes) ?: return false
        snack(text, undo)
        return true
    }

    // Writes them without a line at the foot, for a page that says it in its place, and gives what takes them back.
    internal fun answer(changes: List<Change>): (() -> Unit)? {
        val saved = changes.filter { store.update(it.row, it.patch) }
        return if (saved.isEmpty()) null else ({ saved.reversed().forEach { store.update(it.row, it.undo) } })
    }

    internal fun yes(f: Row) = approvedAs(f, f.str("text").orEmpty(), store.state.value.facts, now())
    internal fun no(f: Row) = rejectChanges(listOf(f), emptyList(), store.state.value.facts, at = now())
    fun approve(f: Row) = run(yes(f), TOLD_ALL)
    fun reject(f: Row) = run(no(f), "Not remembered")
    fun pin(f: Row) = actions.change(f, mapOf("pinned" to now()), "On top of the list")
    fun unpin(f: Row) = actions.change(f, mapOf("pinned" to null), "No longer on top of the list")
    fun retire(f: Row) = run(listOf(retiredNow(f, now())), "Forgotten. You find it with the search")
    fun restore(f: Row) = run(listOf(restoredNow(f, now())), TOLD_ALL)
    fun resolve(f: Row) = actions.change(f, mapOf("contested" to null), TOLD_ALL)
    fun undoSaved(f: Row) = actions.change(
        f,
        mapOf("state" to "rejected", "decided_at" to now(), "reject_reason" to UNDONE),
        "Memory removed"
    )
}
