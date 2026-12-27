package no.pradhan.agentview.nativeapp.codex.slack

import kotlinx.serialization.json.JsonPrimitive
import no.pradhan.agentview.nativeapp.codex.Row
import org.junit.Assert.assertEquals
import org.junit.Test

class SlackLinesTest {
    private fun row(table: String, vararg f: Pair<String, String>) =
        Row(table, "x", "work", f = f.toMap().mapValues { JsonPrimitive(it.value) })

    @Test fun aLineHasWhoSaidItAndTheWayThere() {
        val url = "https://x.slack.com/archives/C1/p1766825000000100"
        val brief = "**Needs you**\n- Answer Ada\n**Decided**\n- We close at 16 [Ada]($url)"
        val shop = row("chats", "url" to "https://x.slack.com/archives/C1", "name" to "shop", "kind" to "channel")
        val line = SlackLine("We close at 16", "Ada in #shop", url, 1_766_825_000_000)
        assertEquals(
            listOf(SlackPart("Decided", listOf(line))),
            slackParts(listOf(row("briefs", "text" to brief)), listOf(shop))
        )
    }
}
