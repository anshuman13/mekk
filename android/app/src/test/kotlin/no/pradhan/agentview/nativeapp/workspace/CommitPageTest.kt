package no.pradhan.agentview.nativeapp.workspace

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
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
import java.util.concurrent.CopyOnWriteArrayList

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w393dp-h852dp-hdpi")
class CommitPageTest {
    @get:Rule val rule = createComposeRule()
    private val asked = CopyOnWriteArrayList<String>()

    @Volatile private var files = CHANGED

    @Volatile private var next = """{"git":true,"remote":true,"unpushed":0,"commits":[]}"""
    private val fx = ChatFixture(readOnly = false, files = ::answer)
    private var open by mutableStateOf(true)

    private fun answer(uri: URI): ByteArray? {
        asked += uri.path
        return when (uri.path) {
            "/api/git/next" -> next
            "/api/git/status" -> """{"branch":"new-one","files":[$files]}"""
            "/api/git/commit-message" -> """{"message":"Open on Saturdays"}"""
            "/api/git/commit" -> "{}".also { files = "" }
            // Asks how a push goes, and starts one when there is none.
            "/api/git/push" -> if ("\"push\"" in next) next else "{}".also { next = RUNNING }
            else -> null
        }?.toByteArray()
    }

    @After fun close() = fx.close()

    private fun show() {
        fx.show(emptyList())
        rule.setContent { AgentViewTheme("light") { if (open) ChangesScreen(fx.hub, {}) } }
    }

    private fun waitFor(text: String) = rule.waitUntilAtLeastOneExists(hasText(text), WAIT_MS)

    @Test fun anEmptyFieldIsWrittenAndNotCommitted() {
        show()
        waitFor("Commit 2 files")
        rule.onNodeWithText("Commit 2 files").performClick()
        waitFor("Open on Saturdays")
        assertEquals(0, asked.count { it == "/api/git/commit" })
        rule.onNodeWithText("Commit and push").performClick()
        rule.onNodeWithText("Commit only").performClick()
        rule.onNodeWithContentDescription("Commit").performClick()
        rule.waitUntil(WAIT_MS) { "/api/git/commit" in asked }
        assertEquals(0, asked.count { it == "/api/git/push" })
    }

    @Test fun aBranchThatWasNeverPushedHasPush() {
        files = ""
        next = """{"git":true,"remote":true,"unpushed":1,"commits":[$COMMIT]}"""
        show()
        waitFor("1 commit is not pushed")
        rule.onNodeWithText("Push").performClick()
        waitFor("Pushing 1 commit")
    }

    @Test fun aRunningPushIsThereAgainAfterYouLeft() {
        files = ""
        next = RUNNING
        show()
        waitFor("Stop")
        open = false
        rule.waitUntilDoesNotExist(hasText("Stop"), WAIT_MS)
        open = true
        waitFor("Stop")
        rule.onNodeWithText("test 3 passed", substring = true).assertExists()
        next = """{"git":true,"remote":true,"unpushed":0,"commits":[],"push":{"id":4,"state":"done","commits":1,""" +
            """"branch":"new-one","leads":"open-pr"}}"""
        waitFor("Open a pull request")
    }

    @Test fun aFileWithoutATickStaysOut() {
        show()
        waitFor("Commit 2 files")
        rule.onNodeWithContentDescription("Leave out: a.ts").performClick()
        waitFor("Commit 1 file")
        rule.onNodeWithContentDescription("Leave out: b.ts").performClick()
        rule.onNodeWithText("Commit 0 files").assertIsNotEnabled()
    }

    private companion object {
        const val WAIT_MS = 10_000L
        const val CHANGED = """{"path":"src/a.ts","status":"M"},{"path":"src/b.ts","status":"?"}"""
        const val COMMIT = """{"hash":"abc1234","subject":"Open on Saturdays","at":1,"mine":true,"files":2}"""
        const val RUNNING = """{"git":true,"remote":true,"unpushed":1,"commits":[$COMMIT],"push":{"id":4,""" +
            """"state":"running","commits":1,"branch":"new-one","line":"test 3 passed"}}"""
    }
}
