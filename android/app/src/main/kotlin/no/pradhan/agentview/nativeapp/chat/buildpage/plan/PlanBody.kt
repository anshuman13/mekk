package no.pradhan.agentview.nativeapp.chat.buildpage.plan

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.chat.buildpage.Body
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.Mark
import no.pradhan.agentview.nativeapp.chat.buildpage.PageText
import no.pradhan.agentview.nativeapp.chat.buildpage.PartName
import no.pradhan.agentview.nativeapp.chat.buildpage.TalkBar
import no.pradhan.agentview.nativeapp.chat.buildpage.WorkLine
import no.pradhan.agentview.nativeapp.net.BuildPlan
import no.pradhan.agentview.nativeapp.net.PlanActs
import no.pradhan.agentview.nativeapp.net.PlanPart
import no.pradhan.agentview.nativeapp.net.PlanTask
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Markdown

// A plan with several features opens on their list.
@Composable
internal fun PlanBody(page: BuildPage, plan: BuildPlan, modifier: Modifier = Modifier) {
    val part = plan.parts.singleOrNull() ?: return PlanFeatures(page, plan, modifier)
    PlanPartBody(page, plan, part, modifier)
}

@Composable
private fun PlanFeatures(page: BuildPage, plan: BuildPlan, modifier: Modifier = Modifier) {
    val lines = remember(plan) { behaviours(plan) }
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "name") { PlanTop(plan) }
        if (plan.goal.isNotEmpty()) item(key = "goal") { PageText(plan.goal) }
        item(key = "features") { PartName("Features") }
        items(plan.parts, key = { "part-${it.id}" }) { p ->
            WorkLine(p.name, null, { page.open(Body.Part, p.id) }, Mark.Waiting, sentence(p.notice))
        }
        behaviour(page, plan, lines)
    }
}

// Its name, and before anything of the plan the check command that runs when you build it.
@Composable
private fun PlanTop(plan: BuildPlan) = Column {
    LargeTitle(plan.title)
    if (plan.newCheck && plan.check != null && !plan.started) NewCheck(plan.check)
}

// Whole, however long it is.
@Composable
private fun NewCheck(command: String) = Column(
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4).fillMaxWidth()
        .clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.groupCard)
        .padding(horizontal = Tokens.sp6, vertical = Tokens.sp5),
    verticalArrangement = Arrangement.spacedBy(Tokens.sp2)
) {
    Text("New check after each task", style = Type.footnote, color = palette.fgMuted)
    Text(command, style = Mono, color = palette.fg)
}

private fun LazyListScope.behaviour(page: BuildPage, plan: BuildPlan, lines: List<Behaviour>) {
    if (lines.isNotEmpty()) item(key = "behaves") { PartName("How it behaves") }
    items(lines) { BehaviourLine(it, changeOf(page, plan, it)) }
}

// The page of a feature that is planned: what it does, how it looks and behaves, and its tasks.
@Composable
internal fun PlanPartBody(page: BuildPage, whole: BuildPlan, part: PlanPart, modifier: Modifier = Modifier) {
    val alone = whole.parts.size == 1
    val plan = remember(whole, part) { whole.copy(parts = listOf(part)) }
    val drawn = remember(page.chat, plan) { drawnScreens(page.chat, plan) }
    val tasks = remember(plan) { planTasks(plan) }
    val lines = remember(plan) { behaviours(plan) }
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "name") { if (alone) PlanTop(plan) else LargeTitle(part.name) }
        item(key = "goal") { Agreed(part, if (alone) plan.goal else sentence(part.notice)) }
        if (drawn.isNotEmpty()) item(key = "looks") { Looks(page, part.id, drawn.map { it.look() }) }
        if (alone) behaviour(page, plan, lines)
        // Those of a feature that one agent builds are written when it starts.
        if (part.spec == null) {
            item(key = "tasks") { PartName("Tasks") }
            taskRows(page, tasks)
        }
    }
}

// What was agreed in the chat, or the one line of a plan that has its tasks already.
@Composable
private fun Agreed(part: PlanPart, line: String) {
    if (part.spec != null) {
        Markdown(part.spec, Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp2))
    } else {
        PageText(line)
    }
}

// A decision can be changed in the chat until the build starts.
private fun changeOf(page: BuildPage, plan: BuildPlan, line: Behaviour): (() -> Unit)? {
    val what = line.decision?.what
    if (what == null || plan.started || page.hub.readOnly) return null
    return { page.talkAbout("Change \u201c$what\u201d: ") }
}

@Composable
internal fun BehaviourLine(line: Behaviour, onClick: (() -> Unit)? = null) = Column(
    Modifier.fillMaxWidth()
        .then(if (onClick != null) Modifier.clickable(onClickLabel = "Change it", onClick = onClick) else Modifier)
        .padding(horizontal = Tokens.headPad, vertical = Tokens.sp5)
) {
    Text(line.text, style = Type.body.copy(fontWeight = FontWeight.Medium), color = palette.fgStrong)
    if (line.why.isNotEmpty()) Text(line.why, style = Type.footnote, color = palette.fgMuted)
}

// Each task opens its own page.
internal fun LazyListScope.taskRows(page: BuildPage, tasks: List<PlanTask>) =
    items(tasks, key = { "task-${it.n}" }) { t ->
        WorkLine(t.name, null, { page.open(Body.Task, t.n.toString()) }, Mark.Waiting)
    }

private const val CHANGE = "Say what to change"

// Why Build all has to wait stands over the buttons.
@Composable
internal fun PlanBar(page: BuildPage, plan: BuildPlan) {
    if (plan.started) return TalkBar(page)
    val why = page.notes.waits(plan)
    Column {
        if (plan.account != null) PageText("Runs on ${plan.account}", Type.footnote, palette.fgMuted)
        if (why != null) PageText(why, Type.footnote, palette.fgMuted)
        FootButtons(page.hub.shell.snackFloor) {
            FootButton("Build overnight", { page.night(true) }, enabled = why == null && !page.hub.readOnly)
            BuildAll(page, plan)
        }
    }
}

@Composable
internal fun PlanPartBar(page: BuildPage, plan: BuildPlan, part: PlanPart) =
    if (plan.started) TalkBar(page) else TalkBar(page, CHANGE) { page.talkAbout("\u201c${part.name}\u201d: ") }

@Composable
internal fun PlanTaskBar(page: BuildPage, plan: BuildPlan, task: PlanTask) =
    if (plan.started) TalkBar(page) else TalkBar(page, CHANGE) { page.talkAbout("Task \u201c${task.name}\u201d: ") }

@Composable
private fun BuildAll(page: BuildPage, plan: BuildPlan) {
    var sending by remember { mutableStateOf(false) }
    FootButton(
        "Build all",
        {
            sending = true
            page.tellPlan(PlanActs.approve(plan)) { ok ->
                sending = false
                // Goes on to the build, also when you had picked the plan.
                if (ok) page.pick("")
            }
        },
        filled = true,
        enabled = page.notes.waits(plan) == null && !sending && !page.hub.readOnly
    )
}
