package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.net.KeyValue

const val BOARD_VIEW_PREF = "board.view"
const val BOARD_TAB_PREF = "board.tab"

// The open tasks of a project, the ones that are worked on first.
private val WORK_FIRST = listOf(Column.InProgress, Column.Backlog, Column.Unrefined)

// What the Board shows of its tasks: the project its tabs are filtered by, all they can be filtered by, each tab's
// rows, and what its list has.
class BoardRows(
    val all: List<Row>,
    val projectRows: List<Row>,
    val project: String?,
    val columns: Map<Column, List<Row>>,
) {
    private val cards = linkParents(all.map { it.toCard() })
    private val byId = all.associateBy { it.id }
    private val linked = cards.associateBy { it.id }
    private val under = sortCards(cards).filter { it.parent != null }.groupBy { it.parent }
        .mapValues { (_, cards) -> cards.mapNotNull { byId[it.id] } }

    private val whole = viewCards(cards, BoardView())

    val list = projectList(projectRows.map { ProjectRow(it.id, it.title, it.boardOrder, it.madeAt) }, cards)
    val projects = projects(cards, projectRows.mapNotNull { it.title })

    // The projects and the tasks in progress of the list, and the new idea that waits longest.
    val first = firstProjects(list, cards)
    val going = whole.getValue(Column.InProgress).mapNotNull { byId[it.id] }
    val idea = firstIdea(cards)?.let { byId[it.id] }

    fun find(words: String, now: Long): FoundRows {
        val found = findCards(cards, words, now)
        val rows = { hits: List<BoardCard> -> hits.mapNotNull { byId[it.id] } }
        return FoundRows(rows(found.open), found.done.map { (month, hits) -> month to rows(hits) })
    }

    fun parentOf(card: Row): Row? = linked[card.id]?.parent?.let(byId::get)

    // A subtask has the project of its task.
    fun projectOf(card: Row): String? = projectOf(linked[card.id]?.project)

    fun subtasks(card: Row): List<Row> = under[card.id].orEmpty()

    // Those of the project "" have none.
    private fun inProject(project: String, column: Column) =
        whole.getValue(column).filter { projectOf(it.project).orEmpty() == project }.mapNotNull { byId[it.id] }

    fun tasksOf(project: String): List<Row> = WORK_FIRST.flatMap { inProject(project, it) }

    fun doneOf(project: String): List<Row> = inProject(project, Column.Done)

    fun rowOf(project: Project): Row? = projectRows.firstOrNull { it.id == project.row }
}

// What the search found, as rows.
class FoundRows(val open: List<Row>, val done: List<Pair<String, List<Row>>>) {
    val none get() = open.isEmpty() && done.isEmpty()
}

fun progressOf(cards: List<Row>) = Progress.of(cards.mapNotNull { it.column })

// Where you are on the Board. This phone remembers the project and the tab, and each tab keeps its own scroll place
// while the app runs.
class BoardPlace(private val kv: KeyValue) {
    private var view by mutableStateOf(readView(kv.get(BOARD_VIEW_PREF)))

    var tab by mutableStateOf(Column.of(kv.get(BOARD_TAB_PREF)) ?: Column.Unrefined)
        private set

    val new = NewTask(kv)

    // A task just made, of which a sketch is drawn as soon as its page opens, and what that shows.
    private var draws: Pair<String, String>? = null

    fun drawIn(card: String, shows: String) {
        draws = card to shows
    }

    fun takeDraw(card: String): String? = draws?.takeIf { it.first == card }?.second?.also { draws = null }

    // The tabs show in place of the list.
    val tabs get() = view.columns

    fun showTabs(on: Boolean) = keep(view.copy(columns = on))

    // The list and the list of projects keep their place too.
    val first = LazyListState()
    val projects = LazyListState()

    val lists = Column.entries.associateWith { LazyListState() }

    private var last: Pair<BoardView, BoardRows>? = null

    fun open(to: Column) {
        kv.put(BOARD_TAB_PREF, to.key)
        tab = to
    }

    fun filter(project: String?) {
        keep(view.copy(project = project))
        lists.values.forEach { it.requestScrollToItem(0) }
    }

    private fun keep(to: BoardView) {
        view = to
        kv.put(BOARD_VIEW_PREF, viewJson(to))
    }

    // Grouped again only when a task or the project changed. The header and the page both ask.
    fun rows(items: List<Row>): BoardRows {
        val all = boardCards(items)
        val own = projectRows(items)
        last?.let { (by, rows) -> if (by == view && rows.all == all && rows.projectRows == own) return rows }
        val cards = all.map { it.toCard() }
        val names = own.mapNotNull { it.title }
        val byId = all.associateBy { it.id }
        // The list has all projects.
        val by = if (view.columns) view else BoardView()
        val columns = viewCards(cards, by, names).mapValues { (_, column) -> column.mapNotNull { byId[it.id] } }
        return BoardRows(all, own, shownProject(cards, by, names), columns).also { last = view to it }
    }
}

// The open sheets of the Board. Tasks are named by their key.
class BoardSheets {
    var filter by mutableStateOf(false)
    var moving by mutableStateOf<String?>(null)

    // The name of a new project is asked.
    var naming by mutableStateOf(false)
}
