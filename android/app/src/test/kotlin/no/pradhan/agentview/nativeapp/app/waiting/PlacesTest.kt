package no.pradhan.agentview.nativeapp.app.waiting

import kotlinx.serialization.builtins.nullable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.app.KeptAnswer
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.NoticeAsk
import no.pradhan.agentview.nativeapp.app.NoticeKind
import no.pradhan.agentview.nativeapp.app.NoticeOp
import no.pradhan.agentview.nativeapp.net.ChatRun
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.LiveRun
import no.pradhan.agentview.nativeapp.net.Round
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

private const val STUDIO = "http://100.64.0.1:7777"
private const val LAPTOP = "http://100.64.0.2:7777"

class PlacesTest {
    private fun chat(n: Int, mac: String = STUDIO): WaitingChat {
        val asks = Notice(NoticeKind.Approval, "c$n", "", "Which $n?", chat = "Chat $n", waits = "q$n")
        val from = asks.copy(origin = mac, mac = if (mac == LAPTOP) "Laptop" else "Studio")
        return WaitingChat(from, listOf("q$n"), n.toLong())
    }

    private fun says(places: Map<Int, Place>) = places.values.map { it.text }

    @Test fun theLineReadsTheSameAsOnTheMac() {
        fun JsonElement.text(key: String) = jsonObject.getValue(key).jsonPrimitive.content
        for (c in Json.parseToJsonElement(File("../../shared/fixtures/waiting-line.json").readText()).jsonArray) {
            val titles = c.jsonObject.getValue("titles").jsonArray.map { it.jsonPrimitive.content }
            val kept = c.jsonObject["kept"]?.jsonArray.orEmpty().map { KeptFor(it.text("title"), it.text("mac")) }
            assertEquals(c.text("name"), c.text("expected"), othersLine(titles, kept))
        }
    }

    @Test fun howItWasAnsweredReadsTheSameAsOnTheMac() {
        for (c in Json.parseToJsonElement(File("../../shared/fixtures/answered-by.json").readText()).jsonArray) {
            val case = c.jsonObject
            val how = Json.decodeFromJsonElement(Answered.serializer().nullable, case.getValue("answered"))
            assertEquals(case.getValue("expected").jsonPrimitive.content, answeredBy(how))
        }
    }

    @Test fun oneTwoAndEightChatsGiveOneTwoAndTwo() {
        assertEquals(listOf("Which 1?"), says(placesOf(listOf(chat(1)))))
        assertEquals(listOf("Which 1?", "Chat 2 waits too"), says(placesOf(listOf(chat(2), chat(1)))))
        val eight = placesOf((1..8).map { chat(it) })
        assertEquals(listOf("Which 1?", "7 more chats wait: Chat 2, Chat 3, Chat 4 and 4 more"), says(eight))
        assertEquals("Chat 1, on Studio", eight.getValue(FIRST_PLACE).title)
        assertEquals(7, eight.getValue(LINE_PLACE).count)
    }

    @Test fun aChatOnAMacThatAnswersGoesBeforeAnAnswerThatIsKept() {
        val kept = KeptAnswer("k", chat(1, LAPTOP).notice, NoticeOp.ALLOW, "", 1)
        assertEquals(listOf("Your answer has not arrived"), says(placesOf(emptyList(), listOf(kept))))
        val line = "Your answer to Chat 1 waits for Laptop"
        assertEquals(listOf("Which 3?", line), says(placesOf(listOf(chat(3)), listOf(kept))))
        // Another chat on the Mac that is away can wait.
        val same = placesOf(listOf(chat(2, LAPTOP)), listOf(kept))
        assertEquals(listOf("Your answer has not arrived", "Chat 2 waits too"), says(same))
    }

    @Test fun aRequestThatDoesNotShowWholeSaysOnlyWhatItDoes() {
        val ask = chat(1).notice.copy(ask = NoticeAsk.Permission, title = "Change?", body = "Change 6 files")
        val names = ask.copy(detail = "Change 6 files\na.ts\nb.ts")
        assertEquals("Change 6 files\na.ts\nb.ts", askWords(names).second)
        assertEquals("Change 6 files. Open to see all of it", askWords(names.copy(cut = true)).second)
    }

    @Test fun anotherMacKeepsItsChatsOnlyWhenItPushesHere() {
        val both = WaitingState(listOf(chat(1), chat(2, LAPTOP)))
        fun ids(s: WaitingState) = s.chats.map { it.ask }.sorted()
        assertEquals(listOf("q1", "q3"), ids(both.heard(LAPTOP, listOf(chat(3, LAPTOP)), { it == STUDIO }, 0)))
        assertEquals(listOf("q3"), ids(both.heard(LAPTOP, listOf(chat(3, LAPTOP)), { false }, 0)))
        assertEquals(listOf("q2"), ids(both.onlyOf(LAPTOP) { false }))
    }

    @Test fun whatWaitsHasTheNamesOfTheMac() {
        val live = listOf(
            LiveChat("a", "Asks", pending = 1, asks = listOf("p1"), lastActive = 4),
            LiveChat("b", "Builds", run = LiveRun("r", "build", needsYou = true), lastActive = 3),
            LiveChat("m", "Muted", pending = 1, asks = listOf("p2"), sessionId = "s"),
            LiveChat("n", "Night", pending = 1, quiet = 1, lastActive = 2)
        )
        val rounds = listOf(Round(at = 5, outcome = "question"), Round(at = 6, outcome = "done"))
        val run = ChatRun("r", "build", chatId = "b", needsYou = true, engine = true, rounds = rounds)
        val closed = ChatRun("j", "job", chatId = "gone", needsYou = true, round = 2, startedAt = 1)
        fun asks(r: ChatRun, at: Long) = waitsOf(live, listOf(r, closed), setOf("s"), at).map { it.asks.single() }
        assertEquals(listOf("run:j:2", "run:r:5", "p1"), asks(run, 10))
        // Before its stop time a build says nothing.
        assertEquals(listOf("run:j:2", "p1"), asks(run.copy(until = 20), 10))
        assertEquals(listOf("run:j:2", "run:r:5", "p1"), asks(run.copy(until = 20), 20))
    }
}
