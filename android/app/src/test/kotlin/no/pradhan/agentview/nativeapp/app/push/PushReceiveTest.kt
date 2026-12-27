package no.pradhan.agentview.nativeapp.app.push

import android.Manifest
import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import no.pradhan.agentview.nativeapp.app.ActionResult
import no.pradhan.agentview.nativeapp.app.AppState
import no.pradhan.agentview.nativeapp.app.NoticeKind
import no.pradhan.agentview.nativeapp.app.Notifier
import no.pradhan.agentview.nativeapp.app.noticeId
import no.pradhan.agentview.nativeapp.app.quiet.quietOf
import no.pradhan.agentview.nativeapp.app.waiting.MORNING_PLACE
import no.pradhan.agentview.nativeapp.app.waiting.waitingOf
import no.pradhan.agentview.nativeapp.net.protocolJson
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.LocalDate
import java.time.ZoneId

private const val MAC = "http://100.64.0.1:7777"
private const val HUB = "http://100.64.0.1:7790"
private fun today(hour: Int, day: Int = 13) =
    LocalDate.of(2027, 1, day).atTime(hour, 0).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
private val NOON = today(12)
private val NIGHT = today(23)

// A decrypted push up to the notification Android shows.
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class PushReceiveTest {
    private val app: Application = RuntimeEnvironment.getApplication()
    private val manager = app.getSystemService(NotificationManager::class.java)
    private val state = PushState(on = true, hub = HUB, places = listOf(PushPlace(MAC)))

    @Before fun registered() {
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        app.getSharedPreferences("push", 0).edit()
            .putString("state", protocolJson.encodeToString(PushState.serializer(), state)).commit()
    }

    @After fun away() { AppState.foreground = false }

    private fun receive(json: String, at: Long = NOON) = receivePush(app, json.toByteArray(), at)
    private fun shown() = manager.activeNotifications.sortedBy { it.id }.map { it.notification }
    private fun Notification.buttons() = actions.orEmpty().map { "${it.title}" }

    private fun question(id: String, chat: String = "c1", sent: Int = 1000, more: String = "") =
        """{"v":1,"sent":$sent,"origin":"$MAC","title":"Claude needs you in repo","text":"Fix $chat\nWhich?",
        "kind":"needs","ask":"$id","asks":["$id"],"at":$sent,"target":{"type":"chat","id":"$chat"},$more
        "request":{"id":"$id","kind":"question",
        "questions":[{"question":"Which $id?","options":[{"label":"Red"},{"label":"Blue"}]}]}}"""

    private fun answered(id: String, sent: Int = 2000) = """{"v":1,"sent":$sent,"origin":"$MAC","title":"","text":"",
        "kind":"answered","ask":"$id","target":{"type":"chat","id":"c1"}}"""

    private fun says() = shown().map { "${it.extras.getCharSequence("android.text")}" }

    private val finished = """{"v":1,"sent":1000,"origin":"$MAC","title":"Claude finished in repo","text":"Fix\nDone",
        "kind":"finished","target":{"type":"chat","id":"c1"},"sessionId":"s1"}"""

    private val reminder = """{"v":1,"sent":1000,"origin":"$HUB","title":"Pay","text":"Due 09:00","kind":"needs",
        "target":{"type":"task","id":"t1","profile":"work"},
        "actions":[{"type":"http","label":"Done","url":"$HUB/task/done?id=t1","method":"POST"}]}"""

    @Test fun aQuestionShowsWithItsAnswersAndTheNextInALine() {
        receive(question("q1"))
        receive(question("q2", "c2", 1001))
        assertEquals(listOf(listOf("Red", "Blue", "Reply"), emptyList()), shown().map { it.buttons() })
        assertEquals(listOf("Which q1?", "Fix c2 waits too"), says())
        assertEquals(1000L, shown()[0].`when`)
    }

    @Test fun anAnswerElsewhereTakesItsQuestionAwayInEitherOrder() {
        receive(question("q1"))
        receive(finished)
        receive(answered("q1"))
        assertEquals(listOf(listOf("Reply")), shown().map { it.buttons() })
        // The same question again, sent before the answer and after it.
        receive(question("q1"))
        assertEquals(1, shown().size)
        receive(question("q1", sent = 3000))
        assertEquals(2, shown().size)
    }

    @Test fun theNextRequestOfAChatTakesItsPlaceInEitherOrder() {
        receive(question("q1"))
        receive(question("q2", sent = 1500))
        receive(answered("q1"))
        assertEquals(listOf("Which q2?"), says())
        receive(question("q1"))
        assertEquals(listOf("Which q2?"), says())
    }

    private fun Notification.isLoud() = priority >= 0 && group != "silent"

    @Test fun aRequestIsSilentInQuietHoursAndWhileYouUseTheMac() {
        receive(question("q1", more = "\"quiet\":true,"))
        assertEquals(listOf(false), shown().map { it.isLoud() })
        receive(question("q3", "c3", 1002))
        assertEquals(listOf(false, true), shown().map { it.isLoud() })
        receive(question("q4", "c4", 1003), NIGHT)
        assertEquals(0, shown().size)
        // The night is over, and no message came in the five minutes after the phone looked.
        receive(question("q3", "c3", 1002), today(8, 14))
        assertEquals(0, shown().size)
        waitingOf(app).opened(1, today(8, 14) + 5 * 60_000)
        assertEquals(listOf(false, true), shown().map { it.isLoud() })
    }

    private val morning = """{"v":1,"sent":${today(7, 14)},"origin":"$HUB","title":"Lin waits for your answer",
        "text":"Then two chats that wait.","kind":"needs","morning":true,"target":{"type":"view","id":"go"}}"""
    private val opened = """{"v":1,"sent":${today(7, 14) + 60_000},"origin":"$MAC","title":"","text":"",
        "kind":"answered","ask":"morning:2027-01-14"}"""

    @Test fun oneMessageStandsForTheNightUntilItIsOpened() {
        receive(question("q1"), NIGHT)
        receive(question("q2", "c2", 1001), NIGHT)
        receive(failed("c3", NIGHT), NIGHT)
        receive(morning, today(7, 14))
        assertEquals(listOf("Lin waits for your answer"), titles())
        assertEquals(listOf("Go through it"), shown().single().buttons())
        assertEquals(true, shown().single().isLoud())
        // Also long after it.
        waitingOf(app).opened(1, today(9, 14))
        assertEquals(1, shown().size)
        receive(question("q4", "c4", 1003), today(9, 14))
        assertEquals(listOf("Which q4?", "Then two chats that wait."), says())
        receive(opened, today(9, 14) + 1)
        assertEquals(listOf("Which q1?", "2 more chats wait: Fix c2 and Fix c4"), says())
        assertEquals(false, shown()[0].isLoud())
        // The message can come after it was opened on a Mac.
        receive(morning, today(9, 14) + 2)
        assertEquals(2, shown().size)
    }

    @Test fun aMessageYouSwipeAwayBringsTheChatsBackWithTheNextOne() {
        receive(question("q1"), NIGHT)
        receive(morning, today(7, 14))
        manager.cancelAll()
        waitingOf(app).swiped(MORNING_PLACE, emptyList(), today(7, 14) + 1)
        assertEquals(0, shown().size)
        receive(question("q2", "c2", 1001), today(8, 14))
        assertEquals(listOf("Which q1?", "Fix c2 waits too"), says())
        assertEquals(listOf(false, true), shown().map { it.isLoud() })
    }

    @Test fun nothingShowsForABrokenPushOrAKindThatIsOff() {
        receive("not json")
        Notifier(app).turn(NoticeKind.Finished, false)
        receive(finished)
        assertEquals(0, shown().size)
    }

    @Test fun aMutedChatStaysSilent() {
        app.getSharedPreferences("agentview", 0).edit().putStringSet("mutedAll", setOf("s1")).commit()
        receive(finished)
        assertEquals(0, shown().size)
    }

    private fun titles() = shown().map { "${it.extras.getCharSequence("android.title")}" }
    private fun failed(chat: String, sent: Long = 1000) = finished.replace("\"finished\"", "\"failed\"")
        .replace("Claude finished", "$chat failed").replace("\"c1\"", "\"$chat\"").replace("1000", "$sent")

    @Test fun nothingShowsAtNightAndWhatEndedInItNotAfterIt() {
        receive(finished, NIGHT)
        receive(failed("c2"), NIGHT)
        receive(reminder, NIGHT)
        assertEquals(emptyList<String>(), titles())
        // A push that comes late.
        receive(failed("c3", NIGHT), today(9, 14))
        receive(failed("c4", today(8, 14)), today(9, 14))
        assertEquals(listOf("c4 failed in repo"), titles())
    }

    @Test fun withTheSwitchOnOnlyAChatThatNeedsYouOrFailedShowsAtNight() {
        quietOf(app).change(1) { it.copy(ring = true) }
        receive(finished, NIGHT)
        receive(reminder, NIGHT)
        receive(failed("c2"), NIGHT)
        receive(question("q1"), NIGHT)
        assertEquals(setOf("Which q1?", "Done"), says().toSet())
        assertEquals(listOf(true, true), shown().map { it.isLoud() })
    }

    @Test fun newHoursComeInAPushAndOlderOnesDoNot() {
        fun hours(from: Int, at: Int) = """{"v":1,"sent":1000,"origin":"$MAC","title":"","text":"","kind":"quiet",
            "hours":{"on":true,"from":$from,"to":9,"ring":false,"at":$at}}"""
        receive(hours(23, 50))
        receive(hours(21, 40))
        assertEquals(23, quietOf(app).now.value.from)
        assertEquals(0, shown().size)
    }

    @Test fun onScreenMordinAndWhatWaitsShowAndStayWhenTheAppOpens() {
        AppState.foreground = true
        receive(finished)
        receive(reminder)
        receive(question("q1"))
        Notifier(app).clearChats()
        assertEquals(setOf(listOf("Done"), listOf("Red", "Blue", "Reply")), shown().map { it.buttons() }.toSet())
    }

    @Test fun aFailedCallSaysWhyAndKeepsItsButtonAndASentOneGoes() {
        receive(reminder)
        val n = pushNotice(parsePush(reminder.toByteArray())!!, state)
        val id = noticeId(n)
        Notifier(app).settleCall(id, n.kind.channel, n.link, ActionResult.Failed("Not sent: No such task"))
        val failed = shown().single()
        assertEquals("Not sent: No such task", "${failed.extras.getCharSequence("android.text")}")
        assertEquals("Pay", "${failed.extras.getCharSequence("android.title")}")
        assertEquals(listOf("Done"), failed.buttons())
        assertNotNull(failed.contentIntent)
        Notifier(app).settleCall(id, n.kind.channel, n.link, ActionResult.Sent)
        assertEquals(0, shown().size)
    }
}
