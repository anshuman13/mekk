package no.pradhan.agentview.nativeapp.chat.buildpage.task

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.chat.buildpage.Body
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.ENDED
import no.pradhan.agentview.nativeapp.chat.buildpage.Mark
import no.pradhan.agentview.nativeapp.chat.buildpage.PLANNED
import no.pradhan.agentview.nativeapp.chat.buildpage.PageText
import no.pradhan.agentview.nativeapp.chat.buildpage.QuestionPanel
import no.pradhan.agentview.nativeapp.chat.buildpage.SendBack
import no.pradhan.agentview.nativeapp.chat.buildpage.WorkMark
import no.pradhan.agentview.nativeapp.chat.buildpage.WorkRow
import no.pradhan.agentview.nativeapp.chat.buildpage.agentAt
import no.pradhan.agentview.nativeapp.chat.buildpage.fixedIn
import no.pradhan.agentview.nativeapp.chat.buildpage.groupRows
import no.pradhan.agentview.nativeapp.chat.buildpage.laterRows
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Cards
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.PHONE_APP
import no.pradhan.agentview.nativeapp.chat.buildpage.rememberAsks
import no.pradhan.agentview.nativeapp.chat.buildpage.returnable
import no.pradhan.agentview.nativeapp.chat.buildpage.screenRows
import no.pradhan.agentview.nativeapp.chat.buildpage.statusOf
import no.pradhan.agentview.nativeapp.chat.buildpage.stepRows
import no.pradhan.agentview.nativeapp.chat.buildpage.stepsOf
import no.pradhan.agentview.nativeapp.chat.buildpage.tasksOf
import no.pradhan.agentview.nativeapp.chat.buildpage.testRow
import no.pradhan.agentview.nativeapp.chat.buildpage.workOf
import no.pradhan.agentview.nativeapp.chat.buildpage.worked
import no.pradhan.agentview.nativeapp.net.BuildPart
import no.pradhan.agentview.nativeapp.net.BuildScreen
import no.pradhan.agentview.nativeapp.net.BuildTask
import no.pradhan.agentview.nativeapp.net.BuildTry
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ui.Markdown

// The steps of a feature that has its own file, on its page, and the page of each: what it made and the chat of
// its agent.

// One that has not started has no page.
@Composable
internal fun Steps(page: BuildPage, build: EngineBuild, part: BuildPart, asks: Set<Int>) = Group {
    stepRows(build, part, asks).forEachIndexed { i, (row, under) ->
        if (i > 0) Hairline()
        StateRow(row, under, onOpen = if (row.n == 0) null else ({ page.open(Body.Task, "${row.n}") }))
    }
}

// done: what a finished one says.
@Composable
private fun StateRow(row: WorkRow, under: String = "", done: String = "Done", onOpen: (() -> Unit)? = null) = ListRow(
    row.name,
    under.ifEmpty { null },
    // The word at the end says the same.
    leading = { WorkMark(row.mark, Modifier.clearAndSetSemantics {}) },
    leadMin = Tokens.icon,
    trailing = { Ending(statusOf(row, done), onOpen != null) },
    onClick = onOpen
)

@Composable
private fun Ending(word: String, opens: Boolean, modifier: Modifier = Modifier) = Row(
    modifier,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
    verticalAlignment = Alignment.CenterVertically
) {
    if (word.isNotEmpty()) Text(word, style = Type.footnote, color = palette.fgMuted)
    if (opens) TileworkIcon("chevron-right", null, Tokens.icon, tint = palette.fgMuted)
}

// Its name, and the chat of its agent with how long that worked.
@Composable
private fun StepTop(page: BuildPage, build: EngineBuild, name: String, agent: String, n: Int, tries: List<BuildTry>) =
    Column {
        PageText(name, Type.title, palette.fgStrong)
        val took = worked(tries, System.currentTimeMillis())
        if (workOf(build, n)?.hasAgent != true) return@Column
        Group(Modifier.padding(top = Tokens.sp4)) {
            ListRow(
                "$agent\u2019s chat",
                took.ifEmpty { null },
                leading = { TileworkIcon("comment-discussion", null, Tokens.icon, tint = palette.fgMuted) },
                leadMin = Tokens.icon,
                trailing = { Ending("", opens = true) },
                onClick = { page.open(Body.Agent, "$n") }
            )
        }
    }

@Composable
private fun Rows(page: BuildPage, title: String, rows: List<WorkRow>, done: String) {
    if (rows.isEmpty()) return
    SectionHeader(title)
    Group {
        rows.forEachIndexed { i, row ->
            if (i > 0) Hairline()
            StateRow(row, done = done, onOpen = { page.open(Body.Task, "${row.n}") })
        }
    }
}

@Composable
private fun Bullets(title: String, lines: List<String>) {
    if (lines.isEmpty()) return
    SectionHeader(title)
    Markdown(lines.joinToString("\n") { "- $it" }, Modifier.padding(horizontal = Tokens.listPad))
}

private fun appOf(s: BuildScreen) = if (s.app == PHONE_APP) "Phone" else "Mac"

// The page of its plan: the sketches, and what the Planner decided.
@Composable
internal fun PlanBody(
    page: BuildPage,
    build: EngineBuild,
    part: BuildPart,
    n: Int,
    modifier: Modifier = Modifier
) {
    val step = build.steps.firstOrNull { it.n == n }
    val asks = rememberAsks(page, build).filter { it.n == n }
    val sketches = build.screens.filter { it.id in part.screens && it.drawing != null }
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "top") { StepTop(page, build, PLANNED, "Planner", n, step?.tries.orEmpty()) }
        step?.problem?.let { item(key = "problem") { PageText(it) } }
        item(key = "asks") { QuestionPanel(page, build, asks) }
        if (sketches.isNotEmpty()) {
            item(key = "sketches") {
                SectionHeader("Sketches")
                Group {
                    sketches.forEachIndexed { i, s ->
                        if (i > 0) Hairline()
                        Sketch(page, s)
                    }
                }
            }
        }
        item(key = "decided") { Column { Bullets("Decided", part.decided) } }
    }
}

@Composable
private fun Sketch(page: BuildPage, s: BuildScreen) = ListRow(
    s.name,
    appOf(s),
    leading = {
        TileworkIcon(
            if (s.app == PHONE_APP) "device-mobile" else "vm",
            null,
            Tokens.icon,
            tint = palette.fgMuted
        )
    },
    leadMin = Tokens.icon,
    trailing = { Ending("", opens = true) },
    onClick = { page.open(Body.Picture, s.id) }
)

// The tasks its builder works through, in their order.
@Composable
private fun Pieces(task: BuildTask) = Group {
    val now = if (task.state == "building") task.subtasks.indexOfFirst { !it.done } else -1
    task.subtasks.forEachIndexed { i, s ->
        if (i > 0) Hairline()
        StateRow(WorkRow(i, s.name, if (s.done) Mark.Done else if (i == now) Mark.Working else Mark.Waiting, null))
    }
}

// The page of its build: the tasks under the name of their group when it has several, and what you added later.
@Composable
internal fun WholeBody(page: BuildPage, build: EngineBuild, part: BuildPart, n: Int, modifier: Modifier = Modifier) {
    // The agent that builds it asks on this page, also while it fixes something.
    val asks = rememberAsks(page, build).filter { it.n in part.tasks }
    val at = asks.mapNotNull { it.n }.toSet()
    val tasks = remember(build, part) { tasksOf(build, part) }
    val first = tasks.firstOrNull { it.n == n }
    val groups = remember(build, part, at) { groupRows(build, part, at) }
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "top") {
            StepTop(page, build, "Build", "Builder", agentAt(build, n), tasks.flatMap { it.tries })
        }
        item(key = "cards") { Cards(page, build, waitingAt(build, n, asks)) }
        item(key = "back") { SendBack(page, build, returnable(build, n)) }
        if (groups.isEmpty() && !first?.subtasks.isNullOrEmpty()) {
            item(key = "tasks") {
                SectionHeader("Tasks")
                Pieces(first)
            }
        }
        items(groups, key = { (t) -> "group-${t.n}" }) { (t, row) ->
            val waits = row.mark == Mark.Waiting && build.state !in ENDED
            // Its builder's chat, unless that is the one at the top.
            val opens = t.tries.isNotEmpty() && t.n != agentAt(build, n)
            val chat = if (opens) Modifier.clickable { page.open(Body.Agent, "${t.n}") } else Modifier
            SectionHeader(row.name, action = {
                Ending(t.why?.takeIf { waits } ?: statusOf(row), opens, chat.heightIn(min = Tokens.touch))
            })
            Pieces(t)
        }
        item(key = "added") { Column { Rows(page, "Added later", laterRows(build, part, at, fixes = false), "Done") } }
    }
}

// The page of its review: what that fixed and sent back, and the screens it looked at.
@Composable
internal fun ReviewedBody(page: BuildPage, build: EngineBuild, part: BuildPart, modifier: Modifier = Modifier) {
    val steps = remember(build, part) { stepsOf(build, part) }
    val asks = rememberAsks(page, build).filter { q -> steps.any { it.n == q.n } }
    val at = asks.mapNotNull { it.n }.toSet()
    // Only while the check is not well.
    val tests = testRow(build, part, at)?.takeIf { it.word != null }
    val screens = build.screens.filter { it.id in part.screens }.zip(screenRows(build, part))
    val agent = steps.lastOrNull()?.let { agentAt(build, it.n) } ?: return
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "top") { StepTop(page, build, "Review", "Reviewer", agent, steps.flatMap { it.tries }) }
        steps.last().problem?.let { item(key = "problem") { PageText(it) } }
        item(key = "asks") { QuestionPanel(page, build, asks) }
        if (tests != null) item(key = "tests") { Group { StateRow(WorkRow(0, tests.name, tests.mark, tests.word)) } }
        item(key = "fixed") { Column { Bullets("Fixed by the review", fixedIn(build, part)) } }
        item(key = "back") {
            Column { Rows(page, "Sent back to the build", laterRows(build, part, at, fixes = true), "Fixed") }
        }
        if (screens.isNotEmpty()) {
            item(key = "screens") {
                SectionHeader("Screens")
                Group {
                    screens.forEachIndexed { i, (s, row) ->
                        if (i > 0) Hairline()
                        StateRow(WorkRow(0, s.name, row.mark, row.word), appOf(s), "Looks right") {
                            page.open(Body.Picture, s.id)
                        }
                    }
                }
            }
        }
    }
}
