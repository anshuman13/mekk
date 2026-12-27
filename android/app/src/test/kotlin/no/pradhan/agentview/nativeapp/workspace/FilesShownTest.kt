package no.pradhan.agentview.nativeapp.workspace

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class FilesShownTest {
    @Test fun aFileThatCannotBeShownSaysWhatItIs() {
        val cases = Json.parseToJsonElement(File("../../shared/fixtures/cannot-show.json").readText()).jsonArray
        for (c in cases.map { it.jsonObject }) {
            val (name, path) = listOf("name", "path").map { c.getValue(it).jsonPrimitive.content }
            val said = cannotShow(path, c.getValue("size").jsonPrimitive.longOrNull)
            assertEquals(name, c.getValue("title").jsonPrimitive.content, said)
            assertEquals(name, c.getValue("macOnly").jsonPrimitive.boolean, onlyOnMac(path))
        }
        assertEquals(7_000_000L, tooLarge("File is 7 MB, too large to show"))
    }
}
