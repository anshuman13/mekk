package no.pradhan.agentview.nativeapp.workspace

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.net.protocolJson
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.time.LocalDateTime

@Serializable
private data class StatusCase(val files: List<GitFile>, val parts: Map<String, GitPart> = emptyMap()) {
    val status get() = GitStatus(files = files, parts = parts)
}

class CommitLogicTest {
    private fun fixture(name: String) =
        Json.parseToJsonElement(File("../../shared/fixtures/$name.json").readText()).jsonObject

    private fun JsonObject.list(k: String) = getValue(k).jsonArray.map { it.jsonObject }
    private fun JsonObject.names(k: String) = getValue(k).jsonArray.map { it.jsonPrimitive.content }
    private fun JsonObject.str(k: String) = getValue(k).jsonPrimitive.content
    private fun JsonObject.words(k: String) = get(k)?.jsonPrimitive?.contentOrNull
    private inline fun <reified T> JsonElement.decode(): T = protocolJson.decodeFromJsonElement(this)

    private fun sameBox(name: String, box: JsonObject?, step: CommitStep?) {
        assertEquals(name, box?.str("title"), step?.title)
        assertEquals(name, box?.words("under"), step?.under)
        assertEquals(name, box?.words("shows"), step?.shows?.name?.lowercase())
        for ((k, press) in listOf("main" to step?.main, "second" to step?.second)) {
            samePress(name, box?.get(k)?.jsonObject, press)
        }
    }

    private fun samePress(name: String, said: JsonObject?, press: StepPress?) =
        assertEquals(name, said?.let { it.str("label") to it.str("does") }, press?.let { it.label to it.does.word })

    @Test fun theBoxSaysWhatComesNextAsOnTheDesktop() {
        val f = fixture("commit-step")
        for (c in f.list("cases")) {
            val name = c.str("name")
            val next = c.getValue("next").decode<GitNext>()
            val files = c.getValue("files").jsonPrimitive.int
            val torn = c.names("torn").size
            val step = nextStep(next, files, torn, f.str("mac"))
            sameBox(name, c.getValue("box") as? JsonObject, step)
            val field = commitField(next, files, torn, step != null)
            assertEquals(name, c.words("commit") ?: "hidden", field.name.lowercase())
            val also = alsoStep(next, field)
            val line = c.getValue("also") as? JsonObject
            assertEquals(name, line?.str("title"), also?.title)
            samePress(name, line, also?.press)
        }
        for (c in f.list("merges")) {
            val live = c.getValue("live").jsonPrimitive.boolean
            val step = mergedStep(c.getValue("number").jsonPrimitive.int, c.str("base"), live)
            sameBox("merged", c.getValue("box").jsonObject, step)
        }
        for (c in f.list("texts")) {
            val does = StepDoes.entries.first { it.word == c.str("does") }
            assertEquals(c.str("name"), c.str("text"), chatText(does, c.getValue("next").decode(), c.names("torn")))
        }
    }

    @Test fun aCommitSaysWhoseItIsAndWhen() {
        val f = fixture("commit-step")
        val at = { t: String -> LocalDateTime.parse(t).atZone(codexZone).toInstant().toEpochMilli() }
        for (c in f.list("commits")) {
            val commit = JsonObject(c - "at").decode<UnpushedCommit>().copy(at = at(c.str("at")))
            assertEquals(c.str("name"), c.str("line"), commitLine(commit, at(f.str("now"))))
        }
    }

    @Test fun ticksSayWhatACommitHoldsAsOnTheDesktop() {
        val word = { t: Tick -> if (t == Tick.HALF) JsonPrimitive("half") else JsonPrimitive(t == Tick.ON) }
        for (c in fixture("commit-ticks").list("cases")) {
            val name = c.str("name")
            val halted = c["stopped"]?.jsonPrimitive?.boolean == true
            var status = c.decode<StatusCase>().status
            var ticks = Ticks()
            for (does in c.list("does")) {
                val rows = changeRows(status.files)
                when {
                    "flip" in does -> ticks = ticks.flip(does.str("flip"), rows)
                    "part" in does -> ticks = ticks.part(does.str("part"), rows)
                    "files" in does -> status = does.decode<StatusCase>().status
                    else -> ticks = ticks.flipAll(rows)
                }
            }
            val rows = changeRows(status.files)
            val all = ticks.all(rows, halted)
            val shown = rows.zip(all) { r, t ->
                val under = if (t == Tick.HALF) halfText(r.file.path, status) else null
                listOf(r.file.path, r.file.status, word(t), under)
            }
            val expected = c.list("rows").map {
                listOf(it.str("path"), it.str("status"), it["tick"], it.words("under"))
            }
            assertEquals(name, expected, shown)
            assertEquals(name, c["all"], word(headingTick(all)))
            val sends = c.getValue("sends").jsonObject
            assertEquals(name, Picked(sends.names("files"), sends.names("parts")), picked(rows, all))
            assertEquals(name, c.words("line"), pickedBefore(ticks, all, halted))
        }
    }

    @Test fun aRowSaysWhatHappenedToItsFileAsOnTheDesktop() {
        for (c in fixture("commit-ticks").list("ends")) {
            val lines = (c["lines"] as? JsonArray)?.map { it.jsonPrimitive.int }?.let { (a, d) -> PrFile("", a, d) }
            assertEquals(c.str("end"), rowEnd(c.getValue("file").decode(), lines))
        }
        for (c in fixture("commit-ticks").list("amends")) {
            val ticks = List(c.getValue("ticks").jsonPrimitive.int) { Tick.ON }
            assertEquals(c.str("button"), amendLabel(ticks, c.getValue("outside").jsonPrimitive.int))
        }
    }
}
