package no.pradhan.agentview.nativeapp.codex.board

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject
import no.pradhan.agentview.nativeapp.codex.dayIn

// shared/board/board.ts: the planning board's rules. Cases in shared/fixtures/board-*.json run in BoardCasesTest.

// The stored values, in order. A new card lands in Unrefined.
enum class Column(val key: String, val label: String) {
    Unrefined("ideas", "Unrefined"),
    Backlog("planned", "Backlog"),
    InProgress("building", "In progress"),
    Done("done", "Done");

    companion object {
        // Null for a card dropped before Delete replaced that column: the Board does not show it.
        fun of(board: String?): Column? = when (board) {
            "dropped" -> null
            "check" -> InProgress
            else -> entries.firstOrNull { it.key == board } ?: Unrefined
        }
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
)

fun projectOf(group: String?): String? = group?.trim()?.ifEmpty { null }

// The names that cards on the Board have, and those of the projects' own rows.
fun projects(cards: List<BoardCard>, rows: List<String> = emptyList()): List<String> =
    (cards.filter { Column.of(it.board) != null }.map { it.project } + rows).mapNotNull(::projectOf).distinct()
        .sortedWith(compareBy({ it.lowercase() }, { it }))

// The cards on the Board, each with the task it is a subtask of and that task's project. There is one level: a card
// under a subtask, or whose parent is not on the Board, stands by itself.
fun linkParents(cards: List<BoardCard>): List<BoardCard> {
    val on = cards.filter { Column.of(it.board) != null }
    val byId = on.associateBy { it.id }
    val parentOf = { c: BoardCard -> c.parent?.takeIf { it != c.id }?.let(byId::get) }
    return on.map { c ->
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

// How far a project is by its tasks, or a task by its subtasks.
data class Progress(val done: Int, val total: Int, val state: ProgressState) {
    // Rounded down, so that 100 means all of them.
    val percent get() = if (total == 0) 0 else ALL * done / total

    // What stands at the end of a project under the heading of its status.
    val count get() = when {
        total == 0 -> "No tasks"
        state == ProgressState.Going -> "$done of $total"
        total == 1 -> "1 task"
        else -> "$total tasks"
    }

    companion object {
        private const val ALL = 100

        fun of(columns: List<Column>): Progress {
            val done = columns.count { it == Column.Done }
            val state = when {
                columns.isNotEmpty() && done == columns.size -> ProgressState.Done
                done > 0 || Column.InProgress in columns -> ProgressState.Going
                else -> ProgressState.Todo
            }
            return Progress(done, columns.size, state)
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
    val columns = tasks.groupBy({ projectOf(it.project) }, { Column.of(it.board) ?: Column.Unrefined })
    return (own.keys + projects(tasks)).map { Project(it, own[it], Progress.of(columns[it].orEmpty())) }
        .sortedBy { it.isDone }
}

// More projects than this with one status give each status a heading. With fewer the status stands on the row.
private const val FEW = 2

// The Projects page: what is worked on first, the finished ones last. headed is whether the statuses are headings.
class ProjectGroups(list: List<Project>) {
    val groups = listOf(ProgressState.Going, ProgressState.Todo, ProgressState.Done)
        .map { state -> state to list.filter { it.progress.state == state } }
        .filter { it.second.isNotEmpty() }
    val headed = groups.any { it.second.size > FEW }
}

// The projects on the first page of the Board: its open tasks without one come after the open projects.
fun firstProjects(list: List<Project>, cards: List<BoardCard>): List<Project> {
    val loose = linkParents(cards).filter { it.parent == null && projectOf(it.project) == null }
        .mapNotNull { Column.of(it.board) }.filter { it != Column.Done }
    if (loose.isEmpty()) return list
    val (done, open) = list.partition { it.isDone }
    return open + Project("", null, Progress.of(loose)) + done
}

// The idea that waits longest: a task that a build put in Unrefined and nobody opened yet.
fun firstIdea(cards: List<BoardCard>): BoardCard? =
    cards.filter { it.idea && Column.of(it.board) == Column.Unrefined }.minByOrNull { it.made }

// What the search finds: the open tasks, and the done ones under the month they were done, the last first.
data class Found(val open: List<BoardCard> = emptyList(), val done: List<Pair<String, List<BoardCard>>> = emptyList())

// Every word has to be in the title or the text. Those with all words in the title come first, then by status.
fun findCards(cards: List<BoardCard>, query: String, now: Long): Found {
    val words = query.lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
    if (words.isEmpty()) return Found()
    val named = { c: BoardCard -> c.title.lowercase().let { t -> words.all { it in t } } }
    val hits = linkParents(cards).filter { c ->
        val (title, text) = c.title.lowercase() to c.text.lowercase()
        words.all { it in title || it in text }
    }
    val (done, open) = hits.partition { Column.of(it.board) == Column.Done }
    val byStatus = compareByDescending<BoardCard> { named(it) }.thenByDescending { Column.of(it.board) }
    return Found(
        sortCards(open).sortedWith(byStatus),
        done.sortedByDescending { it.moved }.groupBy { dayIn(it.moved, now, "MMMM") }.toList()
    )
}

// Under a found task: its project, and the task it is in.
fun placeOf(project: String?, parent: String?): String = when {
    parent == null -> project.orEmpty()
    project == null -> "In $parent"
    else -> "$project, in $parent"
}

// What is remembered of the Board: the project its tabs are filtered by, and whether it shows them (the columns on the
// Mac) in place of the list. A view saved before the projects has other fields, which are left out.
data class BoardView(val project: String? = null, val columns: Boolean = false)

fun readView(text: String?): BoardView {
    val o = runCatching { Json.parseToJsonElement(text ?: "{}").jsonObject }.getOrNull()
    val project = (o?.get("project") as? JsonPrimitive)?.takeIf { it.isString }?.content
    val columns = (o?.get("columns") as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull == true
    return BoardView(projectOf(project), columns)
}

fun viewJson(v: BoardView): String =
    JsonObject(mapOf("project" to JsonPrimitive(v.project), "columns" to JsonPrimitive(v.columns))).toString()

// The project to filter by: a remembered one that is gone shows all.
fun shownProject(cards: List<BoardCard>, view: BoardView, rows: List<String> = emptyList()): String? =
    view.project?.takeIf { it in projects(cards, rows) }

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

// Each column's shown cards in order. Subtasks are on the page of their task.
fun viewCards(
    cards: List<BoardCard>,
    view: BoardView,
    rows: List<String> = emptyList()
): Map<Column, List<BoardCard>> {
    val project = shownProject(cards, view, rows)
    val shown = sortCards(linkParents(cards))
        .filter { it.parent == null && (project == null || projectOf(it.project) == project) }
        .groupBy { Column.of(it.board) }
    return Column.entries.associateWith { shown[it].orEmpty() }
}

fun movedText(col: Column) = "Moved to ${col.label}"
