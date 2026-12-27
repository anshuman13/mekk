package no.pradhan.agentview.nativeapp.workspace

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.menu.CHANGES_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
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
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w393dp-h852dp-hdpi")
class PullFormTest {
    @get:Rule val rule = createComposeRule()

    @Volatile private var opened = """{"state":"refused","why":"You may not open pull requests in bike-shop"}"""
    private val written = CountDownLatch(1)
    private val fx = ChatFixture(readOnly = false, files = ::answer)
    private var open by mutableStateOf(true)

    private fun answer(uri: URI): ByteArray? = when (uri.path) {
        "/api/git/next" -> NEXT
        "/api/git/status" -> """{"branch":"new-one","files":[]}"""
        "/api/git/pull-text" -> {
            written.await(WAIT_MS, TimeUnit.MILLISECONDS)
            """{"title":"Open on Saturdays","body":"From 10 to 14.","branch":"new-one","base":"main"}"""
        }
        "/api/git/open-pull" -> opened
        else -> null
    }?.toByteArray()

    @After fun close() {
        written.countDown()
        fx.close()
    }

    private fun showForm() {
        fx.show(emptyList())
        fx.hub.go(Place(CHANGES_ROUTE))
        rule.setContent { AgentViewTheme("light") { if (open) ChangesScreen(fx.hub, {}) } }
        waitFor("Open a pull request")
        rule.onNodeWithText("Open a pull request").performClick()
        waitFor("New pull request")
    }

    private fun waitFor(text: String) = rule.waitUntilAtLeastOneExists(hasText(text), WAIT_MS)

    private fun type(old: String, new: String) =
        rule.onNode(hasSetTextAction() and hasText(old)).performTextReplacement(new)

    @Test fun aRefusalKeepsWhatYouWroteAlsoAfterYouLeft() {
        written.countDown()
        showForm()
        waitFor("From 10 to 14.")
        type("Open on Saturdays", "Saturdays")
        type("From 10 to 14.", "All day.")
        rule.onNodeWithText("Open pull request").performClick()
        waitFor("You may not open pull requests in bike-shop.")
        open = false
        rule.waitUntilDoesNotExist(hasText("New pull request"), WAIT_MS)
        open = true
        waitFor("Saturdays")
        rule.onNodeWithText("All day.").assertExists()
        opened = """{"state":"open","pr":12}"""
        rule.onNodeWithText("Open pull request").performClick()
        rule.waitUntil(WAIT_MS) {
            rule.waitForIdle()
            fx.hub.history.value.top == Place(PULLS_ROUTE, "12")
        }
        assertEquals(PullWords(), fx.hub.commits.of(fx.hub.store.state.value.shownId).pull.words)
    }

    @Test fun aLateTextLeavesWhatYouTyped() {
        showForm()
        waitFor("Writing it from the session…")
        rule.onAllNodes(hasSetTextAction()).onFirst().performTextReplacement("Mine")
        written.countDown()
        waitFor("From 10 to 14.")
        rule.onNodeWithText("Mine").assertExists()
        rule.onNodeWithText("Open on Saturdays").assertDoesNotExist()
    }

    private companion object {
        const val WAIT_MS = 10_000L
        const val NEXT = """{"git":true,"remote":true,"unpushed":0,"commits":[],"push":{"id":4,"state":"done",""" +
            """"commits":1,"branch":"new-one","leads":"open-pr","base":"main"}}"""
    }
}
