package no.pradhan.agentview.nativeapp.app

import no.pradhan.agentview.nativeapp.app.hub.RunningNote
import no.pradhan.agentview.nativeapp.app.hub.repostRunning
import no.pradhan.agentview.nativeapp.app.hub.runningNotes
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.LiveRun
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ExtrasLogicTest {
    private fun chat(id: String, running: Boolean = false, pending: Int = 0, provider: String? = null) = LiveChat(
        id = id,
        title = "Fix tests",
        cwd = "/Users/me/agentview/",
        running = running,
        pending = pending,
        provider = provider
    )

    @Test fun runningNotesRepostOnChangeOrBeforeTheTimeout() {
        val notes = listOf(RunningNote("a", "Fix tests", "Working", 5L))
        assertEquals(true, repostRunning(notes, null, 0L, 10L))
        assertEquals(false, repostRunning(notes, notes, 0L, 10L))
        assertEquals(true, repostRunning(notes, notes, 0L, RUNNING_TIMEOUT_MS / 3))
        // A disconnect clears the notes, which differ from the ones shown.
        assertEquals(true, repostRunning(emptyList(), notes, 0L, 10L))
    }

    @Test fun aMutedChatSendsNothing() {
        val muted = setOf("s1")
        assertEquals(
            emptyList<Notice>(),
            notices(
                listOf(chat("a", running = true).copy(sessionId = "s1")),
                listOf(chat("a").copy(sessionId = "s1")),
                muted = muted
            )
        )
        assertEquals(
            emptyList<Notice>(),
            notices(
                listOf(chat("a").copy(sessionId = "s1")),
                listOf(chat("a", pending = 1).copy(sessionId = "s1")),
                muted = muted
            )
        )
    }

    @Test fun aTurnThatEndsWithARequestIsNotFinished() {
        assertEquals(emptyList<Notice>(), notices(listOf(chat("a", running = true)), listOf(chat("a", pending = 1))))
    }

    @Test fun aChatThatWaitsHasNoRunningNote() {
        val building = chat("c", running = true).copy(run = LiveRun(needsYou = true))
        val live = listOf(chat("a", running = true), chat("b", running = true, pending = 1), building)
        assertEquals(listOf("a"), runningNotes(live, emptyMap(), 1).map { it.chatId })
    }

    @Test fun chatLinkRoundTrips() {
        assertEquals("a b/1", parseDeepLink(chatLink("a b/1"))?.chat)
    }

    @Test fun sketchesLinkCarriesTheSlugAndBuildsPageIsIgnored() {
        assertEquals("login.html", parseDeepLink("agentview://open?page=sketches&slug=login.html")?.slug)
        assertNull(parseDeepLink("agentview://open?page=builds&slug=pink-door")?.page)
    }

    @Test fun shortcutActionsParse() {
        assertEquals(Shortcut.NEW_CHAT, parseDeepLink("agentview://open?action=new-chat")?.action)
        assertEquals(Shortcut.ADD_TASK, parseDeepLink("agentview://open?action=add-task")?.action)
        assertNull(parseDeepLink("agentview://open?action=other"))
        assertEquals(Place(TALK_ROUTE), placeFor(DeepLink(action = Shortcut.ADD_TASK), HOME))
    }

    @Test fun linkOnlyShareBecomesATaskWithTheUrl() {
        assertEquals(ShareTask("https://a.dev/x", "", "https://a.dev/x"), shareTask(null, "https://a.dev/x"))
    }
}
