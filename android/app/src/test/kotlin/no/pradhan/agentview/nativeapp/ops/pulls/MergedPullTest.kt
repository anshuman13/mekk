package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.ui.AgentViewTheme
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w393dp-h852dp-hdpi")
class MergedPullTest {
    @get:Rule val rule = createComposeRule()
    private val fx = ChatFixture(
        mapOf(
            "/api/gh/prs" to """[{"number":12,"title":"Open on Saturdays","mine":true,"sha":"a1"}]""",
            "/api/gh/pr/12" to """{"sha":"a1","title":"Open on Saturdays","base":"main","state":"OPEN",
                "review":{"sha":"a1","mine":true,"button":{"act":"merge","label":"Merge"}}}""",
            "/api/gh/pr/12/merge" to """{"ok":true,"base":"main","live":true}"""
        ),
        readOnly = false
    )

    @After fun close() = fx.close()

    @Test fun aMergeShowsWhatComesNext() {
        fx.show(emptyList())
        rule.setContent { AgentViewTheme("light") { PullsScreen(fx.hub, {}, initial = 12) } }
        rule.waitUntilAtLeastOneExists(hasText("Merge") and isEnabled(), WAIT_MS)
        rule.onNodeWithText("Merge").performClick()
        rule.onNodeWithText("Squash").performClick()
        rule.onNode(hasText("Merge") and hasAnyAncestor(isDialog())).performClick()
        rule.waitUntilAtLeastOneExists(hasText("Pull request #12 is merged"), WAIT_MS)
        rule.onNodeWithText("It is on main. Customers do not have it yet.").assertExists()
        rule.onNodeWithText("See what can go live").performClick()
        assertEquals(Place(DEPLOY_ROUTE), fx.hub.history.value.top)
    }

    private companion object {
        const val WAIT_MS = 10_000L
    }
}
