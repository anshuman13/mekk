package no.pradhan.agentview.nativeapp.codex.today

import no.pradhan.agentview.nativeapp.codex.needs.NeedLine
import org.junit.Assert.assertEquals
import org.junit.Test

class MattersTest {
    private fun need(key: String) = NeedLine.Card(key, key, "", "comment")
    private fun matter(vararg keys: String) = Matter(keys.joinToString(""), "m", keys = keys.toList())

    // A thing that got lost here would never be answered.
    @Test
    fun everyThingShowsOnceInAMatterOrAlone() {
        val all = blocksOf(
            listOf("a", "b", "c", "d").map(::need),
            listOf(matter("c", "a"), matter("d", "gone"), matter("a", "b")),
            emptyList()
        )
        assertEquals(listOf(listOf("c", "a"), listOf("b"), listOf("d")), all.map { b -> b.things.map { it.key } })
        assertEquals(1, all.count { it.matter != null })
    }
}
