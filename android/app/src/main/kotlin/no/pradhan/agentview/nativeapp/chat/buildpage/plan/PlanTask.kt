package no.pradhan.agentview.nativeapp.chat.buildpage.plan

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.PartName
import no.pradhan.agentview.nativeapp.chat.buildpage.checksOf
import no.pradhan.agentview.nativeapp.chat.buildpage.task.Checks
import no.pradhan.agentview.nativeapp.chat.buildpage.task.Subtasks
import no.pradhan.agentview.nativeapp.net.BuildPlan
import no.pradhan.agentview.nativeapp.net.PlanTask
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Markdown

// The page of a task that is planned: its text, its own drawings, how it is checked and what comes before it.
@Composable
internal fun PlanTaskBody(page: BuildPage, plan: BuildPlan, task: PlanTask, modifier: Modifier = Modifier) {
    val drawn = remember(page.chat, plan) { drawnScreens(page.chat, plan) }
    val own = drawn.filter { it.screen.id in task.screens }
    val before = remember(plan, task) { planTasks(plan).filter { it.id in task.after } }
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "text") {
            LargeTitle(task.name)
            Markdown(task.what, Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp2))
        }
        if (own.isNotEmpty()) item(key = "drawings") { Looks(page, "task-${task.n}", own.map { it.look() }) }
        item(key = "subtasks") { Subtasks(page, task.n, task.subtasks) }
        if (task.done.isNotBlank()) item(key = "done") { Checks(checksOf(task.done), done = false) }
        if (before.isNotEmpty()) item(key = "after") { PartName("Starts after") }
        taskRows(page, before)
    }
}
