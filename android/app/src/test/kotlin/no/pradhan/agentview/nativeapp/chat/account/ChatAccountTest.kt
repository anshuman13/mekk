package no.pradhan.agentview.nativeapp.chat.account

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import no.pradhan.agentview.nativeapp.chat.CHAT
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.net.AccountName
import no.pradhan.agentview.nativeapp.net.AccountWaits
import no.pradhan.agentview.nativeapp.net.OnAccount
import no.pradhan.agentview.nativeapp.net.SessionInfo
import no.pradhan.agentview.nativeapp.ui.AgentViewTheme
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private const val WAIT_MS = 5_000L
private const val GO = "Go on with Personal"

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class ChatAccountTest {
    @get:Rule val rule = createComposeRule()

    @Test fun nothingMovesBeforeYouSaySo() {
        val fx = ChatFixture(readOnly = false)
        try {
            val work = AccountName("alt", "Work")
            val on = OnAccount(work, work, AccountWaits(), AccountName("main", "Personal"))
            fx.show(emptyList())
            rule.setContent {
                AgentViewTheme("light") { ChatAccountLine(fx.hub, CHAT, SessionInfo(CHAT, CHAT, onAccount = on)) }
            }
            val moves = { fx.sent.filter { "set_account" in it } }
            rule.onNodeWithText(GO).performClick()
            rule.waitUntilAtLeastOneExists(hasText("Cancel"), WAIT_MS)
            rule.onNodeWithText("Cancel").performClick()
            rule.waitUntilDoesNotExist(hasText("Cancel"), WAIT_MS)
            assertTrue(moves().isEmpty())
            rule.onNodeWithText(GO).performClick()
            rule.waitUntilAtLeastOneExists(hasText("Cancel"), WAIT_MS)
            rule.onAllNodesWithText(GO).onLast().performClick()
            rule.waitUntil(WAIT_MS) { moves().size == 1 && "\"main\"" in moves().single() }
        } finally {
            fx.close()
        }
    }
}
