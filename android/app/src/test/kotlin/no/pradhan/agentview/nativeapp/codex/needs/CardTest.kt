package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.runtime.mutableStateOf
import io.github.anshuman13.tilework.ButtonVariant
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import no.pradhan.agentview.nativeapp.codex.CodexStore
import no.pradhan.agentview.nativeapp.codex.FakeRemote
import no.pradhan.agentview.nativeapp.codex.HOUR_MS
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.ReplyDesk
import no.pradhan.agentview.nativeapp.codex.ReplyEdit
import no.pradhan.agentview.nativeapp.codex.ReplyOps
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.SendWait
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.Unsaved
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.overview.FullAccounts
import no.pradhan.agentview.nativeapp.codex.overview.FullWait
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture.at
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture.meeting
import no.pradhan.agentview.nativeapp.codex.overview.HomeFixture.now
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.needOf
import no.pradhan.agentview.nativeapp.codex.setup.SetupRow
import no.pradhan.agentview.nativeapp.codex.thread.Opens
import no.pradhan.agentview.nativeapp.net.FakeKv
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.Writes
import no.pradhan.agentview.nativeapp.sessions.RowAsk
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.time.ZoneId
import kotlin.coroutines.EmptyCoroutineContext

@OptIn(ExperimentalCoroutinesApi::class)
class CardTest {
    private lateinit var zone: ZoneId

    @Before fun fixZone() {
        zone = codexZone
        codexZone = HomeFixture.zone
    }

    @After fun restoreZone() {
        codexZone = zone
    }

    private val checkout = HomeFixture.login.copy(id = "checkout", title = "Gift card checkout", request = null)
    private val badges = HomeFixture.item(
        "badges",
        "Order badges for the new shops",
        "status" to "suggested",
        "meeting_id" to "sync"
    )

    private fun chat(c: LiveChat): Card = Card.Waits(Need.Chat(c))
    private fun task(r: Row): Card = Card.Waits(needOf(r))
    private fun labels(card: Card, readOnly: Boolean = false, editing: Boolean = false) =
        buttonsOf(card, readOnly, editing).map { it.label }

    private fun first(
        items: List<Row> = emptyList(),
        chats: List<LiveChat> = emptyList(),
        around: Around = Around()
    ) = needsOf(CardRows(chats, items, emptyList()), null, now, around).firstOrNull()

    @Test fun aReplyYouMustDecideIsNotTheFilledButton() {
        assertEquals(listOf("Change", "Send"), labels(task(HomeFixture.rollout)))
        assertEquals(listOf("Cancel", "Send"), labels(task(HomeFixture.rollout), editing = true))
        val decide = HomeFixture.ask("n", "Can we wait?", "Ada · DM", 1, "draft" to "On it", "tags" to "needs-you")
        assertEquals(listOf("Send", "Change"), labels(task(decide)))
    }

    @Test fun anAskWithoutADraftCanBeAnswered() {
        assertEquals(listOf("Write a reply"), labels(task(HomeFixture.room)))
        val nowhere = HomeFixture.item("n", "Call me", "source" to "slack", "people" to "Ada · DM")
        assertEquals(listOf("Open task"), labels(task(nowhere)))
    }

    private val pick = checkout.copy(
        request = Json.parseToJsonElement(
            """{"kind":"question","id":"q1","questions":[{"question":"Should a gift card expire?",""" +
                """"header":"Expiry","multiSelect":false,"options":[{"label":"After 2 years"},{"label":"Never"}]}]}"""
        ).jsonObject
    )

    @Test fun aQuestionIsAnsweredHereAndNotWithReadonly() {
        assertEquals(listOf(Press.OpenChat, Press.Write), buttonsOf(chat(pick), readOnly = false))
        assertEquals(listOf(Press.OpenChat), buttonsOf(chat(pick), readOnly = true))
        assertEquals(listOf(Press.OpenChat), buttonsOf(chat(checkout), readOnly = false))
        assertEquals(listOf(Press.Deny, Press.Allow), buttonsOf(chat(permission), readOnly = false))
    }

    private val calendar = SetupRow("scan:calendar:work", "expired", "The work calendar needs you to sign in")

    @Test fun fullAccountsComeFirstThenWhatBroke() {
        val full = FullAccounts(at("16:40"), 2, listOf(FullWait("New messages in Slack", since = at("15:05"))))
        val around = Around(full, listOf(Card.Broken(calendar)))
        val all = needsOf(CardRows(emptyList(), listOf(HomeFixture.rollout), emptyList()), null, now, around)
        assertEquals(listOf("full", "setup:scan:calendar:work", "task:work:rollout"), all.map { it.key })
    }

    @Test fun aChatOrConnectionIsPutOffOnThisPhoneWithUndo() = runTest {
        val d = Desk(this)
        val card = Card.Broken(calendar)
        d.does.putOff(card, at("17:00"))
        assertEquals("The calendar comes back at 17:00", d.notes.single().first)
        fun top() = first(around = Around(broken = listOf(card), away = d.log.away))
        assertNull(top())
        d.notes.single().second!!()
        assertEquals(card, top())
        d.does.putOff(chat(checkout), at("08:00", 23))
        assertEquals("Gift card checkout comes back tomorrow at 08:00", d.notes.last().first)
        assertNull(first(chats = listOf(checkout), around = Around(away = d.log.away)))
    }

    @Test fun theLastButtonIsTheOneFilled() {
        for (n in 1..3) {
            val filled = (0 until n).filter { variantOf(it, n) == ButtonVariant.Filled }
            assertEquals(listOf(n - 1), filled)
        }
    }

    @Test fun aSessionComesFirstThenAReplyThatIsReady() {
        val items = listOf(HomeFixture.badges, HomeFixture.room, HomeFixture.rollout)
        val all = needsOf(CardRows(listOf(HomeFixture.login), items, emptyList()), null, now)
        assertEquals(listOf("chat:login", "task:work:rollout", "task:work:room"), all.map { it.key }.take(3))
    }

    // A chat is put off on this phone only.
    @Test fun aChatIsPutOffWithUndo() = runTest {
        val d = Desk(this)
        d.does.putOff(Card.Waits(Need.Chat(HomeFixture.login)), at("17:00"))
        assertEquals("${HomeFixture.login.title} comes back at 17:00", d.notes.single().first)
        assertEquals(setOf("chat:login"), d.log.away.keys)
        d.notes.single().second!!()
        assertEquals(emptySet<String>(), d.log.away.keys)
    }

    private val permission = HomeFixture.login.copy(
        request = Json.parseToJsonElement(
            """{"kind":"permission","id":"p1","toolName":"Bash","title":"Run the tests?",""" +
                """"input":{"command":"bun test"}}"""
        ).jsonObject
    )

    private inner class Desk(scope: TestScope) {
        val remote = FakeRemote()
        val seen = mutableListOf<String>()
        val notes = mutableListOf<Pair<String, (() -> Unit)?>>()
        val store = CodexStore(scope, { _, _ -> "{}" }, { "{}" }, { true }, {}, { now }, EmptyCoroutineContext)
        val log = CardLog(FakeKv())
        private val opens = object : CardOpens {
            override fun open(to: Opens) { seen += "open" }
            override fun chat(id: String, mac: String?, run: String) { seen += "chat:$id${mac.orEmpty()}$run" }
            override fun page(route: String) { seen += "page:$route" }
            override fun retry() { seen += "retry" }
        }
        val does = CardDoes(
            log,
            opens,
            TaskActions(store, { text, undo -> notes += text to undo }, { now }),
            ReplyOps(remote, Writes(scope, { false }, {}), store, { _, _ -> }),
            { ask: RowAsk, allow -> seen += "${ask.id}:$allow" },
            { chat, option -> seen += "${chat.id}:$option" },
            { chat, button -> seen += "${chat.request}:${button.id}" },
            { now }
        )

        private val waits = ReplyDesk(SendWait(scope), DraftChange(scope, store, { true }, { _, _, _ -> "{}" }))

        fun reply(r: Row) =
            ReplyEdit(HeldField(store, Unsaved(FakeKv()), r, "draft"), mutableStateOf(false), waits, r.key)
        fun row(r: Row) = store.state.value.items.single { it.id == r.id }
    }

    @Test fun aFinishedBuildOpensItsPageAndAFailedChatTheChat() = runTest {
        val d = Desk(this)
        val end = Ending("c", "Online booking", from = "@studio")
        d.does.press(Press.Look, Card.Built(end.copy(run = "#r")))
        d.does.press(Press.OpenChat, Card.Failed(end))
        assertEquals(listOf("chat:c@studio#r", "chat:c@studio"), d.seen)
    }

    @Test fun whatWentWrongIsSaidOnThePageAndElsewhereAtTheFoot() {
        val last = LastDone { now }
        assertFalse(last.wrong("Slack is away", HomeFixture.rollout))
        var undone = 0
        last.say("Order the labels is done", { undone++ })
        last.takeBack()
        assertEquals(1 to null, undone to last.line)
        last.open = true
        assertTrue(last.wrong("Slack is away", HomeFixture.rollout))
        assertEquals("Ada: Slack is away", last.line?.text)
    }

    // Undo brings the tasks and the meeting back.
    @Test fun onlyTheTickedActionsOfAMeetingBecomeTasks() = runTest {
        val d = Desk(this)
        val other = HomeFixture.item("other", "Paint the door", "status" to "suggested", "meeting_id" to "sync")
        listOf(badges, other).forEach { d.store.add(it) }
        val over = meeting("sync", "Weekly sync", now - HOUR_MS, now - MINUTE_MS)
        val card = Card.After(over, listOf(badges, other))
        d.does.press(Press.AddThese, card, picked = setOf(badges.key))
        assertEquals("open" to "dismissed", d.row(badges).status to d.row(other).status)
        assertEquals(setOf(over.key), d.log.said)
        d.notes.single().second!!()
        assertEquals("suggested" to "suggested", d.row(badges).status to d.row(other).status)
        assertEquals(emptySet<String>(), d.log.said)
    }

    @Test fun onlySendPostsAReply() = runTest {
        val rows = listOf(HomeFixture.rollout, HomeFixture.room, HomeFixture.badges)
        val cards = rows.map(::task) + listOf(chat(permission), chat(checkout))
        for (press in Press.entries - Press.Send) {
            val d = Desk(this)
            rows.forEach { d.store.add(it) }
            cards.forEach { card ->
                d.does.openCard(card)
                d.does.press(press, card, ((card as? Card.Waits)?.need as? Need.Ask)?.let { d.reply(it.row) })
            }
            advanceUntilIdle()
            assertEquals(press.name, emptyList<String>(), d.remote.calls)
        }
        val d = Desk(this)
        d.store.add(HomeFixture.rollout)
        val reply = d.reply(HomeFixture.rollout)
        d.does.press(Press.Send, task(HomeFixture.rollout), reply)
        // A second tap while it is sent does nothing.
        d.does.press(Press.Send, task(HomeFixture.rollout), reply)
        advanceUntilIdle()
        assertEquals(listOf("send:rollout:false:${HomeFixture.rollout.draft}"), d.remote.calls)
    }

    @Test fun anEditedReplyGoesOutAsItWasTyped() = runTest {
        val d = Desk(this)
        d.store.add(HomeFixture.rollout)
        val card = task(HomeFixture.rollout)
        val reply = d.reply(HomeFixture.rollout)
        d.does.press(Press.Edit, card, reply)
        assertTrue(reply.editing)
        reply.field.type("Yes, Monday 18 January")
        d.does.press(Press.Send, card, reply)
        advanceUntilIdle()
        assertEquals(listOf("send:rollout:true:Yes, Monday 18 January"), d.remote.calls)
    }

    @Test fun laterPutsTheItemOffAndTheNextOneComes() = runTest {
        val d = Desk(this)
        val rows = listOf(HomeFixture.rollout, HomeFixture.badges)
        rows.forEach { d.store.add(it) }
        d.does.putOff(task(HomeFixture.rollout), at("17:05"))
        assertEquals("Ada comes back at 17:05", d.notes.last().first)
        assertEquals(at("17:05"), d.row(HomeFixture.rollout).snoozedUntil)
        assertEquals("task:work:badges", first(d.store.state.value.items)?.key)
        d.does.putOff(task(HomeFixture.badges), at("08:00", 23))
        assertEquals("suggested", d.row(HomeFixture.badges).status)
        assertNull(first(d.store.state.value.items))
        d.notes.first().second!!()
        assertEquals("task:work:rollout", first(d.store.state.value.items)?.key)
    }

    @Test fun theOtherButtonsDoWhatTheySay() = runTest {
        val d = Desk(this)
        d.store.add(HomeFixture.badges)
        d.does.press(Press.Add, task(HomeFixture.badges))
        assertEquals("open", d.row(HomeFixture.badges).status)
        d.does.press(Press.NotMine, task(HomeFixture.badges))
        assertEquals("dismissed", d.row(HomeFixture.badges).status)
        d.does.press(Press.Allow, chat(permission))
        d.does.press(Press.Deny, chat(permission))
        d.does.press(Press.OpenChat, chat(checkout))
        assertEquals(listOf("p1:true", "p1:false", "chat:checkout"), d.seen)
    }
}
