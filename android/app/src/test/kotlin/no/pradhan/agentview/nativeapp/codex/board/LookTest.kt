package no.pradhan.agentview.nativeapp.codex.board

import no.pradhan.agentview.nativeapp.codex.board.look.Completed
import no.pradhan.agentview.nativeapp.codex.board.look.Grouping
import no.pradhan.agentview.nativeapp.codex.board.look.Look
import no.pradhan.agentview.nativeapp.codex.board.look.Pass
import no.pradhan.agentview.nativeapp.codex.board.look.Tab
import org.junit.Assert.assertEquals
import org.junit.Test

private const val DAY = 86_400_000L

class LookTest {
    private val cards = listOf(
        BoardCard("loose", "ideas", made = 1),
        BoardCard("next", "planned", project = "Till", made = 2),
        BoardCard("now", "building", project = "Till", made = 3),
        BoardCard("lately", "done", moved = 9 * DAY, made = 4),
        BoardCard("long ago", "done", moved = 1 * DAY, made = 5),
        BoardCard("no more", "dropped", project = "Gone", moved = 1 * DAY, made = 6)
    )

    private fun ids(look: Look) = look.groups(cards, listOf("Till"), 10 * DAY).flatMap { g -> g.cards.map { it.id } }

    // A task that a filter hides by mistake is as good as lost.
    @Test fun hides() {
        assertEquals(listOf("now", "next", "loose", "lately", "long ago", "no more"), ids(Look()))
        assertEquals(6, ids(Look(grouping = Grouping.Project)).size)
        assertEquals(listOf("now"), ids(Look(Tab.Active)))
        assertEquals(listOf("next", "loose"), ids(Look(Tab.Backlog)))
        assertEquals(listOf("now", "next", "loose", "lately"), ids(Look(completed = Completed.Week)))
        val others = Pass(not = true, listOf("Till"))
        assertEquals(listOf("loose", "lately", "long ago", "no more"), ids(Look(projects = others)))
        assertEquals(listOf("loose", "lately", "long ago"), ids(Look(projects = Pass(values = listOf("")))))
    }
}
