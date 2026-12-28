package no.pradhan.agentview.nativeapp.chat.buildpage.task

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.chat.buildpage.AgentLine
import no.pradhan.agentview.nativeapp.chat.buildpage.Body
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.MESSAGE_AGENT
import no.pradhan.agentview.nativeapp.chat.buildpage.Mark
import no.pradhan.agentview.nativeapp.chat.buildpage.PageText
import no.pradhan.agentview.nativeapp.chat.buildpage.PartName
import no.pradhan.agentview.nativeapp.chat.buildpage.Question
import no.pradhan.agentview.nativeapp.chat.buildpage.SendBack
import no.pradhan.agentview.nativeapp.chat.buildpage.SendBackButton
import no.pradhan.agentview.nativeapp.chat.buildpage.TalkBar
import no.pradhan.agentview.nativeapp.chat.buildpage.TaskLine
import no.pradhan.agentview.nativeapp.chat.buildpage.Work
import no.pradhan.agentview.nativeapp.chat.buildpage.WorkMark
import no.pradhan.agentview.nativeapp.chat.buildpage.WorkRow
import no.pradhan.agentview.nativeapp.chat.buildpage.agentAt
import no.pradhan.agentview.nativeapp.chat.buildpage.builtScreens
import no.pradhan.agentview.nativeapp.chat.buildpage.canWrite
import no.pradhan.agentview.nativeapp.chat.buildpage.checksOf
import no.pradhan.agentview.nativeapp.chat.buildpage.drawingShot
import no.pradhan.agentview.nativeapp.chat.buildpage.homeOf
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Cards
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Waiting
import no.pradhan.agentview.nativeapp.chat.buildpage.night.missingTask
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.Look
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.Looks
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.ShotRow
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.builtLook
import no.pradhan.agentview.nativeapp.chat.buildpage.realShot
import no.pradhan.agentview.nativeapp.chat.buildpage.rememberAsks
import no.pradhan.agentview.nativeapp.chat.buildpage.returnable
import no.pradhan.agentview.nativeapp.chat.buildpage.rowsBefore
import no.pradhan.agentview.nativeapp.chat.buildpage.sentBack
import no.pradhan.agentview.nativeapp.chat.buildpage.workOf
import no.pradhan.agentview.nativeapp.chat.buildpage.workRow
import no.pradhan.agentview.nativeapp.chat.design.isDarkApp
import no.pradhan.agentview.nativeapp.chat.work.plainTitle
import no.pradhan.agentview.nativeapp.net.BuildScreen
import no.pradhan.agentview.nativeapp.net.BuildTask
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Markdown

// The page of a task while it is built and after: its text, what goes on, its own screens, how it is checked and what
// comes before it. A check or review has the same page with what it found.
@Composable
internal fun TaskBody(page: BuildPage, build: EngineBuild, n: Int, modifier: Modifier = Modifier) {
    val work = remember(build, n) { workOf(build, n) } ?: return EmptyState("The task is gone")
    val all = rememberAsks(page, build)
    val asks = all.filter { q -> q.n?.let { homeOf(build, it) } == n }
    val row = remember(build, n, asks) { workRow(build, n, asks.mapNotNull { it.n }.toSet()) } ?: return
    val task = build.tasks.firstOrNull { it.n == n }
    val dark = isDarkApp(page.hub)
    val screens = remember(build, n, dark) {
        builtScreens(page.chat, build, build.screens.filter { n in it.tasks }, dark)
    }
    val checks = remember(task) { checksOf(task?.done.orEmpty()) }
    val before = remember(build, n, all) { rowsBefore(build, n, all.mapNotNull { it.n }.toSet()) }
    val text = textOf(work, task)
    // One without a card, such as in a build that asks nothing.
    val back = remember(build, n) { sentBack(build, n) }
    val waits = waitingAt(build, n, asks)
    val free = waits.asks.size + waits.missing.size == 0
    val needs = work.needs?.text?.takeIf { free }
    val inset = Modifier.padding(horizontal = Tokens.headPad)
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "name") { LargeTitle(row.name) }
        if (free && back.isEmpty()) item(key = "now") { Now(page, row, work) }
        if (text.isNotEmpty()) item(key = "text") { Markdown(text, inset.padding(vertical = Tokens.sp2)) }
        if (needs != null) item(key = "needs") { PageText(needs) }
        item(key = "cards") { Cards(page, build, waits) }
        items(back, key = { "back-${it.id}" }) { SentBack(page, build, it) }
        if (screens.isNotEmpty() && back.isEmpty()) {
            item(key = "screens") { Looks(page, "task-$n", screens.map { (s, shot) -> builtLook(s, shot) }) }
        }
        item(key = "subtasks") { Subtasks(page, n, task?.subtasks.orEmpty(), row.mark == Mark.Working) }
        if (checks.isNotEmpty()) item(key = "done") { Checks(checks, row.mark == Mark.Done) }
        if (before.isNotEmpty()) item(key = "after") { PartName("Starts after") }
        items(before, key = { "row-${it.n}" }) { TaskLine(page, it) }
    }
}

// What the task waits for you with. That its fix failed stands here too.
internal fun waitingAt(build: EngineBuild, n: Int, asks: List<Question>): Waiting {
    val at = agentAt(build, n)
    val failed = build.tasks.firstOrNull { it.n == at }?.takeIf { asks.isEmpty() }
    val missing = failed?.let { missingTask(build, it, System.currentTimeMillis()) }
    return Waiting(asks, listOfNotNull(missing), build.problems.filter { it.task == n })
}

// A step has no text in the plan, so it shows what it found.
private fun textOf(work: Work, task: BuildTask?): String =
    task?.what.orEmpty().ifEmpty { if (work.step) work.notes.joinToString("\n\n") else "" }

// Only while it has a word.
@Composable
private fun Now(page: BuildPage, row: WorkRow, work: Work) {
    val word = row.word ?: return
    val open = { page.open(Body.Agent, "${work.n}") }.takeIf { work.hasAgent }
    AgentLine(word, if (open == null) "" else "Opens the session of its agent", row.mark, open)
}

// What is wrong with a screen that is built again, with its drawing beside the screen as it was built.
@Composable
private fun SentBack(page: BuildPage, build: EngineBuild, screen: BuildScreen) = Column {
    val back = screen.back ?: return@Column
    val dark = isDarkApp(page.hub)
    val state = back.differences.firstOrNull()?.state
    val pair = remember(build, screen, dark) {
        listOf(
            "Drawing" to drawingShot(page.chat, build.id, screen, state),
            "Built" to realShot(page.chat, build.id, screen, dark, state)
        ).mapNotNull { (side, shot) -> shot?.let { side to it } }
    }
    if (back.text.isNotEmpty()) {
        PartName("What you sent back")
        PageText(back.text)
    }
    if (back.differences.isNotEmpty()) PartName("What the review found")
    back.differences.forEach { PageText(it.text) }
    Box(Modifier.padding(vertical = Tokens.sp4)) {
        ShotRow(page, pair.map { (side, shot) -> Look("${screen.id}-$side", side, shot) })
    }
}

// Each is ticked once the task is done.
@Composable
internal fun Checks(checks: List<String>, done: Boolean) = Column {
    PartName("Done when")
    checks.forEach {
        Row(
            Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp4),
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp6)
        ) {
            WorkMark(if (done) Mark.Done else Mark.Waiting)
            Markdown(it, Modifier.weight(1f))
        }
    }
}

// What you write goes to its agent while it takes words, else to the chat. A built screen can be sent back.
@Composable
internal fun TaskBar(page: BuildPage, build: EngineBuild, n: Int) {
    val agent = agentAt(build, n)
    val work = remember(build, agent) { workOf(build, agent) }
    if (work != null && work.hasAgent && canWrite(build, work)) {
        return TalkBar(page, MESSAGE_AGENT, { page.open(Body.Agent, "$agent") })
    }
    val name = build.tasks.firstOrNull { it.n == n }?.let { plainTitle(it.text) }
    val back = returnable(build, n)
    if (back.isNotEmpty()) {
        FootButtons(page.hub.shell.snackFloor) { SendBackButton(page) }
        SendBack(page, build, back)
    } else {
        TalkBar(page) { if (name == null) page.talk() else page.talkAbout("Task \u201c$name\u201d: ") }
    }
}
