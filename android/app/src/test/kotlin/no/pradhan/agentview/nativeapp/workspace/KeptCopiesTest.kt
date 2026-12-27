package no.pradhan.agentview.nativeapp.workspace

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.ui.AgentViewTheme
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.net.URI

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w393dp-h852dp-hdpi")
class KeptCopiesTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()
    private val fx = ChatFixture(readOnly = false, files = ::answer)
    private val writes get() = fx.sent.filter { "undo:a" in it }

    private fun answer(uri: URI): ByteArray? = when (uri.path) {
        "/api/git/next" -> """{"git":true}"""
        "/api/git/status" -> """{"branch":"main"}"""
        "/api/git/copies" -> """{"copies":[$ROW]}"""
        "/api/git/copy" -> COPY
        "/api/git/copy-file" -> """{"old":"mine\n","new":"theirs\n"}"""
        "/api/git/copy-back" -> """{"undone":{"id":"b","files":["src/a.ts"]}}"""
        else -> null
    }?.toByteArray()

    @After fun close() = fx.close()

    private fun waitFor(text: String) = rule.waitUntilAtLeastOneExists(hasText(text), WAIT_MS)
    private fun tap(text: String) = rule.onNodeWithText(text).performClick()
    private fun back() = rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }

    private fun openCopy() {
        fx.show(emptyList())
        rule.setContent { AgentViewTheme("light") { ChangesScreen(fx.hub, {}) } }
        waitFor("No changes")
        rule.onNodeWithContentDescription("More").performClick()
        tap("Kept copies")
        waitFor("You undid 2 files")
        tap("You undid 2 files")
        waitFor("b.ts has changed since")
    }

    @Test fun aFileThatHasChangedSinceIsNotSent() {
        openCopy()
        tap("Bring back a.ts")
        waitFor("a.ts is back")
        assertEquals(listOf("""{"id":"undo:a","paths":["src/a.ts"],"over":[]}"""), writes)
    }

    @Test fun keepMineSendsNothing() {
        openCopy()
        tap("Compare b.ts")
        waitFor("Keep mine")
        tap("Keep mine")
        waitFor("src, Yours stays")
        rule.onNodeWithText("b.ts has changed since").assertDoesNotExist()
        assertEquals(emptyList<String>(), writes)
    }

    @Test fun backGoesOneStep() {
        openCopy()
        tap("b.ts")
        waitFor("Use the copy")
        back()
        waitFor("b.ts has changed since")
        back()
        waitFor("You undid 2 files")
        rule.onNodeWithText("Kept copies").assertExists()
        back()
        waitFor("Source control")
        assertEquals(emptyList<String>(), writes)
    }

    private companion object {
        const val WAIT_MS = 10_000L
        const val ROW = """{"id":"undo:a","kind":"undo","title":"You undid 2 files","at":1,"files":2}"""
        const val COPY = """{"id":"undo:a","kind":"undo","title":"You undid 2 files","at":1,"lost":2,"files":[""" +
            """{"path":"src/a.ts","state":"ready","add":1,"del":0},""" +
            """{"path":"src/b.ts","state":"changed","add":1,"del":1}]}"""
    }
}
