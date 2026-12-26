package no.pradhan.agentview.nativeapp.app.away

import android.content.Context
import android.os.Looper
import kotlinx.coroutines.runBlocking
import no.pradhan.agentview.nativeapp.app.KnownMac
import no.pradhan.agentview.nativeapp.app.hub.forgetMac
import no.pradhan.agentview.nativeapp.app.hub.keepMacs
import no.pradhan.agentview.nativeapp.app.hub.knownMacs
import no.pradhan.agentview.nativeapp.app.hub.saveOrigin
import no.pradhan.agentview.nativeapp.app.hub.submit
import no.pradhan.agentview.nativeapp.app.share.sendWaiting
import no.pradhan.agentview.nativeapp.chat.CHAT
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.net.Drafts
import no.pradhan.agentview.nativeapp.net.Outbox
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.net.Queued
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class WaitingTest {
    private val open = mutableListOf<ChatFixture>()
    private val prefs get() = PrefsKeyValue(
        RuntimeEnvironment.getApplication().getSharedPreferences("agentview", Context.MODE_PRIVATE)
    )

    private fun mac(answers: Map<String, String> = emptyMap()) =
        ChatFixture(answers, readOnly = false).also { open += it }

    @After fun close() = open.forEach { it.close() }

    private fun words(mac: ChatFixture) = mac.sent.map { s -> listOf("one", "two").filter { "\"$it\"" in s } }

    @Test fun eachMacGetsOnlyItsOwnAlsoWhileAnotherIsInUse() {
        val laptop = mac()
        val studio = mac()
        val hub = studio.hub
        val (there, here) = laptop.hub.origin.value to hub.origin.value
        studio.show(emptyList())
        hub._connected.value = false
        hub.submit("one", false) {}
        hub.saveOrigin(there)
        hub._connected.value = false
        hub.store.show(CHAT)
        hub.submit("two", false) {}
        assertEquals(listOf(here, there), hub.outbox.items.value.map { it.mac })

        laptop.down = true
        runBlocking { hub.outbox.sendWaiting() }
        assertEquals(listOf(listOf("one")), words(studio))
        assertEquals(listOf(there), hub.outbox.items.value.map { it.mac })
        laptop.down = false
        laptop.sent.clear()
        runBlocking { hub.outbox.sendWaiting() }
        assertEquals(listOf(listOf("two")), words(laptop))
        assertEquals(1, studio.sent.size)
    }

    @Test fun aMacTakenOutOfTheListTakesOnlyItsOwnMessages() {
        val hub = mac().hub
        hub.keepMacs(listOf(KnownMac("Attic", "http://attic.example"), KnownMac("Studio", hub.origin.value)))
        hub.outbox.add(Queued("1", CHAT, "one", mac = "http://attic.example"))
        hub.outbox.add(Queued("2", CHAT, "two", mac = hub.origin.value))
        hub.forgetMac("http://attic.example")
        assertEquals(listOf("2"), hub.outbox.items.value.map { it.id })
        assertEquals(listOf("Studio"), hub.knownMacs().map { it.name })
    }

    @Test fun aRefusedMessageIsBackInItsBoxOnceAlsoWhenTheAppStoppedBetween() {
        val studio = mac()
        studio.show(emptyList())
        val hub = studio.hub
        hub.setDraft(CHAT, "typed since")
        val q = Queued("1", CHAT, "one", mac = hub.origin.value, why = "This chat was closed")
        hub.outbox.add(q)
        hub.giveBackRefused()
        assertEquals("one\ntyped since", Drafts(prefs).get(CHAT))
        assertEquals("Not sent: This chat was closed", hub.notice.value)
        assertTrue(Outbox(prefs).items.value.isEmpty())

        // As it was found when the draft was written and the outbox was not.
        hub.outbox.add(q)
        hub.giveBackRefused()
        assertEquals("one\ntyped since", hub.draft(CHAT))
    }

    @Test fun aMessageThatGotNoAnswerWaitsUnderItsId() {
        val studio = mac()
        studio.show(emptyList())
        studio.cutOff()
        val hub = studio.hub
        var lost = false
        hub.submit("one", false) { lost = true }
        val id = hub.store.state.value.outgoing.single().event.id
        waitFor { hub.outbox.items.value.isNotEmpty() }
        assertEquals(listOf(id), hub.outbox.items.value.map { it.id })
        assertTrue(!lost && hub.store.state.value.outgoing.isEmpty())
    }

    @Test fun aMacOnANewAddressGetsOnlyMessagesOfItsOwnChats() {
        val studio = mac(mapOf("/api/connect" to """{"hasChat":true}"""))
        val other = mac(mapOf("/api/connect" to """{"hasChat":false}"""))
        val hub = studio.hub
        val old = "http://studio.old:7777"
        hub.outbox.add(Queued("1", CHAT, "one", mac = old))
        hub.keepMacs(listOf(KnownMac("Studio", other.hub.origin.value, was = listOf(old))))
        runBlocking { hub.followAddresses() }
        assertEquals(old, hub.outbox.items.value.single().mac)
        hub.keepMacs(listOf(KnownMac("Studio", hub.origin.value, was = listOf(old))))
        runBlocking { hub.followAddresses() }
        assertEquals(hub.origin.value, hub.outbox.items.value.single().mac)
    }

    private fun waitFor(done: () -> Boolean) {
        val end = System.currentTimeMillis() + WAIT_MS
        while (!done() && System.currentTimeMillis() < end) {
            shadowOf(Looper.getMainLooper()).idle()
            Thread.sleep(10)
        }
        assertTrue(done())
    }
}

private const val WAIT_MS = 10_000L
