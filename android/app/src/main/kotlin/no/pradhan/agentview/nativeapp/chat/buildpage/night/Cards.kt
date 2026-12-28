package no.pradhan.agentview.nativeapp.chat.buildpage.night

import androidx.compose.runtime.Composable
import io.github.anshuman13.tilework.Rest
import kotlinx.serialization.json.JsonObject
import no.pradhan.agentview.nativeapp.app.hub.answerBuild
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.ProblemPanel
import no.pradhan.agentview.nativeapp.chat.buildpage.QuestionPanel
import no.pradhan.agentview.nativeapp.chat.buildpage.WaitsFor
import no.pradhan.agentview.nativeapp.chat.buildpage.problemKey
import no.pradhan.agentview.nativeapp.chat.composer.answeredLine
import no.pradhan.agentview.nativeapp.net.BuildActs
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ui.FootButton

private const val OUT = "Leave it out"

// One of them at a time. from: each names what it is about.
@Composable
internal fun Cards(page: BuildPage, build: EngineBuild, all: Waiting, from: Boolean = false) {
    val held = { key: String -> page.hub.answers.of(key) != null }
    val keys = all.missing.flatMap { keysOf(build, it) }.distinct() + all.problems.map { problemKey(build, it) }
    val open = all.missing.filter { keysOf(build, it).none(held) }
    val problems = all.problems.filterNot { held(problemKey(build, it)) }
    val later = open.size + problems.size
    val missing = open.firstOrNull()
    val problem = problems.firstOrNull()
    QuestionPanel(page, build, all.asks, later, from, given = keys.filter(held)) {
        when {
            missing != null -> Rest(missing.name) { NotBuiltPanel(page, build, missing, later - 1, from) }
            problem != null -> Rest(problem.id) { ProblemPanel(page, build, problem, later - 1, from) }
        }
    }
}

// What the answer to a card is held under. Build the rest answers all of them.
private fun outKey(build: EngineBuild, missing: Missing) = "${build.id} out ${missing.feature} ${missing.task}"

private fun restKey(build: EngineBuild) = "${build.id} rest"

private fun keysOf(build: EngineBuild, missing: Missing) =
    listOfNotNull(outKey(build, missing), missing.again?.let { restKey(build) })

@Composable
private fun NotBuiltPanel(page: BuildPage, build: EngineBuild, missing: Missing, more: Int, from: Boolean) {
    val tell = { key: String, label: String, act: JsonObject ->
        page.hub.answerBuild(key, page.chat, build.id, answeredLine(listOf(label)), act)
    }
    val out = { leaveOut(missing)?.let { tell(outKey(build, missing), OUT, it) } }
    val again = { missing.again?.let { tell(restKey(build), it, BuildActs.buildRest()) } }
    val enabled = !page.hub.readOnly
    val title = if (from) missing.title.replaceFirst("This feature", missing.name) else missing.title
    val buttons: @Composable () -> Unit = {
        if (missing.out) FootButton(OUT, { out() }, enabled = enabled)
        missing.again?.let { FootButton(it, { again() }, filled = true, enabled = enabled) }
    }
    WaitsFor(title, listOf(missing.text), more, buttons.takeIf { missing.out || missing.again != null })
}

private fun leaveOut(missing: Missing): JsonObject? =
    missing.feature?.let(BuildActs::leaveOut) ?: missing.task?.let(BuildActs::setAside)
