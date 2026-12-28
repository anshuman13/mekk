package no.pradhan.agentview.nativeapp.ops

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.isoMillis
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.time.LocalDateTime
import java.time.ZoneId

class DeployLogicTest {
    private fun time(at: JsonElement) =
        LocalDateTime.parse(at.jsonPrimitive.content).atZone(codexZone).toInstant().toEpochMilli()

    @Test fun aDeployNamesTheCommitTheQuestionShowed() {
        val v = parseDeployVersion("""{"ref":"main","sha":"abc","question":"Deploy?","detail":"d","checks":"passed"}""")
        assertEquals(
            Json.parseToJsonElement("""{"app":"shop","env":"shop/prod","ref":"main","sha":"abc","checks":"passed"}"""),
            Json.parseToJsonElement(deployBody("shop", "shop/prod", v))
        )
    }

    @Test fun putBackSharedCases() {
        codexZone = ZoneId.of("Europe/Oslo")
        val cases = Json.parseToJsonElement(File("../../shared/fixtures/deploy-back.json").readText()).jsonArray
        for (c in cases.map { it.jsonObject }) {
            val name = c.getValue("name").jsonPrimitive.content
            val now = time(c.getValue("now"))
            val button = putBack(time(c.getValue("to")), time(c.getValue("runs")), now)
            assertEquals(name, c.getValue("button").jsonPrimitive.content, button)
            val note = leftOut(c.getValue("skipped").jsonArray.map(::time), now)
            assertEquals(name, c.getValue("note").jsonPrimitive.content, note)
        }
    }

    private fun JsonObject.text(name: String) = getValue(name).jsonPrimitive.content
    private fun JsonObject.list(name: String) = getValue(name).jsonArray.map { it as? JsonArray ?: it.jsonObject }
    private fun JsonArray.text(i: Int) = get(i).jsonPrimitive.content
    private inline fun <reified T> read(v: JsonElement): T = protocolJson.decodeFromJsonElement(v)

    // Its times have no zone; the app reads those the server sends, which do.
    private fun goingLive(): JsonObject {
        val text = File("../../shared/fixtures/going-live.json").readText()
        val zoned = Regex("\\d{4}-\\d\\d-\\d\\dT[\\d:]{8}").replace(text) {
            LocalDateTime.parse(it.value).atZone(codexZone).toInstant().toString()
        }
        return Json.parseToJsonElement(zoned).jsonObject
    }

    // The place of a case, and all places with it.
    private fun place(c: JsonObject): Pair<DeployEnv, List<DeployEnv>> {
        val env = read<DeployEnv>(c.getValue("env"))
        return env to read<List<DeployRecord>>(c.getValue("others")).map { DeployEnv(deployed = it) } + env
    }

    @Test fun goingLiveSharedDays() {
        codexZone = ZoneId.of("Europe/Oslo")
        val fx = goingLive()
        val now = isoMillis(fx.text("now"))
        val pairs = { name: String -> fx.list(name).map { it as JsonArray }.map { it.text(0) to it.text(1) } }
        for ((at, word) in pairs("days")) assertEquals(word, dayWord(isoMillis(at), now))
        for ((at, words) in pairs("since")) assertEquals(words, outSince(at, now))
        for ((at, words) in pairs("asOf")) assertEquals(words, asOfText(at, now))
        for (c in fx.list("changes").map { it.jsonObject }) assertEquals(c.text("expected"), changeLine(read(c), now))
        for (c in fx.list("started").map { it.jsonObject }) assertEquals(c.text("expected"), startedText(read(c), now))
    }

    @Test fun goingLiveSharedPlaces() {
        codexZone = ZoneId.of("Europe/Oslo")
        val fx = goingLive()
        val (now, main) = isoMillis(fx.text("now")) to fx.text("main")
        val places = fx.list("places").map { it.jsonObject }
        for (c in places) {
            val (env, all) = place(c)
            assertEquals(c.text("name"), c.text("runs"), runsAt(env, all, main, now))
            assertEquals(c.text("name"), c.text("title") to c.text("under"), placeHead(env, all, main, now))
        }
        for (c in fx.list("failed").map { it.jsonObject }) {
            val (place, all) = place(places[c.getValue("place").jsonPrimitive.int])
            val env = place.copy(failures = c["failures"]?.jsonPrimitive?.int ?: 1)
            val f = read<DeployFailed>(c.getValue("failed"))
            assertEquals(c.text("name"), c.text("title") to c.text("under"), failedHead(env, f, all, main, now))
            c["ask"]?.let { assertEquals(it.jsonPrimitive.content, failedAsk(env, f)) }
        }
        for (c in fx.list("taken").map { it.jsonObject }) assertEquals(c.text("expected"), takenText(read(c), now))
        for (c in fx.list("leaving").map { it.jsonObject }) {
            assertEquals(c.text("expected"), leavingText(DeployEnv(leaves = read(c.getValue("leaves")))))
        }
    }

    @Test fun versionsSharedCases() {
        codexZone = ZoneId.of("Europe/Oslo")
        val fx = goingLive()
        val (now, main) = isoMillis(fx.text("now")) to fx.text("main")
        val c = fx.getValue("versions").jsonObject
        val env = read<DeployEnv>(c.getValue("env"))
        assertEquals(c.text("short"), runsShort(env, main, now))
        val want = c.list("expected").map { it.jsonObject }.map { v ->
            listOf(v.text("when"), v.text("by"), v.text("now"), v.text("back"))
        }
        val got = versionsAt(env, main, now).map { listOf(it.at, it.by, "${it.now}", "${it.back}") }
        assertEquals(want, got)
        val ask = fx.getValue("takenAsk").jsonObject
        val taken = DeployTaken(changes = (ask["changes"] as JsonArray).map { DeployChange(it.jsonPrimitive.content) })
        assertEquals(ask.text("expected"), takenAsk(DeployEnv(words = ask.text("words")), taken))
    }

    @Test fun deployAnywaySharedCases() {
        for (c in goingLive().list("anyway").map { it.jsonObject }) {
            val flag = { name: String -> c.getValue(name).jsonPrimitive.boolean }
            val env = DeployEnv(
                "p",
                deployed = DeployRecord(sha = "old"),
                behind = c.getValue("behind").jsonPrimitive.int,
                running = if (flag("running")) DeployRunning() else null
            )
            val checks = DeployChecks(read<ChecksState>(JsonPrimitive(c.text("checks"))))
            val s = DeployStatus(
                head = DeployHead("new", "main"),
                envs = listOf(env),
                live = DeployLive("p", checks = checks),
                asOf = if (flag("offline")) "2026-01-14T09:12:00Z" else null
            )
            assertEquals(c.text("name"), flag("expected"), canGoAnyway(s))
        }
    }
}
