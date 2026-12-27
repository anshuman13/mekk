package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import kotlinx.serialization.json.JsonPrimitive
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.net.KeyValue
import no.pradhan.agentview.nativeapp.ui.AgentViewTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w393dp-h852dp-hdpi")
class FindPageTest {
    @get:Rule val rule = createComposeRule()

    private object Nothing : KeyValue {
        override fun get(key: String): String? = null
        override fun put(key: String, value: String?) = Unit
    }

    private fun card(id: String, title: String, board: String) = Row(
        "items",
        id,
        "work",
        updatedAt = 1,
        f = mapOf("status" to CARD, "board" to board, "title" to title).mapValues { JsonPrimitive(it.value) }
    )

    @Test fun backFromAFoundTaskKeepsTheWords() {
        val items = listOf(card("a", "Print labels", "planned"), card("b", "Print prices", "done"))
        val rows = BoardPlace(Nothing).rows(items)
        var open by mutableStateOf<String?>(null)
        rule.setContent {
            val states = rememberSaveableStateHolder()
            AgentViewTheme("dark") {
                if (open == null) {
                    states.SaveableStateProvider("find") {
                        FindPage(rows, 1, null, FindLinks({}, { open = it.id }, {}, {}))
                    }
                }
            }
        }
        val field = rule.onNode(hasSetTextAction())
        field.assertIsFocused()
        field.performTextInput("print")
        rule.onNodeWithText("Done").performClick()
        rule.onNodeWithText("Print prices").performClick()
        rule.runOnIdle { assertEquals("b", open) }
        open = null
        // The words and the open rows are there again, and the keyboard stays away.
        rule.onNodeWithText("Print prices").assertExists()
        rule.onNodeWithText("Print labels").assertExists()
        field.assertIsNotFocused()
    }
}
