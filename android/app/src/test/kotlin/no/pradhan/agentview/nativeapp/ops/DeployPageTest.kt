package no.pradhan.agentview.nativeapp.ops

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.sun.net.httpserver.HttpServer
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.ui.AgentViewTheme
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.net.InetSocketAddress
import java.util.concurrent.CopyOnWriteArrayList

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w393dp-h852dp-hdpi")
class DeployPageTest {
    @get:Rule val rule = createComposeRule()

    private var checks = "passed"
    private var act: String? = "deploy"
    private var moves = false
    private var moved = false
    private val sent = CopyOnWriteArrayList<String>()

    private fun status(): String {
        val more = if (moved) """{"title":"Print a label"},""" else ""
        val button = act?.let { "\"$it\"" }
        return """{"app":"shop","head":{"sha":"${if (moved) "newer" else "new"}","branch":"main"},
            "live":{"env":"shop/prod","title":"Not out","checks":{"state":"$checks","text":"Checks"},
              "act":$button,"button":"Go"},
            "envs":[{"name":"shop/prod","place":"Production","words":"production","production":true,
              "deployed":{"sha":"old","branch":"main"},"behind":1,"changes":[$more{"title":"Fix the login"}]}]}"""
    }

    private fun version(query: String): Pair<Int, String> {
        moved = moved || moves
        if (moved && "seen=newer" !in query) return 500 to """{"error":"$REFUSAL"}"""
        val careful = checks != "passed"
        val action = if (careful) "Deploy anyway" else "Deploy"
        return 200 to """{"ref":"main","sha":"shown","question":"Deploy it?","action":"$action","careful":$careful,
            "checks":"$checks"}"""
    }

    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        createContext("/") { ex ->
            val (code, body) = when (ex.requestURI.path) {
                "/api/deploy/status" -> 200 to status()
                "/api/deploy/version" -> version(ex.requestURI.query)
                "/api/deploy/run" -> {
                    sent += ex.requestBody.readBytes().decodeToString()
                    200 to """{"ok":true}"""
                }
                else -> 200 to "{}"
            }
            val bytes = body.toByteArray()
            ex.sendResponseHeaders(code, bytes.size.toLong())
            ex.responseBody.use { it.write(bytes) }
        }
        start()
    }
    private val fx = ChatFixture(readOnly = false)

    @After fun close() {
        fx.close()
        server.stop(0)
    }

    private fun show() {
        fx.hub.origin.value = "http://127.0.0.1:${server.address.port}"
        fx.show(emptyList())
        rule.setContent { AgentViewTheme("light") { DeployScreen(fx.hub, "", {}) } }
        rule.waitUntilAtLeastOneExists(hasText("Not out"), WAIT_MS)
    }

    private fun answer(text: String) =
        rule.onNode(hasText(text) and hasAnyAncestor(isDialog())).performClick()

    @Test fun aNewChangeShowsInPlaceOfTheQuestion() {
        moves = true
        show()
        rule.onNodeWithText("Go").performClick()
        rule.waitUntilAtLeastOneExists(hasText(REFUSAL), WAIT_MS)
        rule.waitUntilAtLeastOneExists(hasText("Print a label"), WAIT_MS)
        rule.onNodeWithText("Deploy it?").assertDoesNotExist()
        assertTrue(sent.isEmpty())
        // The next press is about the new list.
        rule.onNodeWithText("Go").performClick()
        rule.waitUntilAtLeastOneExists(hasText("Deploy it?"), WAIT_MS)
        answer("Deploy")
        rule.waitUntil(WAIT_MS) { sent.isNotEmpty() }
        assertTrue(sent.single(), "\"sha\":\"shown\"" in sent.single())
    }

    @Test fun deployAnywayIsInTheMenuAndCancelSendsNothing() {
        checks = "running"
        act = null
        show()
        rule.onNodeWithText("Go").assertDoesNotExist()
        rule.onNodeWithContentDescription("More").performClick()
        rule.onNodeWithText("Deploy anyway").performClick()
        rule.waitUntilAtLeastOneExists(hasText("Deploy it?"), WAIT_MS)
        answer("Cancel")
        rule.onNodeWithText("Deploy it?").assertDoesNotExist()
        assertEquals(emptyList<String>(), sent)
    }

    private companion object {
        const val WAIT_MS = 10_000L
        const val REFUSAL = "Nothing was sent. A new change came in."
    }
}
