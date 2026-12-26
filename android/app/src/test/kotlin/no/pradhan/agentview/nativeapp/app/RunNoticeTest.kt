package no.pradhan.agentview.nativeapp.app

import no.pradhan.agentview.nativeapp.net.ChatRun
import no.pradhan.agentview.nativeapp.net.LiveChat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RunNoticeTest {
    private val build = ChatRun("r", kind = "build", chatId = "c", title = "Shop filters", sessionId = "s")
    private val chat = LiveChat("c", cwd = "/w/shop/")
    private fun ChatRun.done(why: String = "all tasks done") = copy(state = "done", why = why)

    @Test fun buildsAndRoutinesFollowTheKindsOfChats() {
        for (run in listOf(build, build.copy(kind = "job"))) {
            assertEquals(NoticeKind.Finished, runNotice(run, run.done(), chat, false)?.kind)
        }
    }

    @Test fun saysHowItEnded() {
        val n = runNotice(build, build.done(), chat, false)
        assertEquals(listOf("Build ended in shop", "all tasks done", "Shop filters"), listOf(n?.title, n?.body, n?.sub))
        assertNull(runNotice(build, build.done("you stopped it"), chat, false))
        assertNull(runNotice(build.done(), build.done(), chat, false))
        assertNull(runNotice(build, build.done(), chat, muted = true))
    }

    @Test fun aNightBuildIsSilentUntilItsStopTime() {
        val night = build.copy(until = 1000)
        val runs = listOf(night.done())
        fun said(at: Long) = runNotices(listOf(night), runs, listOf(chat), emptySet(), at).map { it.runId }
        assertEquals(emptyList<String>(), said(999))
        assertEquals(listOf("r"), said(1000))
    }
}
