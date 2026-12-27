package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.runtime.mutableStateOf
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.chat.ChatFixture
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.workspace.DiffRow
import no.pradhan.agentview.nativeapp.workspace.PrFile
import no.pradhan.agentview.nativeapp.workspace.patchRows
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class PullReadingTest {
    private val fx = ChatFixture()
    private val files = listOf(PrFile("a.ts"), PrFile("b.ts"), PrFile("c.json", lines = 90, shown = 40))

    @After fun close() = fx.close()

    private fun version(sha: String, vararg read: String, text: String = "") = PullVersion(
        PullRequestDetail(sha, files = files, review = PullReview(sha, read = read.toList(), text = text)),
        emptyMap()
    )

    private fun reading() = PullReading(fx.hub, 7, mutableStateOf(emptyList()))

    @Test fun newCommitsWaitWhileYouReadAFile() {
        val p = reading()
        p.got(version("one"))
        p.go(PullView.File("a.ts"))
        p.got(version("two"))
        assertEquals("one", p.sha)
        assertEquals("two", p.review.sha)
        p.back()
        assertEquals("two", p.sha)
        p.got(version("three"))
        assertEquals("three", p.sha)
    }

    @Test fun anOpenQuestionStaysAboutItsCommit() {
        val p = reading()
        val unread = PullReview("one", approve = PullQuestion("Approve without reading it?"))
        p.got(PullVersion(PullRequestDetail("one", files = files, review = unread), emptyMap()))
        p.approve()
        p.got(version("two"))
        assertEquals("two", p.sha)
        assertEquals("one", p.asks)
    }

    @Test fun nextGoesToWhatIsNotReadAndBackToThePage() {
        val p = reading()
        p.got(version("one", "b.ts"))
        p.go(PullView.File("a.ts"))
        p.next()
        assertEquals(PullView.File("c.json"), p.view)
        p.next()
        assertEquals(PullView.Review, p.view)
        p.back()
        assertEquals(PullView.File("c.json"), p.view)
        p.back()
        assertEquals(PullView.Top, p.view)
        assertEquals(false, p.back())
    }

    @Test fun whatYouTypeStaysWhenTheServerHasAnotherText() {
        val p = reading()
        p.got(version("one", text = "From the Mac"))
        assertEquals("From the Mac", p.text)
        p.text = "Typed here"
        p.got(version("one", text = "Later on the Mac"))
        assertEquals("Typed here", p.text)
    }

    // Cases shared with the desktop's patch_rows.
    @Test fun aPatchKeepsTheNumbersOfItsLines() {
        for (c in Json.parseToJsonElement(File("../../shared/fixtures/patch-rows.json").readText()).jsonArray) {
            val case = c.jsonObject
            val want = case.getValue("rows").jsonArray.map { row ->
                (row as? JsonArray)?.map { it.jsonPrimitive }?.let { cells ->
                    val old = cells[1].intOrNull ?: 0
                    DiffRow(DiffLine(cells[0].content.single(), cells[3].content), cells[2].intOrNull ?: old, old)
                }
            }
            val rows = patchRows(case.getValue("patch").jsonPrimitive.content)
            val got = rows.map { r -> r.takeIf { it.line.mark != '@' } }
            assertEquals(case.getValue("name").jsonPrimitive.contentOrNull, want, got)
        }
    }

    @Test fun aLineThatDidNotChangeIsOnBothSides() {
        val rows = patchRows("@@ -8,3 +9,2 @@\n same\n-old\n more\n")
        assertEquals(listOf(true, false, false), rows.map { it.isAt(PullSide.LEFT, 8) })
        assertEquals(listOf(true, false, false), rows.map { it.isAt(PullSide.RIGHT, 9) })
        assertEquals(listOf(false, true, false), rows.map { it.isAt(PullSide.LEFT, 9) })
        assertEquals("#7 a.ts:9 (removed line)\n> old\n\n", linePrompt(7, "a.ts", rows[1]))
    }
}
