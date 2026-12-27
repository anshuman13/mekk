package no.pradhan.agentview.nativeapp.app.hub

import android.Manifest
import android.app.AlarmManager
import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.app.RemoteInput
import android.content.Intent
import android.os.Bundle
import android.os.Looper
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import no.pradhan.agentview.nativeapp.app.AppState
import no.pradhan.agentview.nativeapp.app.KEY_REPLY
import no.pradhan.agentview.nativeapp.app.KeptAnswer
import no.pradhan.agentview.nativeapp.app.KnownMac
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.NoticeKind
import no.pradhan.agentview.nativeapp.app.Notifier
import no.pradhan.agentview.nativeapp.app.asked
import no.pradhan.agentview.nativeapp.app.keptOf
import no.pradhan.agentview.nativeapp.app.quiet.quietOf
import no.pradhan.agentview.nativeapp.app.waiting.WaitingChat
import no.pradhan.agentview.nativeapp.app.waiting.hear
import no.pradhan.agentview.nativeapp.app.waiting.waitingOf
import no.pradhan.agentview.nativeapp.chat.CHAT
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.codex.slack.KeptSlackStops
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.ServerMessage
import no.pradhan.agentview.nativeapp.net.parsePending
import no.pradhan.agentview.nativeapp.net.protocolJson
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.util.Collections

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class NoticeMacTest {
    private val app: Application = RuntimeEnvironment.getApplication()
    private val manager = app.getSystemService(NotificationManager::class.java)

    @Before fun allow() {
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        quietOf(app).change { it.copy(on = false) }
    }

    private fun mac(request: String, away: () -> Boolean = { false }): ChatFixture {
        val options = """[{"label":"Yes $request"},{"label":"No $request"}]"""
        val question = """{"question":"Ask $request","options":$options}"""
        val asked = """{"id":"$request","kind":"question","questions":[$question]}"""
        requests[request] = protocolJson.parseToJsonElement(asked).jsonObject
        return ChatFixture(mapOf("/api/state" to """{"pending":[$asked]}"""), readOnly = false, files = {
            if (away()) error("away") else null
        })
    }

    private val requests = mutableMapOf<String, JsonObject>()

    private fun chat(request: String, since: Long = 1) = LiveChat(
        "c-$request",
        "Chat $request",
        pending = 1,
        asks = listOf(request),
        request = requests[request],
        lastActive = since
    )

    private fun ChatFixture.waits(vararg chats: LiveChat) {
        hub.hear(ServerMessage.Live(chats.toList()), hub.origin.value)
        hub.hear(ServerMessage.Runs(emptyList()), hub.origin.value)
    }

    private fun shown() = manager.activeNotifications.sortedBy { it.id }.map { it.notification }
    private fun Notification.text(key: String) = "${extras.getCharSequence("android.$key") ?: ""}"
    private fun Notification.press(label: String) = actions.first { "${it.title}" == label }.actionIntent.send()
    private fun asking(request: String) = shown().first { it.text("text") == "Ask $request" }

    // As a push from a Mac brings it.
    private fun ChatFixture.pushes(request: String, since: Long) {
        val mac = hub.origin.value
        val n = Notice(NoticeKind.Approval, "c1", "", "", origin = mac, chat = "Chat $request", waits = request)
        val asks = asked(n, listOf(parsePending(requests.getValue(request))!!))
        waitingOf(app).pushed(WaitingChat(asks, listOf(request), since), quiet = false, at = since)
    }

    @Test fun eachMacGetsTheAnswerToItsOwnQuestion() {
        val first = mac("q1")
        val second = mac("q2")
        try {
            // Each app tells which Mac it uses once it starts.
            Thread.sleep(200)
            first.pushes("q1", 1)
            second.pushes("q2", 2)
            assertEquals(listOf("Ask q1", "Chat q2 waits too"), shown().map { it.text("text") })
            asking("q1").press("Yes q1")
            waitFor { shown().singleOrNull()?.text("text") == "Ask q2" }
            asking("q2").press("No q2")
            waitFor { shown().isEmpty() }
            assertEquals(listOf(true), first.sent.map { "\"Yes q1\"" in it })
            assertEquals(listOf(true), second.sent.map { "\"No q2\"" in it })
        } finally {
            first.close()
            second.close()
        }
    }

    @Test fun openingTheAppLeavesTheQuestionYouHaveNotAnswered() {
        val mac = mac("q1")
        mac("q2").close()
        try {
            mac.waits(chat("q1", 1), chat("q2", 2))
            waitFor { shown().size == 2 }
            Notifier(app).clearChats()
            assertEquals(listOf("Ask q1", "Chat q2 waits too"), shown().map { it.text("text") })
            mac.waits(chat("q2", 2))
            waitFor { shown().singleOrNull()?.text("text") == "Ask q2" }
            // The one you look at stays out, and comes back when you leave it.
            mac.show(emptyList(), chat("q2", 2).copy(id = CHAT))
            mac.waits(chat("q2", 2).copy(id = CHAT))
            mac.hub.shell.chatShows.value = true
            waitFor { shown().isEmpty() }
            mac.hub.foreground = false
            waitFor { shown().singleOrNull()?.text("text") == "Ask q2" }
        } finally {
            mac.close()
        }
    }

    @Test fun theListsOfTheMacYouLeftAreNotTakenForTheNewOne() {
        val mac = mac("q1")
        try {
            val old = mac.hub.origin.value
            mac.waits(chat("q1"))
            waitFor { shown().size == 1 }
            mac.hub.origin.value = "http://127.0.0.1:1"
            waitFor { shown().isEmpty() }
            mac.hub.hear(ServerMessage.Live(listOf(chat("q1"))), old)
            Thread.sleep(200)
            assertEquals(0, shown().size)
        } finally {
            mac.close()
        }
    }

    private fun says(text: String) = shown().singleOrNull()?.text("text") == text
    private fun titled(title: String) = shown().singleOrNull { it.text("title") == title }

    @Test fun anAnswerIsKeptUntilItsMacIsBack() {
        var away = true
        val asks = mac("q1", away = { away })
        val other = mac("q2")
        try {
            away = false
            asks.hub.keepMac("Laptop")
            asks.waits(chat("q1"))
            waitFor { shown().size == 1 }
            away = true
            asking("q1").press("Yes q1")
            waitFor { says("Your answer has not arrived") }
            val kept = shown().single()
            val said = "Laptop is asleep or offline. \u201CYes q1\u201D is kept and goes out when it is back."
            assertEquals("Your answer has not arrived\n$said", kept.text("bigText"))
            assertEquals("Chat q1, on Laptop", kept.text("title"))

            Notifier(app).clearChats()
            kept.press("Retry")
            waitFor { says("Laptop does not answer yet") }

            away = false
            AppState.foreground = false
            shadowOf(app.getSystemService(AlarmManager::class.java)).peekNextScheduledAlarm()!!.operation!!.send()
            waitFor { shown().isEmpty() }
            assertEquals(listOf(true), asks.sent.map { "\"Yes q1\"" in it })
            assertEquals(emptyList<String>(), other.sent)
            assertEquals(emptyList<KeptAnswer>(), keptOf(app).all())
        } finally {
            asks.close()
            other.close()
        }
    }

    @Test fun anAnswerTakenBackIsNotSentAndTheQuestionReturns() {
        var away = false
        val asks = mac("q1", away = { away })
        try {
            asks.waits(chat("q1"))
            waitFor { shown().size == 1 }
            away = true
            asking("q1").press("Yes q1")
            waitFor { says("Your answer has not arrived") }
            shown().single().press("Take it back")
            waitFor { shown().singleOrNull()?.text("text") == "Ask q1" }
            away = false
            runBlocking { keptOf(app).sendAll() }
            assertEquals(emptyList<String>(), asks.sent)
        } finally {
            asks.close()
        }
    }

    private fun permission(ended: String = "null", open: () -> Boolean = { true }, away: () -> Boolean = { false }) =
        """{"id":"p1","kind":"permission","toolName":"Bash","title":"Run it?","input":{"command":"ls"}}""".let { ask ->
            requests["p1"] = protocolJson.parseToJsonElement(ask).jsonObject
            ChatFixture(readOnly = false, files = { uri ->
                if (away()) error("away")
                when (uri.path) {
                    "/api/state" -> """{"pending":[${if (open()) ask else ""}]}""".toByteArray()
                    "/api/waiting/answered" -> ended.toByteArray()
                    else -> null
                }
            })
        }

    private fun Notification.write(label: String, text: String) {
        val action = actions.first { "${it.title}" == label }
        val typed = Intent()
        RemoteInput.addResultsToIntent(action.remoteInputs, typed, Bundle().apply { putCharSequence(KEY_REPLY, text) })
        action.actionIntent.send(app, 0, typed)
    }

    @Test fun afterDenyYourWordsGoToTheChat() {
        var away = false
        val mac = permission(away = { away })
        try {
            mac.waits(chat("p1"))
            waitFor { says("Run it?") }
            shown().single().press("Deny")
            waitFor { says("Denied. What should it do instead?") }
            assertEquals(listOf("Reply", "Nothing, just stop"), shown().single().actions.map { "${it.title}" })
            // The Mac tells that the request is answered.
            waitingOf(app).over("p1")
            assertTrue(says("Denied. What should it do instead?"))
            away = true
            shown().single().write("Reply", "Use the list")
            waitFor { says("Your answer has not arrived") }
            away = false
            runBlocking { keptOf(app).sendAll() }
            waitFor { shown().isEmpty() }
            // Each try has the same id, so the chat takes it once.
            val words = mac.sent.distinct().drop(1).single()
            assertTrue(words, "\"prompt\"" in words && "\"Use the list\"" in words)
        } finally {
            mac.close()
        }
    }

    @Test fun aDenialThatWasKeptAsksNothingMore() {
        var away = false
        val mac = permission(away = { away })
        try {
            mac.waits(chat("p1"))
            waitFor { says("Run it?") }
            away = true
            shown().single().press("Deny")
            waitFor { says("Your answer has not arrived") }
            away = false
            runBlocking { keptOf(app).sendAll() }
            waitFor { shown().isEmpty() }
            assertEquals(1, mac.sent.size)
        } finally {
            mac.close()
        }
    }

    @Test fun aLatePressSaysHowItWasAnswered() {
        var open = true
        val mac = permission("""{"how":"allowed","on":"Mac"}""", open = { open })
        try {
            mac.waits(chat("p1"))
            waitFor { says("Run it?") }
            open = false
            shown().single().press("Deny")
            waitFor { says("Already answered") }
            assertEquals("Already answered\nYou allowed it on the Mac.", shown().single().text("bigText"))
            assertEquals(emptyList<String>(), mac.sent)
        } finally {
            mac.close()
        }
    }

    @Test fun aStopOfTheSlackRepliesArrivesWhenItsMacIsBack() {
        var away = true
        val patches = Collections.synchronizedList(mutableListOf<String>())
        val mac = ChatFixture(readOnly = false, files = { uri ->
            if (away) error("away")
            if (uri.path == "/api/assistant/autopilot") "{}".toByteArray().also { patches += uri.path } else null
        })
        try {
            val stops = KeptSlackStops(app, mac.hub.prefs, mac.hub.origin.value)
            runBlocking { stops.stop("auto_send") }
            assertEquals(setOf("auto_send"), stops.waits())
            assertEquals(emptyList<Notification>(), shown())
            away = false
            AppState.foreground = false
            shadowOf(app.getSystemService(AlarmManager::class.java)).peekNextScheduledAlarm()!!.operation!!.send()
            waitFor { titled("Replying is stopped") != null }
            assertEquals(emptySet<String>(), stops.waits())
            assertEquals(1, patches.size)
        } finally {
            mac.close()
        }
    }

    // What a visit to the page with the Macs keeps.
    private fun Hub.keepMac(name: String) {
        val macs = listOf(KnownMac(name, origin.value))
        val known = protocolJson.encodeToString(ListSerializer(KnownMac.serializer()), macs)
        prefs.edit().putString("macs", known).commit()
    }

    private fun waitFor(done: () -> Boolean) {
        val end = System.currentTimeMillis() + WAIT_MS
        while (!done() && System.currentTimeMillis() < end) {
            shadowOf(Looper.getMainLooper()).idle()
            Thread.sleep(10)
        }
        assertTrue(shown().joinToString { it.text("title") + ": " + it.text("text") }, done())
    }
}

private const val WAIT_MS = 5_000L
