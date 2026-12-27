package no.pradhan.agentview.nativeapp.codex.board.look

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.codex.board.BoardCard
import no.pradhan.agentview.nativeapp.codex.board.Column
import no.pradhan.agentview.nativeapp.codex.board.ProgressState
import no.pradhan.agentview.nativeapp.codex.board.Project
import no.pradhan.agentview.nativeapp.codex.board.projectLabel
import no.pradhan.agentview.nativeapp.codex.board.sortCards

// What the Board shows, as this phone remembers it: its view, its filters and its display options, and the groups of
// tasks that come of them. The desktop has the same in hub/board/looks.rs.

private const val DAY_MS = 86_400_000L

// The list has what is worked on first.
private val LIST = listOf(Column.InProgress, Column.Backlog, Column.Unrefined, Column.Done, Column.Canceled)

@Serializable
enum class Tab(val label: String) {
    @SerialName("all")
    All("All tasks"),

    @SerialName("active")
    Active("Active"),

    @SerialName("backlog")
    Backlog("Backlog");

    fun has(column: Column) = when (this) {
        All -> true
        Active -> column == Column.InProgress
        Backlog -> column == Column.Backlog || column == Column.Unrefined
    }
}

@Serializable
enum class Grouping(val label: String) {
    @SerialName("status")
    Status("Status"),

    @SerialName("project")
    Project("Project"),

    @SerialName("none")
    None("No grouping")
}

// first and last are the names of the two directions, none for the order made by hand on the Mac.
@Serializable
enum class Ordering(val label: String, val first: String = "", val last: String = "") {
    @SerialName("manual")
    Manual("Manual"),

    @SerialName("title")
    Title("Title", "A–Z", "Z–A"),

    @SerialName("created")
    Created("Created", "Newest first", "Oldest first")
}

private const val WEEK = 7
private const val MONTH = 30

// Which done and cancelled tasks show, by the days since they became so.
@Serializable
enum class Completed(val label: String, private val days: Int?) {
    @SerialName("all")
    All("All", null),

    @SerialName("day")
    Day("Past day", 1),

    @SerialName("week")
    Week("Past week", WEEK),

    @SerialName("month")
    Month("Past month", MONTH),

    @SerialName("none")
    None("None", null);

    fun has(card: BoardCard, now: Long) = this != None && (days == null || card.moved >= now - days * DAY_MS)
}

// The values a task may have, or may not have. Without values it lets every task through.
@Serializable
data class Pass(val not: Boolean = false, val values: List<String> = emptyList()) {
    val on get() = values.isNotEmpty()

    val how get() = if (not) "is not" else if (values.size > 1) "is any of" else "is"

    fun has(value: String) = !on || (value in values) != not

    fun toggle(value: String): Pass {
        val next = if (value in values) values - value else values + value
        return Pass(not && next.isNotEmpty(), next)
    }
}

// projects are by name, "" for the tasks without one.
@Serializable
data class Look(
    val tab: Tab = Tab.All,
    val grouping: Grouping = Grouping.Status,
    val ordering: Ordering = Ordering.Manual,
    val reversed: Boolean = false,
    val completed: Completed = Completed.All,
    val subtasks: Boolean = true,
    val lines: Int = 1,
    val showStatus: Boolean = true,
    val showProject: Boolean = false,
    val status: Pass = Pass(),
    val projects: Pass = Pass(),
    // The group of cancelled tasks is open. It starts closed.
    val canceled: Boolean = false
) {
    // How many filters are on.
    val filters get() = listOf(status, projects).count { it.on }

    // The display options as a phone starts with them.
    fun reset() = Look(tab, status = status, projects = projects, canceled = canceled)

    private fun shows(c: BoardCard, column: Column, now: Long) = tab.has(column) && status.has(column.key) &&
        projects.has(c.project.orEmpty()) && (subtasks || c.parent == null) &&
        ((column != Column.Done && column != Column.Canceled) || completed.has(c, now))

    private fun sort(cards: List<BoardCard>): List<BoardCard> {
        val own = sortCards(cards)
        val sorted = when (ordering) {
            Ordering.Manual -> return own
            Ordering.Title -> own.sortedBy { it.title.lowercase() }
            Ordering.Created -> own.sortedByDescending { it.made }
        }
        return if (reversed) sorted.reversed() else sorted
    }

    // cards are those of linkParents, names all projects. A group without a task is left out.
    fun groups(cards: List<BoardCard>, names: List<String>, now: Long): List<TaskGroup> {
        val by = LIST.associateWith { column ->
            sort(cards.filter { it.column == column && shows(it, column, now) })
        }
        val all = by.values.flatten()
        val again = { list: List<BoardCard> -> if (ordering == Ordering.Manual) list else sort(list) }
        val groups = when (grouping) {
            Grouping.Status -> by.map { (column, of) ->
                TaskGroup("status:${column.key}", column.label, of, canceled.takeIf { column == Column.Canceled })
            }
            Grouping.Project -> (names + "").map { name ->
                // A cancelled task can name a project that is gone.
                val of = all.filter { c -> c.project?.takeIf { it in names }.orEmpty() == name }
                TaskGroup("project:$name", projectLabel(name), again(of))
            }
            Grouping.None -> listOf(TaskGroup("all", null, again(all)))
        }
        return groups.filter { it.cards.isNotEmpty() }
    }
}

// open is null for a group that does not fold.
class TaskGroup(val key: String, val label: String?, val cards: List<BoardCard>, val open: Boolean? = null)

// How the Projects page lists them.
@Serializable
data class Listing(
    val grouped: Boolean = true,
    val byName: Boolean = true,
    val reversed: Boolean = false,
    val completed: Boolean = true,
    val lines: Int = 1,
    val about: Boolean = true,
    val status: Boolean = true
) {
    // Each status with its projects, or all of them under none.
    fun groups(list: List<Project>): List<Pair<ProgressState?, List<Project>>> {
        val open = list.filter { completed || !it.isDone }
        val named = if (byName) open.sortedBy { it.name.lowercase() } else open
        val sorted = if (byName && reversed) named.reversed() else named
        if (!grouped) return listOf(null to sorted).filter { sorted.isNotEmpty() }
        return listOf(ProgressState.Going, ProgressState.Todo, ProgressState.Done)
            .map { state -> state to sorted.filter { it.progress.state == state } }
            .filter { it.second.isNotEmpty() }
    }
}
