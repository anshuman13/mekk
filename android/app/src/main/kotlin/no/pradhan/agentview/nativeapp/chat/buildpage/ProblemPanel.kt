package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.answerBuild
import no.pradhan.agentview.nativeapp.chat.composer.answeredLine
import no.pradhan.agentview.nativeapp.chat.composer.moreAfter
import no.pradhan.agentview.nativeapp.chat.work.plainTitle
import no.pradhan.agentview.nativeapp.net.BuildActs
import no.pradhan.agentview.nativeapp.net.BuildProblem
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ui.FootButton

private const val LEAVE = "Leave it"
private const val FIX = "Fix it"

internal fun problemKey(build: EngineBuild, problem: BuildProblem) = "${build.id} problem ${problem.id}"

// What waits for you without a question: its title, why, and the buttons with the main one last. more: how many come
// after it.
@Composable
internal fun WaitsFor(title: String, texts: List<String>, more: Int, buttons: (@Composable () -> Unit)?) =
    Column(Modifier.padding(vertical = Tokens.sp4), Arrangement.spacedBy(Tokens.sp5)) {
        Column(Modifier.padding(horizontal = Tokens.headPad), Arrangement.spacedBy(Tokens.sp2)) {
            moreAfter(more)?.let { Text(it, style = Type.footnote, color = palette.fgMuted) }
            CardTitle(title)
            texts.forEach { Text(it, style = Type.subheadline, color = palette.fgMuted) }
        }
        if (buttons != null) ButtonsAcross(Modifier.padding(horizontal = Tokens.listPad), buttons)
    }

// What is still wrong with a feature. from: it names its task or feature.
@Composable
internal fun ProblemPanel(page: BuildPage, build: EngineBuild, problem: BuildProblem, more: Int, from: Boolean) {
    val answer = { label: String ->
        val act = BuildActs.problem(problem.id, again = label == FIX)
        page.hub.answerBuild(problemKey(build, problem), page.chat, build.id, answeredLine(listOf(label)), act)
    }
    val where = if (from) whereOf(build, problem)?.let { " in $it" }.orEmpty() else ""
    val enabled = !page.hub.readOnly
    WaitsFor(problemTitle(problem) + where, problem.texts, more) {
        FootButton(LEAVE, { answer(LEAVE) }, enabled = enabled)
        if (takesWork(build)) FootButton(FIX, { answer(FIX) }, filled = true, enabled = enabled)
    }
}

private fun whereOf(build: EngineBuild, problem: BuildProblem) =
    build.tasks.firstOrNull { it.n == problem.task }?.let { plainTitle(it.text) }
        ?: build.parts.firstOrNull { it.id == problem.feature }?.name
