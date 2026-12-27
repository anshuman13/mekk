package no.pradhan.agentview.nativeapp.codex.thread

import no.pradhan.agentview.nativeapp.codex.PERSONAL
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.WORK
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture.at
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture.item
import no.pradhan.agentview.nativeapp.codex.setup.SetupRow
import no.pradhan.agentview.nativeapp.codex.toJson
import no.pradhan.agentview.nativeapp.net.protocolJson
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import java.time.ZoneId

class BriefTest {
    private lateinit var zone: ZoneId
    private val morning = at("08:31")

    @Before fun fixZone() {
        zone = codexZone
        codexZone = HomeFixture.zone
    }

    @After fun restoreZone() {
        codexZone = zone
    }

    private fun line(key: String, n: Int, more: String = "") =
        """{"section":"tasks","key":"$key","n":$n,"title":"$key","why":"It is due today."$more}"""

    private fun brief(vararg lines: String, profile: String = WORK) = Row(
        "briefs",
        "morning:22",
        profile,
        f = mapOf(
            "kind" to "morning",
            "rows" to lines.joinToString(",", "[", "]"),
            "from_at" to at("00:00"),
            "to_at" to at("08:00")
        ).mapValues { toJson(it.value) }
    )

    private val slot = at("14:00") to at("15:30")
    private val plan = item("plan", "Write the rollout plan", "at" to at("09:00"))
    private val planLine = line("task:work:plan", 0, ""","slot":[${slot.first},${slot.second}]""")
    private val chats = listOf("c1" to "Online booking", "c2" to "Gift cards").map { (id, title) ->
        HomeFixture.login.copy(id, title, "/repo/bike-shop", request = null, lastActive = at("02:00"))
    }
    private val chatLines = listOf("c2", "c1").mapIndexed { i, id -> line("chat:$id", i + 1, ""","chats":["$id"]""") }
    private val work = brief(planLine, *chatLines.toTypedArray())
    private val rows = CardRows(chats, listOf(plan), emptyList(), listOf(work))

    private fun front(r: CardRows, around: Around = Around()) = frontOf(r, null, morning, around = around)
    private fun labels(card: Card) = buttonsOf(card, readOnly = false).map { labelsOf(card)[it] ?: it.label }
    private fun cards(r: CardRows) = cardsNow(r, null, morning, emptySet(), emptyMap())

    @Test fun aTaskOfTheBriefIsACardUntilItsTimeIsKept() {
        val card = front(rows)!!
        assertEquals("It is due today.", sentenceOf(card, morning) { null })
        val words = CardWords("Write the rollout plan", "Your task")
        assertEquals(words, cardWords(card, morning, false) { null })
        assertEquals(listOf("Later", "Open", "Keep 14:00 for it"), labels(card))
        assertEquals(listOf("Later", "Open"), labels(frontOf(rows, null, slot.first)!!))
        fun with(vararg f: Pair<String, Any?>) = front(rows.copy(items = listOf(item("plan", "a", *f))))?.key
        assertEquals("chat:c2", with("at" to slot.first))
        assertEquals("chat:c2", with("at" to at("09:00", 23)))
        assertEquals("chat:c2", with("at" to at("09:00"), "snoozed_until" to at("10:00")))
        assertEquals("chat:c2", with("at" to at("09:00"), "status" to "done"))
        // Only the brief makes a task a card.
        assertNull(front(rows.copy(chats = emptyList(), briefs = emptyList())))
    }

    @Test fun eachChatOfTheBriefHasItsPlace() {
        val left = rows.copy(items = emptyList())
        assertEquals("chat:c2", front(left)?.key)
        assertEquals("chat:c1", front(left.copy(chats = chats.take(1)))?.key)
    }

    // What GET /api/waiting/others answers (server/src/integrations/waiting/card.ts).
    private val told = """{"rows":[{"chat":"w","title":"Winter prices","mac":"Studio","from":"http://studio:7777",
        "row":"r","request":"p1","head":"Winter prices needs you","text":"On Studio. Can it run this command?",
        "detail":"bun scripts/prices.ts --dry","code":true,
        "buttons":[{"id":"deny","label":"Deny"},{"id":"allow","label":"Allow"}]}],
        "failed":[{"chat":"s","title":"Stock import","mac":"Laptop","line":"The connection was lost","at":${at(
        "02:14"
    )}}],
        "built":[{"chat":"b","run":"9","title":"Online booking","mac":"Studio","from":"http://studio:7777",
        "line":"Five screens to look at.","at":${at("04:00")}}]}"""

    @Test fun chatsOfOtherMacsAndWhatEndedAreCardsOfTheBrief() {
        val lines = listOf("chat:w", "failed:s", "built:9").mapIndexed { i, key -> line(key, i) }.toTypedArray()
        val elsewhere = protocolJson.decodeFromString(Elsewhere.serializer(), told)
        val all = CardRows(emptyList(), emptyList(), emptyList(), listOf(brief(*lines)), elsewhere)
        val (other, failed, built) = cards(all)
        assertEquals(other, front(all))
        assertEquals("Winter prices needs you.", sentenceOf(other, morning) { null })
        val words = CardWords("Can it run this command?", "On Studio", "bun scripts/prices.ts --dry")
        assertEquals(words, cardWords(other, morning, false) { null })
        assertEquals(listOf("Later", "Deny", "Allow"), labels(other))
        assertEquals(listOf(Press.Later, Press.OpenChat), buttonsOf(other, readOnly = true))
        val why = "Stock import failed. It stopped at 02:14. The connection was lost."
        assertEquals(why, sentenceOf(failed, morning) { null })
        assertEquals("Online booking is built. Five screens to look at.", sentenceOf(built, morning) { null })
        assertEquals(listOf("Later", "Look at the first"), labels(built))
        assertEquals("failed:s", front(all, Around(away = mapOf("chat:w" to morning + 1)))?.key)
        assertEquals(BriefView.Loading, briefView(all.copy(elsewhere = null), emptyList(), null, morning, false))
    }

    @Test fun aQuestionOnAnotherMacHasItsAnswersWhenTheyFit() {
        fun asks(vararg picks: String) = Card.Other(
            OtherChat(
                "g", "Gift cards", "Studio", "http://studio:7777", "r", "q1", "Gift cards has a question",
                "On Studio. Should a gift card expire?",
                buttons = picks.mapIndexed { i, label -> CardButton("pick:$i", label) }.reversed()
            )
        )
        val card = asks("After 2 years", "Never")
        assertEquals("Gift cards has a question. On Studio. Should a gift card expire?", sentenceOf(card, 0) { null })
        assertNull(cardWords(card, 0, false) { null })
        assertEquals(listOf("Later", "Never", "After 2 years"), labels(card))
        assertEquals("pick:0", card.chat.presses(false)[Press.Pick]?.id)
        assertEquals(listOf("Later", "Open chat"), labels(asks("a", "b", "c")))
    }

    @Test fun whatWasTappedInTheBriefIsOnTop() {
        assertEquals("chat:c1", front(rows, Around(chosen = "chat:c1"))?.key)
        assertEquals("task:work:plan", front(rows, Around(chosen = "gone"))?.key)
    }

    @Test fun theSheetHasWhatStillWaits() {
        fun view(r: CardRows, loading: Boolean = false) = briefView(r, cards(r), null, morning, loading)
        val things = view(rows) as BriefView.Things
        assertEquals(listOf("task:work:plan", "chat:c2", "chat:c1"), things.lines.map { it.key })
        val one = rows.copy(chats = chats.take(1), items = emptyList())
        val left = (view(one) as BriefView.Things).lines.single()
        assertEquals("chat:c1", left.key)
        val none = rows.copy(chats = emptyList(), items = emptyList())
        assertEquals(BriefView.Quiet("Nothing waits for you."), view(none))
        assertEquals(BriefView.Failed, view(none.copy(briefs = emptyList())))
        assertEquals(BriefView.Loading, view(none.copy(briefs = emptyList()), loading = true))
        val broken = work.copy(f = work.f + ("rows" to toJson("not json")))
        assertEquals(BriefView.Failed, view(none.copy(briefs = listOf(broken))))
    }

    @Test fun theSheetSaysWhatCouldNotBeRead() {
        val calendar = SetupRow("scan:calendar:work", "expired", "The work calendar needs you to sign in")
        val missing = "A meeting made since then is missing here."
        val read = "Your work calendar was last read yesterday at 17:00."
        assertEquals(read to missing, notRead(Card.Broken(calendar, at("17:00", 21)), morning))
        val slack = SetupRow("scan:slack", "failing", "The Slack scan failed: no answer")
        assertEquals("The Slack scan failed." to "No answer.", notRead(Card.Broken(slack), morning))
    }

    @Test fun onlyADayWithABriefOpensWithTheGreeting() {
        val early = newQuestion("Is it raining?", PERSONAL, at("07:00"), "early")
        val before = newQuestion("When is the training?", WORK, at("14:00", 21), "before")
        val home = brief(profile = PERSONAL)
        val slack = work.copy(id = "slack", f = work.f + ("kind" to toJson("slack")))
        val all = threadOf(listOf(early, before), emptyList(), null, listOf(work, home, slack))
        assertEquals(listOf("before", "morning:22", "early"), all.map { it.row.id })
        assertEquals(listOf(true, true, false), all.map { it.opensDay })
        assertEquals("Today 08:00", dayLine(all[1].at, morning))
        assertEquals(listOf(work, home), all[1].briefs)
        assertEquals(listOf("before", "early"), threadOf(listOf(early, before), emptyList(), null).map { it.row.id })
    }
}
