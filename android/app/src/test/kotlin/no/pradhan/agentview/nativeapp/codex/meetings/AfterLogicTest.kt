package no.pradhan.agentview.nativeapp.codex.meetings

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.meetings.after.Approve
import no.pradhan.agentview.nativeapp.codex.meetings.after.Look
import no.pradhan.agentview.nativeapp.codex.meetings.after.Someone
import no.pradhan.agentview.nativeapp.codex.meetings.after.afterWords
import no.pradhan.agentview.nativeapp.codex.meetings.after.approveLine
import no.pradhan.agentview.nativeapp.codex.meetings.after.asksRoom
import no.pradhan.agentview.nativeapp.codex.meetings.after.foldAt
import no.pradhan.agentview.nativeapp.codex.meetings.after.giveMessage
import no.pradhan.agentview.nativeapp.codex.meetings.after.givePatch
import no.pradhan.agentview.nativeapp.codex.meetings.after.isOver
import no.pradhan.agentview.nativeapp.codex.meetings.after.isUntold
import no.pradhan.agentview.nativeapp.codex.meetings.after.lastToApprove
import no.pradhan.agentview.nativeapp.codex.meetings.after.missingSummary
import no.pradhan.agentview.nativeapp.codex.meetings.after.summaryBlocks
import no.pradhan.agentview.nativeapp.codex.meetings.after.toldPatch
import no.pradhan.agentview.nativeapp.codex.meetings.after.untoldLine
import no.pradhan.agentview.nativeapp.codex.meetings.after.whoFirst
import no.pradhan.agentview.nativeapp.codex.meetings.after.whoNamed
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture
import no.pradhan.agentview.nativeapp.codex.toJson
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import java.io.File
import java.time.LocalDateTime

// Runs shared/fixtures/after-meeting.json, as the Mac does.
class AfterLogicTest {
    private val f = Json.parseToJsonElement(File("../../shared/fixtures/after-meeting.json").readText()).jsonObject

    @Before fun zone() {
        codexZone = HomeFixture.zone
    }

    private fun cases(k: String) = f.getValue(k).jsonArray.map { it.jsonObject }

    private fun JsonObject.s(k: String) = getValue(k).jsonPrimitive.content

    private fun JsonObject.maybe(k: String) = this[k]?.jsonPrimitive?.contentOrNull

    private fun JsonObject.yes(k: String) = getValue(k).jsonPrimitive.boolean

    private fun JsonObject.n(k: String) = getValue(k).jsonPrimitive.int

    private fun strings(v: JsonElement?) = v!!.jsonArray.map { it.jsonPrimitive.content }

    private fun at(text: String) = LocalDateTime.parse(text).atZone(codexZone).toInstant().toEpochMilli()

    private fun row(table: String, o: JsonObject): Row {
        val times = setOf("starts_at", "ends_at", "at")
        val fields = o.mapValues { (k, v) -> if (k in times) toJson(at(v.jsonPrimitive.content)) else v }
        return Row(table, o.s("id"), o.s("profile"), f = fields)
    }

    private fun meetingIn(c: JsonObject) = row("meetings", c.getValue("meeting").jsonObject)

    private fun rows(v: JsonElement?, table: String = "items") = v!!.jsonArray.map { row(table, it.jsonObject) }

    private val now by lazy { at(f.s("now")) }
    private val meetings by lazy { rows(f["meetings"], "meetings") }
    private val items by lazy { rows(f["items"]) }

    @Test fun whichPageAMeetingHas() {
        for (c in cases("states")) {
            val m = meetingIn(c)
            assertEquals(c.s("name"), c.s("state"), meetingState(m, now).name.lowercase())
            assertEquals(c.s("name"), c.yes("over"), isOver(m, now))
        }
    }

    @Test fun wordsButtonsAndLines() {
        for (c in cases("words")) {
            val got = afterWords(meetingIn(c), rows(c["actions"]), c.n("links")).map { it.label }
            assertEquals(c.s("name"), strings(c["out"]), got)
        }
        for (c in cases("buttons")) {
            assertEquals("$c", c.maybe("out"), Approve.of(c.n("tasks"), c.n("ticked"), c.yes("own"))?.label)
        }
        for (c in cases("lines")) {
            assertEquals("$c", c.maybe("out"), approveLine(row("items", c.getValue("task").jsonObject), now))
        }
    }

    @Test fun whyThereIsNoSummary() {
        for (c in cases("missing")) {
            val look = when (c.maybe("look")) {
                "recording" -> Look.Recording
                "notes" -> Look.Notes
                else -> null
            }
            val got = missingSummary(meetingIn(c), look, c.yes("nothing"), c.yes("notes"))
            val out = c.getValue("out").jsonObject
            assertEquals(c.s("name"), out.s("line"), got.line)
            assertEquals(c.s("name"), strings(out["presses"]), got.presses.map { it.label })
            assertEquals(c.s("name"), out.yes("failed") to out.yes("led"), got.failed to got.led)
        }
        for (c in cases("room")) {
            val m = meetingIn(c)
            val out = c.getValue("out").jsonArray.map { it.jsonPrimitive.boolean }
            assertEquals(c.s("name"), out, listOf(asksRoom(m, now), roomLeftOpen(m, now)))
        }
    }

    private fun people(v: JsonElement?) =
        v!!.jsonArray.map { Someone(it.jsonArray[0].jsonPrimitive.content, it.jsonArray[1].jsonPrimitive.boolean) }

    @Test fun whoATaskCanGoTo() {
        for (c in cases("first")) {
            val m = meetings.first { it.id == c.s("meeting") }
            assertEquals(people(c["out"]), whoFirst(m, meetings, now))
        }
        for (c in cases("named")) {
            val m = meetings.first { it.id == c.s("meeting") }
            val got = whoNamed(c.s("typed"), m, meetings, items)
            assertEquals(c.s("typed"), people(c["out"]), got)
        }
    }

    private fun Row.with(patch: Map<String, Any?>) = copy(f = f + patch.mapValues { toJson(it.value) })

    @Test fun aGivenTaskWaitsForItsMessage() {
        for (c in cases("given")) {
            val task = row("items", c.getValue("task").jsonObject)
            val given = task.with(givePatch(task, c.s("who")))
            assertEquals(c.maybe("tags"), given.tags)
            assertEquals(true, isUntold(given))
            assertEquals(c.s("message"), giveMessage(given, meetingIn(c), now))
            assertEquals(c.s("line"), untoldLine(given))
            val told = given.with(toldPatch(given))
            assertEquals(c.maybe("told"), told.tags)
            assertEquals(false, isUntold(told))
        }
    }

    @Test fun theSentencesOfASummary() {
        for (c in cases("summaries")) {
            val got = summaryBlocks(c.s("text"))
            val want = c.getValue("blocks").jsonArray.map { it.jsonObject }
            val lines = got.map { it.kind.name.lowercase() to it.text }
            assertEquals(c.s("name"), want.map { it.s("kind") to it.s("text") }, lines)
            val bold = got.map { b -> b.bold.map { b.text.substring(it) } }
            assertEquals(c.s("name"), want.map { strings(it["bold"]) }, bold)
            val said = got.map { b -> b.sentences.map { b.text.substring(it) } }
            assertEquals(c.s("name"), want.map { strings(it["sentences"]) }, said)
        }
        for (c in cases("folds")) {
            assertEquals("$c", c.getValue("out").jsonPrimitive.intOrNull, foldAt(summaryBlocks(c.s("text"))))
        }
    }

    @Test fun theFollowUpAndTheKind() {
        for (c in cases("followUps")) {
            assertEquals(c.s("name"), c.s("out"), followUpText(meetingIn(c), rows(c["actions"])))
        }
        for (c in cases("kinds")) {
            assertEquals(c.s("name"), c.s("out"), templateFor(meetingIn(c), rows(c["series"], "meetings")))
        }
    }

    @Test fun theLastTwoWithTasksToApprove() {
        val out = f.getValue("approve").jsonObject
        val (two, more) = lastToApprove(meetings, items, now)
        assertEquals(strings(out["ids"]) to out.yes("more"), two.map { it.id } to more)
    }
}
