package no.pradhan.agentview.nativeapp.codex.board

import kotlinx.serialization.json.JsonPrimitive
import no.pradhan.agentview.nativeapp.app.HOME
import no.pradhan.agentview.nativeapp.app.History
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.doneTo
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.net.KeyValue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class BoardPlaceTest {
    private val kept = object : KeyValue {
        val map = mutableMapOf<String, String>()
        override fun get(key: String) = map[key]
        override fun put(key: String, value: String?) {
            if (value == null) map.remove(key) else map[key] = value
        }
    }

    private fun card(id: String, board: String, project: String?) = Row(
        "items",
        id,
        "work",
        updatedAt = 1,
        f = listOfNotNull("status" to CARD, "board" to board, project?.let { "group_name" to it })
            .associate { (k, v) -> k to JsonPrimitive(v) }
    )

    private val rows = listOf(card("a", "planned", "Till"), card("b", "planned", "Shop"), card("c", "ideas", null))

    private fun BoardPlace.ids(items: List<Row>) = rows(items).columns.getValue(tab).map { it.id }

    @Test fun projectAndTabAreRememberedOnThisPhone() {
        BoardPlace(kept).apply {
            showTabs(true)
            open(Column.Backlog)
            filter("Till")
        }
        assertEquals(listOf("a"), BoardPlace(kept).ids(rows))
    }

    @Test fun aProjectThatIsGoneShowsAll() {
        val place = BoardPlace(kept).apply {
            showTabs(true)
            open(Column.Backlog)
            filter("Till")
        }
        val left = rows.drop(1)
        assertNull(place.rows(left).project)
        assertEquals(listOf("b"), place.ids(left))
    }

    @Test fun aNewTaskWaitsForItsImage() {
        val task = BoardPlace(kept).new
        assertNotNull(task.waitsFor)
        task.title("Refund a sale")
        assertNull(task.waitsFor)
        task.uploads.intValue += 1
        assertNotNull(task.waitsFor)
        task.uploads.intValue -= 1
        assertNull(task.waitsFor)
    }

    @Test fun groupsAgainOnlyWhenATaskChanged() {
        val place = BoardPlace(kept)
        val first = place.rows(rows)
        assertSame(first, place.rows(rows.toList()))
        assertNotSame(first, place.rows(rows.drop(1)))
    }

    @Test fun theListHasEveryProjectAndTheTabsKeepTheirs() {
        BoardPlace(kept).apply {
            showTabs(true)
            filter("Till")
            showTabs(false)
        }
        val place = BoardPlace(kept)
        assertNull(place.rows(rows).project)
        assertEquals(listOf("Shop", "Till", ""), place.rows(rows).first.map { it.name })
        place.showTabs(true)
        assertEquals("Till", place.rows(rows).project)
    }

    @Test fun doneFromAProjectEndsOnTheBoard() {
        val board = Place("list/board")
        val project = History(listOf(HOME, board, Place("project:Till"), Place("card:work:a")))
        assertEquals(listOf(HOME, board), project.doneTo(null).places)
        // From a result of Mordin's Search the Board comes over the search.
        val search = Place("search")
        val found = History(listOf(HOME, search, Place("card:work:a")))
        assertEquals(listOf(HOME, search, board), found.doneTo(null).places)
        // A subtask goes back to its task.
        val task = Place("card:work:b")
        assertEquals(task, History(listOf(HOME, board, task, Place("card:work:a"))).doneTo("work:b").top)
    }
}
