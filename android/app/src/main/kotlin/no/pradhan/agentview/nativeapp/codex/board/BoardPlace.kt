package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.board.look.Listing
import no.pradhan.agentview.nativeapp.codex.board.look.Look
import no.pradhan.agentview.nativeapp.net.KeyValue
import no.pradhan.agentview.nativeapp.net.decodeOrKeep
import no.pradhan.agentview.nativeapp.net.protocolJson

const val BOARD_LOOK_PREF = "board.look"
const val BOARD_LISTING_PREF = "board.listing"

// The open tasks of a project, the ones that are worked on first.
private val WORK_FIRST = listOf(Column.InProgress, Column.Backlog, Column.Unrefined)

// open is null for a group that does not fold.
class RowGroup(val key: String, val label: String?, val rows: List<Row>, val open: Boolean? = null)

// The tasks of the Board with the task and the project each is in.
class BoardRows(val all: List<Row>, val projectRows: List<Row>) {
    private val cards = linkParents(all.map { it.toCard() })
    private val byId = all.associateBy { it.id }
    private val linked = cards.associateBy { it.id }
    private val under = sortCards(cards).filter { it.parent != null }.groupBy { it.parent }
        .mapValues { (_, cards) -> rowsOf(cards) }

    val list = projectList(projectRows.map { ProjectRow(it.id, it.title, it.boardOrder, it.madeAt) }, cards)
    val projects = projects(cards, projectRows.mapNotNull { it.title })

    private fun rowsOf(cards: List<BoardCard>) = cards.mapNotNull { byId[it.id] }

    fun groups(look: Look, now: Long): List<RowGroup> =
        look.groups(cards, projects, now).map { RowGroup(it.key, it.label, rowsOf(it.cards), it.open) }

    fun find(words: String, now: Long): FoundRows {
        val found = findCards(cards, words, now)
        val done = found.done.map { (month, hits) -> month to rowsOf(hits) }
        return FoundRows(rowsOf(found.open), done, rowsOf(found.canceled))
    }

    fun parentOf(card: Row): Row? = linked[card.id]?.parent?.let(byId::get)

    // A subtask has the project of its task.
    fun projectOf(card: Row): String? = projectOf(linked[card.id]?.project)

    fun subtasks(card: Row): List<Row> = under[card.id].orEmpty()

    // Those of the project "" have none.
    private fun inProject(project: String, column: Column) = rowsOf(
        sortCards(cards).filter {
            it.parent == null && it.column == column && projectOf(it.project).orEmpty() == project
        }
    )

    fun tasksOf(project: String): List<Row> = WORK_FIRST.flatMap { inProject(project, it) }

    fun doneOf(project: String): List<Row> = inProject(project, Column.Done)

    fun rowOf(project: Project): Row? = projectRows.firstOrNull { it.id == project.row }
}

// What the search found, as rows.
class FoundRows(val open: List<Row>, val done: List<Pair<String, List<Row>>>, val canceled: List<Row>) {
    val none get() = open.isEmpty() && done.isEmpty() && canceled.isEmpty()
}

fun progressOf(cards: List<Row>) = Progress.of(cards.map { it.column })

// Where you are on the Board. This phone remembers how it shows the tasks and the projects, and each list keeps its
// scroll place while the app runs.
class BoardPlace(private val kv: KeyValue) {
    var look by mutableStateOf(kv.decodeOrKeep(BOARD_LOOK_PREF, Look.serializer(), Look()))
        private set
    var listing by mutableStateOf(kv.decodeOrKeep(BOARD_LISTING_PREF, Listing.serializer(), Listing()))
        private set

    val new = NewTask(kv)
    val tasks = LazyListState()
    val projects = LazyListState()

    // A task just made, of which a sketch is drawn as soon as its page opens, and what that shows.
    private var draws: Pair<String, String>? = null

    fun drawIn(card: String, shows: String) {
        draws = card to shows
    }

    fun takeDraw(card: String): String? = draws?.takeIf { it.first == card }?.second?.also { draws = null }

    fun show(to: Look) {
        look = to
        kv.put(BOARD_LOOK_PREF, protocolJson.encodeToString(Look.serializer(), to))
    }

    fun show(to: Listing) {
        listing = to
        kv.put(BOARD_LISTING_PREF, protocolJson.encodeToString(Listing.serializer(), to))
    }

    // The project a new task gets: the one that the Board shows alone.
    val project get() = look.projects.takeIf { !it.not }?.values?.singleOrNull()?.ifEmpty { null }

    private var last: BoardRows? = null

    // Read again only when a task or a project changed. The header and the page both ask.
    fun rows(items: List<Row>): BoardRows {
        val (all, own) = boardCards(items) to projectRows(items)
        last?.let { if (it.all == all && it.projectRows == own) return it }
        return BoardRows(all, own).also { last = it }
    }
}

// What is open over the Board and the Projects page.
class BoardSheets {
    var filter by mutableStateOf(false)
    var display by mutableStateOf(false)

    // The name of a new project is asked.
    var naming by mutableStateOf(false)

    // The words the projects are searched by, null while they are not.
    var words by mutableStateOf<String?>(null)
}
