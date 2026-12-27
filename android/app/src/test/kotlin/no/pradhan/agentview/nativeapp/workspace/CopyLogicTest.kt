package no.pradhan.agentview.nativeapp.workspace

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.net.protocolJson
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.time.LocalDateTime

class CopyLogicTest {
    private val list = Json.parseToJsonElement(File("../../shared/fixtures/kept-copies.json").readText()).jsonObject
    private val now = millis(list.str("now"))

    private fun millis(t: String) = LocalDateTime.parse(t).atZone(codexZone).toInstant().toEpochMilli()
    private fun JsonObject.cases(k: String) = getValue(k).jsonArray.map { it.jsonObject }
    private fun JsonObject.str(k: String) = getValue(k).jsonPrimitive.content
    private fun JsonObject.isOn(k: String) = get(k)?.jsonPrimitive?.boolean == true
    private fun JsonObject.names(k: String) = get(k)?.jsonArray.orEmpty().map { it.jsonPrimitive.content }

    // The times are written as in the list.
    private fun JsonObject.timed() = JsonObject(
        mapValues { (k, v) -> if (k == "at" || k == "until") JsonPrimitive(millis(v.jsonPrimitive.content)) else v }
    )

    private fun JsonObject.with(vararg more: Pair<String, JsonElement>) = JsonObject(this + more)

    private fun press(p: CopyPress?) = p?.let { it.label to it.does.name.lowercase() }
    private fun JsonObject.press(k: String) = get(k)?.jsonObject?.let { it.str("label") to it.str("does") }

    private fun page(case: JsonObject): CopyPage {
        val files = case.getValue("files").jsonArray.map { f -> f.jsonArray.map { it.jsonPrimitive.content } }
        val lost = JsonPrimitive(files.count { (_, state) -> state != "there" })
        val rows = buildJsonArray {
            for ((path, state) in files) {
                add(
                    buildJsonObject {
                        put("path", path)
                        put("state", state)
                    }
                )
            }
        }
        val copy = case.getValue("copy").jsonObject.timed()
        return protocolJson.decodeFromJsonElement(copy.with("files" to rows, "lost" to (copy["lost"] ?: lost)))
    }

    @Test fun theListSaysWhenACopyWasMadeAsOnTheDesktop() {
        for (c in list.cases("rows")) {
            val row = c.timed().with("id" to JsonPrimitive("undo:a"))
            assertEquals(c.str("line"), copyLine(protocolJson.decodeFromJsonElement(row), now))
        }
        for (c in list.cases("ends")) {
            assertEquals(c.str("end"), copyEnd(protocolJson.decodeFromJsonElement(c.getValue("file")), c.isOn("mine")))
        }
    }

    @Test fun aCopySaysWhatCanComeBackAsOnTheDesktop() {
        for (c in list.cases("pages")) {
            val name = c.str("name")
            val copy = page(c)
            assertEquals(name, c.names("sends"), copySends(copy))
            // The phone compares on the page of the file.
            if (c.isOn("comparing")) continue
            val head = copyHead(copy, c.names("mine"), now)
            assertEquals(name, c.str("title") to c.str("under"), head.title to head.under)
            assertEquals(name, c.press("main") to c.press("second"), press(head.main) to press(head.second))
        }
        for (c in list.cases("remove")) {
            assertEquals(c.str("title") to c.str("text"), removeAsk(c.getValue("lost").jsonPrimitive.int))
        }
    }
}
