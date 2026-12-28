package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Cards
import no.pradhan.agentview.nativeapp.chat.buildpage.night.NightLine
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Waiting
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Why
import no.pradhan.agentview.nativeapp.chat.buildpage.night.isNight
import no.pradhan.agentview.nativeapp.chat.buildpage.night.missingFeature
import no.pradhan.agentview.nativeapp.chat.buildpage.night.nightRows
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.Behaviour
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.BehaviourLine
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.Looks
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.behaviours
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.builtLook
import no.pradhan.agentview.nativeapp.chat.buildpage.task.Steps
import no.pradhan.agentview.nativeapp.chat.design.isDarkApp
import no.pradhan.agentview.nativeapp.net.BuildActs
import no.pradhan.agentview.nativeapp.net.BuildPart
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle

// The page of a feature that is built: the page of its plan, with what it asks you first and how far each task is.
@Composable
internal fun FeatureBody(page: BuildPage, build: EngineBuild, part: BuildPart, modifier: Modifier = Modifier) {
    val dark = isDarkApp(page.hub)
    val asks = asksOf(build, part, rememberAsks(page, build))
    val now = System.currentTimeMillis()
    val missing = if (asks.isEmpty()) missingFeature(build, part, now) else null
    val alone = onlyFeature(build) != null
    val asked = remember(asks) { asks.mapNotNull { it.n }.toSet() }
    val looks = remember(build, part, dark) {
        builtScreens(page.chat, build, build.screens.filter { it.id in part.screens }, dark)
            .map { (s, shot) -> builtLook(s, shot) }
    }
    // The plan tells more of a build with one feature.
    val plan = page.plan?.takeIf { it.slug == build.plan && alone }
    val lines = remember(plan) { plan?.let(::behaviours).orEmpty() }
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "name") { LargeTitle(if (alone) build.title else part.name) }
        if (alone) item(key = "line") { NightLine(build, now) }
        item(key = "cards") { Cards(page, build, Waiting(asks, listOfNotNull(missing), problemsOf(build, part))) }
        item(key = "text") { PageText(plan?.goal?.ifEmpty { null } ?: part.text) }
        item(key = "why") { Why(part) }
        work(page, build, part, asked)
        if (looks.isNotEmpty()) item(key = "looks") { Looks(page, part.id, looks) }
        behaves(lines)
        if (alone) nightRows(page, build, asked)
    }
}

// How far it is: its tasks, or the steps of one that an agent builds whole.
private fun LazyListScope.work(page: BuildPage, build: EngineBuild, part: BuildPart, asked: Set<Int>) {
    if (part.whole) return item(key = "steps") { Steps(page, build, part, asked) }
    item(key = "tasks") { PartName("Tasks") }
    items(workRows(build, part, asked), key = { "row-${it.n}" }) { TaskLine(page, it) }
}

private fun LazyListScope.behaves(lines: List<Behaviour>) {
    if (lines.isNotEmpty()) item(key = "behaves") { PartName("How it behaves") }
    items(lines) { BehaviourLine(it) }
}

// What you write goes to the chat. A finished feature has Open it and Send back, and what the build found by itself has
// Remove once the night is over.
@Composable
internal fun FeatureBar(page: BuildPage, build: EngineBuild, part: BuildPart) {
    val tried = remember(build, part) { triedOf(build, part) != null && part.found == null }
    val gone = part.found != null && part.state == "done" && !isNight(build, System.currentTimeMillis())
    when {
        gone -> FootButtons(page.hub.shell.snackFloor) { Remove(page, build, part) }
        tried -> {
            val back = remember(build, part) { returnableOf(build, part) }
            FootButtons(page.hub.shell.snackFloor) {
                if (back.isNotEmpty()) SendBackButton(page)
                OpenIt(page, part.id)
            }
            SendBack(page, build, back)
        }
        onlyFeature(build) != null -> TalkBar(page)
        else -> TalkBar(page) { page.talkAbout("\u201c${part.name}\u201d: ") }
    }
}

@Composable
private fun Remove(page: BuildPage, build: EngineBuild, part: BuildPart) {
    // Until the next read of the build.
    var sending by remember(build) { mutableStateOf(false) }
    FootButton("Remove", {
        sending = true
        page.tellBuild(BuildActs.remove(part.id)) { taken -> if (!taken) sending = false }
    }, enabled = !sending && !page.hub.readOnly)
}
