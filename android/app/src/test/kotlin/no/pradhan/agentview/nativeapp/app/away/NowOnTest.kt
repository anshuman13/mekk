package no.pradhan.agentview.nativeapp.app.away

import android.os.Looper
import androidx.lifecycle.SavedStateHandle
import no.pradhan.agentview.nativeapp.app.CHAT_ROUTE
import no.pradhan.agentview.nativeapp.app.DeepLink
import no.pradhan.agentview.nativeapp.app.History
import no.pradhan.agentview.nativeapp.app.KnownMac
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.hub.follow
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.keepMacs
import no.pradhan.agentview.nativeapp.chat.CHAT
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class NowOnTest {
    private val studio = ChatFixture(readOnly = false)
    private val hub = studio.hub

    @After fun close() = studio.close()

    @Test fun aLinkFromAnotherMacLeadsBackToTheFirstPageAndChat() {
        val (home, laptop) = hub.origin.value to "http://127.0.0.1:1"
        hub.keepMacs(listOf(KnownMac("Studio", home), KnownMac("Laptop", laptop)))
        studio.show(emptyList())
        hub.go(Place(Tab.Sessions.route))
        hub.go(Place(CHAT_ROUTE, CHAT))
        val before = hub.history.value

        hub.follow(DeepLink(chat = "theirs", mac = laptop))
        waitFor { hub.link.value != null }
        assertEquals(laptop, hub.origin.value)
        assertEquals("", hub.store.wanted)
        assertEquals(Tab.Sessions.route, hub.history.value.top.route)

        hub.backToFirst()
        assertEquals(home, hub.origin.value)
        assertEquals(before, hub.history.value)
        assertEquals(CHAT, hub.store.wanted)
        assertNull(hub.nowOn.now.value)
    }

    @Test fun theWayBackIsKeptWhenAndroidStopsTheApp() {
        val saved = SavedStateHandle()
        val to = NowOn("http://studio.example", History(listOf(Place(CHAT_ROUTE, CHAT))), CHAT)
        NowOnKept(saved).set(to)
        assertEquals(to, NowOnKept(SavedStateHandle(mapOf("nowOn" to saved.get<String>("nowOn")))).now.value)
    }

    @Test fun theLineGoesWithTheNextPageUnlessMessagesWait() {
        val chat = Place(CHAT_ROUTE, "theirs")
        val tasks = Place(Tab.Tasks.route)
        val switched = NowOn("http://studio.example", History(), "")
        val there = switched.on(chat, following = false, waits = false)
        assertEquals(chat, there?.at)
        assertEquals(there, there?.on(chat, following = false, waits = false))
        assertEquals(tasks, there?.on(tasks, following = false, waits = true)?.at)
        assertNull(there?.on(tasks, following = false, waits = false))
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
