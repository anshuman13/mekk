package no.pradhan.agentview.nativeapp.codex.meetings

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import no.pradhan.agentview.nativeapp.codex.CodexStore
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.SYNCED_FIELDS
import no.pradhan.agentview.nativeapp.codex.meetings.after.AfterState
import no.pradhan.agentview.nativeapp.codex.meetings.after.Look
import no.pradhan.agentview.nativeapp.codex.meetings.after.Looks
import no.pradhan.agentview.nativeapp.codex.meetings.after.SummaryReads
import no.pradhan.agentview.nativeapp.net.ApiError
import org.junit.Assert.assertEquals
import org.junit.Test
import kotlin.coroutines.EmptyCoroutineContext

@OptIn(ExperimentalCoroutinesApi::class)
class AfterStateTest {
    private var answer = CompletableDeferred<Int>()
    private val asked = mutableListOf<String>()
    private val said = mutableListOf<String>()

    private val reads = object : SummaryReads {
        override suspend fun read(m: Row, look: Look, format: String?): Int {
            asked += "$look $format"
            return answer.await()
        }

        override suspend fun stop(m: Row) {
            asked += "stop ${m.id}"
        }
    }

    // The hub takes what is sent when it answers a push.
    private var takes = true

    private suspend fun TestScope.open(): Pair<AfterState, CodexStore> {
        val times = SYNCED_FIELDS.getValue("meetings").joinToString(",") { """"$it":1""" }
        val row = """{"table":"meetings","id":"m","profile":"work","deleted":false,"updated_at":1,"version":1,""" +
            """"fields":{"title":"Rollout"},"field_times":{$times}}"""
        val s = CodexStore(
            this,
            { _, _ -> """{"version":1,"hasMore":false,"rejected":[],"changes":[$row]}""" },
            {
                if (!takes) throw ApiError("no", 500)
                """{"version":1,"hasMore":false,"rejected":[],"changes":[]}"""
            },
            { true },
            {},
            { testScheduler.currentTime },
            EmptyCoroutineContext
        )
        s.sync()
        return AfterState(this, s, reads, { true }, { said += it }) to s
    }

    private fun CodexStore.meeting() = state.value.meetings.first()

    @Test fun aLookGoesOnAfterItsPageWasLeftAndThenSaysNothing() = runTest {
        val (after, s) = open()
        after.open = "work:m"
        after.look(s.meeting(), Look.Recording)
        runCurrent()
        after.open = null
        assertEquals(Looks(mapOf("work:m" to Look.Recording)), after.looks.value)
        after.look(s.meeting(), Look.Notes)
        answer.complete(0)
        advanceUntilIdle()
        assertEquals(Looks(nothing = setOf("work:m")), after.looks.value)
        assertEquals(listOf("Recording null") to emptyList<String>(), asked to said)
    }

    @Test fun anAnswerAfterStopChangesNothing() = runTest {
        val (after, s) = open()
        after.open = "work:m"
        after.look(s.meeting(), Look.Recording)
        runCurrent()
        after.stop(s.meeting())
        answer.complete(0)
        advanceUntilIdle()
        assertEquals(Looks() to emptyList<String>(), after.looks.value to said)
        assertEquals("stop m", asked.last())
        answer = CompletableDeferred(1)
        after.look(s.meeting(), Look.Kind("Planning"), "planning")
        advanceUntilIdle()
        assertEquals(Looks(), after.looks.value)
        assertEquals("Kind(name=Planning) planning", asked.last())
    }

    @Test fun theAnswerAboutTheRoomIsAtTheHubBeforeItReads() = runTest {
        val (after, s) = open()
        after.open = "work:m"
        takes = false
        after.look(s.meeting(), Look.Recording, first = mapOf("room_me" to 1))
        advanceUntilIdle()
        assertEquals(emptyList<String>(), asked)
        assertEquals(1, said.size)
        assertEquals(Looks(), after.looks.value)
    }
}
