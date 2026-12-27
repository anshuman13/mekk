package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.ui.AgentViewTheme
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.CopyOnWriteArrayList

// A review against a small server that keeps it as the real one does.
@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w393dp-h852dp-hdpi")
class PullReviewTest {
    @get:Rule val rule = createComposeRule()
    private val asked = CopyOnWriteArrayList<String>()

    @Volatile private var comment = ""

    @Volatile private var failed = ""

    @Volatile private var read = ""

    private val approve get() = if (read.isEmpty()) {
        """{"title":"Approve without reading it?","text":"You have not read the file."}"""
    } else {
        "null"
    }

    private fun review() = """{"sha":"a1","line":"Alan asks for your review","button":{"act":"finish",
        "label":"Finish the review"},"summary":"The summary.","read":[$read],"comments":[$comment],"approve":$approve,
        "failed":${failed.ifEmpty { "null" }}}"""

    private val fx = ChatFixture(
        mapOf("/api/gh/prs" to "[]"),
        readOnly = false,
        files = { uri ->
            val path = uri.path.removePrefix("/api/gh/pr/7")
            if (path == uri.path) {
                null
            } else {
                answer(path).toByteArray()
            }
        }
    )

    private fun answer(path: String): String {
        if (path.isNotEmpty()) asked += path
        val said = when (path) {
            "" -> """{"sha":"a1","title":"Sell gift cards","author":"Alan","state":"OPEN",
                "files":[{"path":"src/pay.ts","additions":1,"hash":"h"}],"diff":${"\"" + DIFF + "\""},
                "review":${review()}}"""
            "/head" -> """{"sha":"a1"}"""
            "/comment" -> null.also {
                comment = """{"id":"k1","path":"src/pay.ts","line":2,"side":"RIGHT","quote":"take();",
                "text":"In one step","where":"pay.ts, line 2","note":"Not sent yet"}"""
            }
            "/send" -> null.also { failed = if (failed.isEmpty()) FAILED else "" }
            else -> null
        }
        return said ?: review()
    }

    @Before fun show() {
        fx.show(emptyList())
        rule.setContent { AgentViewTheme("light") { PullsScreen(fx.hub, {}, 7) } }
        waitFor("Sell gift cards")
    }

    @After fun close() = fx.close()

    private fun waitFor(text: String) = rule.waitUntilAtLeastOneExists(hasText(text), WAIT_MS)
    private fun press(text: String) = rule.onNodeWithText(text).performClick()

    // The button at the foot, under the choice with the same word.
    private fun send() = rule.onAllNodesWithText("Approve").onLast().performClick()
    private fun back() = rule.onNodeWithContentDescription("Back").performClick()

    @Test fun aCommentStandsUnderItsLineAlsoAfterYouLeftThePage() {
        press("pay.ts")
        waitFor("take();")
        press("take();")
        press("Write a comment")
        rule.onNode(hasSetTextAction()).performTextInput("In one step")
        press("Add comment")
        waitFor("Waits for your review")
        back()
        press("pay.ts")
        waitFor("Waits for your review")
        press("Finish the review")
        waitFor("Waits for your review, pay.ts, line 2")
    }

    @Test fun aReviewThatDidNotGetThroughHasRetry() {
        read = "\"src/pay.ts\""
        press("pay.ts")
        waitFor("take();")
        rule.waitUntil(WAIT_MS) { "/mark" in asked }
        press("Finish the review")
        rule.onNode(hasSetTextAction()).performTextInput("Good to have")
        waitFor("The summary.")
        send()
        waitFor("GitHub does not answer. Your review is kept.")
        rule.onNodeWithText("Good to have").assertExists()
        press("Retry")
        waitFor("Files changed")
        assertEquals(2, asked.count { it == "/send" })
    }

    @Test fun approveAsksWhenAFileIsNotRead() {
        press("Review")
        send()
        rule.onNodeWithText("You have not read the file.").assertExists()
        rule.onNode(hasText("Cancel") and hasAnyAncestor(isDialog())).performClick()
        assertEquals(0, asked.count { it == "/send" })
        send()
        rule.onNode(hasText("Approve") and hasAnyAncestor(isDialog())).performClick()
        waitFor("GitHub does not answer. Your review is kept.")
    }

    private companion object {
        const val WAIT_MS = 10_000L
        const val DIFF = "diff --git a/src/pay.ts b/src/pay.ts\\n--- a/src/pay.ts\\n+++ b/src/pay.ts\\n" +
            "@@ -1 +1,2 @@\\n first\\n+take();\\n"
        const val FAILED =
            """{"why":"away","text":"GitHub does not answer. Your review is kept.","event":"approve"}"""
    }
}
