package no.pradhan.agentview.nativeapp.chat.buildpage.night

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.chat.buildpage.Body
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.FeatureLine
import no.pradhan.agentview.nativeapp.chat.buildpage.PartName
import no.pradhan.agentview.nativeapp.chat.buildpage.TaskLine
import no.pradhan.agentview.nativeapp.chat.buildpage.foundRows
import no.pradhan.agentview.nativeapp.chat.buildpage.lookRow
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.net.NightEvent
import no.pradhan.agentview.nativeapp.ui.PageLine

@Composable
internal fun NightLine(build: EngineBuild, now: Long) {
    nightLine(build, now)?.let { PageLine(it, Modifier.padding(bottom = Tokens.sp4)) }
}

// Under the features you asked for: what the build found by itself, and what happened by the clock, newest first.
internal fun LazyListScope.nightRows(page: BuildPage, build: EngineBuild, asks: Set<Int>) {
    val planning = page.plan?.takeIf { !it.started }?.slug
    val found = foundRows(build, asks, planning)
    val look = lookRow(build, asks)
    if (found.isNotEmpty() || look != null) item(key = "found") { PartName("Found by itself") }
    items(found, key = { "found-${it.id}" }) { FeatureLine(page, build, it) }
    if (look != null) item(key = "look") { TaskLine(page, look) }
    if (build.night.isNotEmpty()) item(key = "night") { PartName("The night") }
    items(build.night.asReversed()) { Happened(it, opens(page, build, it)) }
}

private fun opens(page: BuildPage, build: EngineBuild, event: NightEvent): (() -> Unit)? {
    val look = if (event.look) lookAt(build) else null
    // A build with one feature is on its page already.
    val part = build.parts.firstOrNull { it.id == event.feature }?.takeIf { build.parts.size > 1 }
    return when {
        look != null -> ({ page.open(Body.Task, "$look") })
        part != null -> ({ page.open(Body.Part, part.id) })
        else -> null
    }
}

@Composable
private fun Happened(event: NightEvent, onOpen: (() -> Unit)?) = Row(
    Modifier.fillMaxWidth().then(if (onOpen == null) Modifier else Modifier.clickable(onClick = onOpen))
        .padding(horizontal = Tokens.headPad, vertical = Tokens.sp4),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp5),
    verticalAlignment = Alignment.CenterVertically
) {
    Box(Modifier.size(Tokens.dot).border(Tokens.stroke, palette.fgMuted, CircleShape))
    val line = "${event.text} \u00b7 ${clock(event.at)}"
    Text(line, Modifier.weight(1f), style = Type.subheadline, color = palette.fgMuted)
}
