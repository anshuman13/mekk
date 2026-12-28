package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Cards
import no.pradhan.agentview.nativeapp.chat.buildpage.night.NightLine
import no.pradhan.agentview.nativeapp.chat.buildpage.night.Waiting
import no.pradhan.agentview.nativeapp.chat.buildpage.night.isNight
import no.pradhan.agentview.nativeapp.chat.buildpage.night.missingNow
import no.pradhan.agentview.nativeapp.chat.buildpage.night.nightRows
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.sentence
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle

// The page of a build with several features: what it asks you first, then a row per feature, which opens it.
@Composable
internal fun RunningBody(page: BuildPage, build: EngineBuild, modifier: Modifier = Modifier) {
    val asks = rememberAsks(page, build)
    val now = System.currentTimeMillis()
    val at = remember(asks) { asks.mapNotNull { it.n }.toSet() }
    val features = remember(build, at) { featureRows(build, at) }
    val rest = remember(build, at) { buildRows(build, at) }
    val goal = page.plan?.takeIf { it.slug == build.plan }?.goal.orEmpty()
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "name") { LargeTitle(build.title) }
        item(key = "line") { NightLine(build, now) }
        // At night nothing asks for you here. The page of a feature still has its question.
        if (!isNight(build, now)) item(key = "cards") { Cards(page, build, waitingIn(build, asks, now), from = true) }
        if (goal.isNotEmpty()) item(key = "goal") { PageText(goal) }
        item(key = "features") { PartName("Features") }
        items(features, key = { "feature-${it.id}" }) { FeatureLine(page, build, it) }
        items(rest, key = { "row-${it.n}" }) { TaskLine(page, it) }
        nightRows(page, build, at)
    }
}

// What the build found says why it did.
@Composable
internal fun FeatureLine(page: BuildPage, build: EngineBuild, row: FeatureRow) {
    val part = build.parts.firstOrNull { it.id == row.id }
    val under = sentence(part?.found?.why ?: part?.text.orEmpty())
    WorkLine(row.name, row.word, { page.open(Body.Part, row.id) }, row.mark, under)
}

private fun waitingIn(b: EngineBuild, asks: List<Question>, now: Long): Waiting {
    val asked = asks.mapNotNull { q -> q.n?.let { featureOf(b, it) }?.id }.toSet()
    return Waiting(asks, missingNow(b, asked, now), b.problems)
}

@Composable
internal fun RunningBar(page: BuildPage, build: EngineBuild) {
    val asks = rememberAsks(page, build)
    // The result comes after what waits for you.
    val tried = remember(build, asks) {
        triedOf(build, null)?.takeIf { waitingIn(build, asks, System.currentTimeMillis()).count == build.problems.size }
    }
    if (tried == null) TalkBar(page) else FootButtons(page.hub.shell.snackFloor) { OpenIt(page, "") }
}
