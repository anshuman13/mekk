package no.pradhan.agentview.nativeapp.codex.board

import no.pradhan.agentview.nativeapp.codex.dayIn

// shared/board/board.ts: the planning board's rules. Cases in shared/fixtures/board-*.json run in BoardCasesTest.

// The stored values, in order. A new card lands in Unrefined.
enum class Column(val key: String, val label: String) {
    Unrefined("ideas", "Unrefined"),
    Backlog("planned", "Backlog"),
    InProgress("building", "In progress"),
    Done("done", "Done"),
    Canceled("dropped", "Canceled");

    companion object {
        fun of(board: String?): Column =
            if (board == "check") InProgress else entries.firstOrNull { it.key == board } ?: Unrefined
    }
}

const val CARD = "card"

// The row of a project: title is its name, text its summary, board_order its place in the list.
const val PROJECT = "project"

// The tasks without a project stand together under this name, as a project named "".
const val NO_PROJECT = "No project"

// What a card needs for its place: made is its creation time, project its group_name.
data class BoardCard(
    val id: String,
    val board: String? = null,
    val order: Double? = null,
    val project: String? = null,
    // The task it is a subtask of.
    val parent: String? = null,
    val made: Long = 0,
    val title: String = "",
    val text: String = "",
    // A build made it and nobody opened it yet.
    val idea: Boolean = false,
    // When it was moved to the column it is in.
    val moved: Long = 0,
) {
    val column get() = Column.of(board)
}

fun projectOf(group: String?): String? = group?.trim()?.ifEmpty { null }

// The names that cards have, and those of the projects' own rows. A cancelled card alone makes no project.
fun projects(cards: List<BoardCard>, rows: List<String> = emptyList()): List<String> =
    (cards.filter { it.column != Column.Canceled }.map { it.project } + rows).mapNotNull(::projectOf).distinct()
        .sortedWith(compareBy({ it.lowercase() }, { it }))

// The cards, each with the task it is a subtask of and that task's project. There is one level: a card
// under a subtask, or whose parent is gone or cancelled, stands by itself.
fun linkParents(cards: List<BoardCard>): List<BoardCard> {
    val byId = cards.filter { it.column != Column.Canceled }.associateBy { it.id }
    val parentOf = { c: BoardCard -> c.parent?.takeIf { it != c.id }?.let(byId::get) }
    return cards.map { c ->
        val parent = parentOf(c)?.takeIf { parentOf(it) == null }
        if (parent == null) c.copy(parent = null) else c.copy(parent = parent.id, project = parent.project)
    }
}

// label is the status of a project.
enum class ProgressState(val key: String, val label: String) {
    Todo("todo", "Not started"),
    Going("going", "In progress"),
    Done("done", "Done")
}

// How far a project is by its tasks, or a task by its subtasks. Cancelled ones do not count.
data class Progress(val done: Int, val total: Int, val state: ProgressState) {
    // Rounded down, so that 100 means all of them.
    val percent get() = if (total == 0) 0 else ALL * done / total

    companion object {
        private const val ALL = 100

        fun of(columns: List<Column>): Progress {
            val total = columns.count { it != Column.Canceled }
            val done = columns.count { it == Column.Done }
            val state = when {
                total > 0 && done == total -> ProgressState.Done
                done > 0 || Column.InProgress in columns -> ProgressState.Going
                else -> ProgressState.Todo
            }
            return Progress(done, total, state)
        }
    }
}

class ProjectRow(val id: String, val title: String?, val order: Double? = null, val made: Long = 0)

// row is null for one that only its cards name.
data class Project(val name: String, val row: String?, val progress: Progress) {
    val isDone get() = progress.state == ProgressState.Done
    val label get() = projectLabel(name)
}

fun projectLabel(name: String) = name.ifEmpty { NO_PROJECT }

// The list of projects: those with a row in their order, then the others by name, and the finished ones last. Subtasks
// do not count.
fun projectList(rows: List<ProjectRow>, cards: List<BoardCard>): List<Project> {
    val tasks = linkParents(cards).filter { it.parent == null }
    val own = LinkedHashMap<String, String>()
    for (r in rows.sortedWith(compareBy({ it.order ?: 0.0 }, { it.made }))) {
        projectOf(r.title)?.let { own.putIfAbsent(it, r.id) }
    }
    val columns = tasks.groupBy({ projectOf(it.project) }, { it.column })
    return (own.keys + projects(tasks)).map { Project(it, own[it], Progress.of(columns[it].orEmpty())) }
        .sortedBy { it.isDone }
}

// What the search finds: the open tasks, the done ones under the month they were done, the last first, and the
// cancelled ones, the last first.
data class Found(
    val open: List<BoardCard> = emptyList(),
    val done: List<Pair<String, List<BoardCard>>> = emptyList(),
    val canceled: List<BoardCard> = emptyList()
)

// Every word has to be in the title or the text. Those with all words in the title come first, then by status.
fun findCards(cards: List<BoardCard>, query: String, now: Long): Found {
    val words = query.lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
    if (words.isEmpty()) return Found()
    val named = { c: BoardCard -> c.title.lowercase().let { t -> words.all { it in t } } }
    val hits = linkParents(cards).filter { c ->
        val (title, text) = c.title.lowercase() to c.text.lowercase()
        words.all { it in title || it in text }
    }
    val (canceled, rest) = hits.sortedByDescending { it.moved }.partition { it.column == Column.Canceled }
    val (done, open) = rest.partition { it.column == Column.Done }
    val byStatus = compareByDescending<BoardCard> { named(it) }.thenByDescending { it.column }
    return Found(
        sortCards(open).sortedWith(byStatus),
        done.groupBy { dayIn(it.moved, now, "MMMM") }.toList(),
        canceled
    )
}

// Under a found task: its project, and the task it is in.
fun placeOf(project: String?, parent: String?): String = when {
    parent == null -> project.orEmpty()
    project == null -> "In $parent"
    else -> "$project, in $parent"
}

fun sortCards(cards: List<BoardCard>): List<BoardCard> =
    cards.sortedWith(compareBy({ it.order ?: 0.0 }, { it.made }))

// The board_order of a card dropped at index among the others of its new column.
fun dropOrder(others: List<BoardCard>, index: Int): Double {
    val orders = sortCards(others).map { it.order ?: 0.0 }
    val at = index.coerceIn(0, orders.size)
    return when {
        orders.isEmpty() -> 0.0
        at == 0 -> orders.first() - 1
        at == orders.size -> orders.last() + 1
        else -> (orders[at - 1] + orders[at]) / 2
    }
}

fun movedText(col: Column) = "Moved to ${col.label}"
