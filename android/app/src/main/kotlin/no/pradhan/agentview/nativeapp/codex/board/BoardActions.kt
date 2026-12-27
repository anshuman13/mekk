package no.pradhan.agentview.nativeapp.codex.board

import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import no.pradhan.agentview.nativeapp.codex.CodexStore
import no.pradhan.agentview.nativeapp.codex.Row

// The card columns of an items row.
val Row.board get() = str("board")
val Row.boardOrder get() = (f["board_order"] as? JsonPrimitive)?.doubleOrNull
val Row.column get() = Column.of(board)
val Row.idea get() = long("idea") == 1L

fun Row.toCard() = BoardCard(
    id = id,
    board = board,
    order = boardOrder,
    project = groupName,
    parent = parent,
    made = madeAt,
    title = title.orEmpty(),
    text = text.orEmpty(),
    idea = idea,
    moved = times["board"] ?: updatedAt,
)

fun boardCards(items: List<Row>): List<Row> =
    items.filter { it.status == CARD && !it.deleted && it.column != null }

fun projectRows(items: List<Row>): List<Row> = items.filter { it.status == PROJECT && !it.deleted }

// Add, move, edit and delete cards; each with the snack the design asks for.
class BoardActions(
    private val store: CodexStore,
    private val say: (String, (() -> Unit)?) -> Unit,
) {
    private fun cards() = boardCards(store.state.value.items)

    fun add(task: NewTask, profile: String): Row? =
        add(task.title, profile, task.text, task.column, task.project)

    // A new card lands on top of its column.
    private fun add(name: String, profile: String, text: String, column: Column, project: String?): Row? {
        val title = name.trim()
        if (title.isEmpty()) return null
        val first = cards().filter { it.column == column }.mapNotNull { it.boardOrder }.minOrNull()
        val order = first?.let { it - 1 } ?: 0.0
        return store.capture(
            title,
            CARD,
            profile,
            extra = mapOf(
                "title" to title,
                "text" to text.trimEnd().ifEmpty { null },
                "board" to column.key,
                "board_order" to order,
                "group_name" to project
            )
        )
    }

    // The words of a search as a new task. onUndone closes its page.
    fun addFound(words: String, profile: String, onUndone: (Row) -> Unit): Row? =
        add(words, profile, "", Column.Unrefined, null)?.also { row ->
            say("Task added") {
                store.update(row, mapOf("deleted" to true))
                onUndone(row)
            }
        }

    // You opened it, so it is no new idea any more.
    fun seen(card: Row) {
        if (card.idea) store.update(card, mapOf("idea" to null))
    }

    // A subtask goes last under its task.
    fun addSubtask(card: Row, name: String, rows: BoardRows) {
        val title = name.trim()
        if (title.isEmpty()) return
        val others = rows.subtasks(card).map { it.toCard() }
        val values = mapOf(
            "title" to title,
            "text" to null,
            "board" to Column.Unrefined.key,
            "board_order" to dropOrder(others, others.size),
            "group_name" to rows.projectOf(card),
            "parent" to card.id
        )
        store.capture(title, CARD, card.profile, extra = values)
    }

    // A card lands at the end of its new column. False when it stays where it is.
    fun move(card: Row, to: Column): Boolean {
        if (to == card.column) return false
        val others = cards().filter { it.column == to }.map { it.toCard() }
        // One that is moved is no new idea any more.
        val idea = { to: Int? -> if (card.idea) mapOf("idea" to to) else emptyMap() }
        val before = mapOf("board" to card.board, "board_order" to card.boardOrder) + idea(1)
        val after = mapOf("board" to to.key, "board_order" to dropOrder(others, others.size)) + idea(null)
        val saved = store.update(card, after)
        if (saved) say(movedText(to)) { store.update(card, before) }
        return saved
    }

    fun toProject(card: Row, project: String?) {
        if (project != projectOf(card.groupName)) store.update(card, mapOf("group_name" to project))
    }

    fun remove(card: Row) {
        if (store.update(
                card,
                mapOf("deleted" to true)
            )
        ) {
            say("Task deleted") { store.update(card, mapOf("deleted" to false)) }
        }
    }
}
