package no.pradhan.agentview.nativeapp.codex.board.look

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.RoundBtn
import io.github.anshuman13.tilework.RoundCard
import io.github.anshuman13.tilework.RoundRow
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.themeShape
import no.pradhan.agentview.nativeapp.codex.board.Column
import no.pradhan.agentview.nativeapp.codex.board.PROJECT_ICON
import no.pradhan.agentview.nativeapp.codex.board.mark
import no.pradhan.agentview.nativeapp.codex.board.projectLabel
import androidx.compose.foundation.layout.Column as Stack

private class Value(val id: String, val label: String, val icon: String)

// What the tasks can be filtered by, with its values.
private enum class By(val label: String, val icon: String) {
    Project("Project", PROJECT_ICON),
    Status("Status", "mark-half");

    fun of(look: Look) = if (this == Project) look.projects else look.status

    fun with(look: Look, pass: Pass) = if (this == Project) look.copy(projects = pass) else look.copy(status = pass)

    fun values(projects: List<String>) = when (this) {
        Project -> (projects + "").map { Value(it, projectLabel(it), icon) }
        Status -> Column.entries.map { Value(it.key, it.label, it.mark) }
    }
}

// The filters that are on, and what the tasks can be filtered by. projects is null on the page of a project.
@Composable
internal fun LookFilter(look: Look, projects: List<String>?, onLook: (Look) -> Unit, onDismiss: () -> Unit) {
    var open by remember { mutableStateOf<By?>(null) }
    var words by remember { mutableStateOf("") }
    val offered = if (projects == null) listOf(By.Status) else By.entries
    val pick = { by: By, value: String ->
        onLook(by.with(look, by.of(look).toggle(value)))
        open = null
        words = ""
    }
    val back = { open = null }.takeIf { open != null }
    Sheet(onDismiss, null, Modifier, padded = false, onBack = back, round = true) {
        Row(Modifier.padding(end = Tokens.listPad), verticalAlignment = Alignment.CenterVertically) {
            SearchField(
                words,
                { words = it },
                "Search all filters",
                Modifier.weight(1f),
                raised = true,
                icon = "funnel-lines"
            )
            RoundBtn("close", "Close", onDismiss)
        }
        Box(Modifier.heightIn(min = Tokens.scrollMax - Tokens.sp24)) {
            Stack {
                val typed = words.trim()
                val by = open
                when {
                    typed.isNotEmpty() -> {
                        val hits = offered.map { b ->
                            b to b.values(projects.orEmpty()).filter { it.label.contains(typed, ignoreCase = true) }
                        }.filter { it.second.isNotEmpty() }
                        if (hits.isEmpty()) EmptyState("No filter has that name")
                        hits.forEach { (b, values) -> Values(b, values, b.of(look)) { pick(b, it) } }
                    }
                    by != null -> Values(by, by.values(projects.orEmpty()), by.of(look)) { pick(by, it) }
                    else -> {
                        Applied(look, offered, projects.orEmpty(), onLook)
                        Heading("All filters")
                        RoundCard {
                            offered.forEachIndexed { i, b ->
                                RoundRow(b.label, icon = b.icon, line = i > 0, onClick = { open = b })
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Heading(text: String) = SheetHeading(
    text,
    Modifier.padding(start = Tokens.headPad, top = Tokens.sp12, end = Tokens.headPad, bottom = Tokens.sp4)
)

@Composable
private fun Values(by: By, values: List<Value>, pass: Pass, onPick: (String) -> Unit) {
    Heading(by.label)
    RoundCard {
        values.forEachIndexed { i, v ->
            val on = v.id in pass.values
            RoundRow(v.label, icon = v.icon, line = i > 0, onClick = { onPick(v.id) }) {
                if (on) TileworkIcon("check", "Selected", Tokens.icon, tint = palette.fgStrong)
            }
        }
    }
}

@Composable
private fun Applied(look: Look, offered: List<By>, projects: List<String>, onLook: (Look) -> Unit) {
    val on = offered.filter { it.of(look).on }
    if (on.isEmpty()) return
    Heading("Applied filters")
    RoundCard {
        on.forEach { by ->
            val pass = by.of(look)
            val picked = by.values(projects).filter { it.id in pass.values }
            AppliedRow(by.label, pass, picked, { onLook(by.with(look, pass.copy(not = !pass.not))) }) {
                onLook(by.with(look, Pass()))
            }
        }
    }
}

// A filter that is on: a tap on "is" turns it around.
@Composable
private fun AppliedRow(label: String, pass: Pass, picked: List<Value>, onTurn: () -> Unit, onClear: () -> Unit) = Row(
    Modifier.fillMaxWidth().heightIn(min = Tokens.rowOne).padding(start = Tokens.listPad),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp6)
) {
    Text(label, style = Type.body.copy(fontWeight = FontWeight.Medium))
    Part(Modifier.clickable(role = Role.Button, onClickLabel = "Turn around", onClick = onTurn)) {
        Text(pass.how, Modifier.padding(horizontal = Tokens.sp2), style = Type.callout, color = palette.fgMuted)
    }
    Part(Modifier.weight(1f, fill = false)) {
        picked.firstOrNull()?.let { TileworkIcon(it.icon, null, Tokens.stateIcon, tint = palette.fgMuted) }
        OneLine(picked.joinToString(", ") { it.label }, style = Type.callout, color = palette.fg)
    }
    Spacer(Modifier.weight(1f))
    IconBtn("close", "Remove the filter", onClear, tint = palette.fgStrong)
}

@Composable
private fun Part(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) = Row(
    Modifier.clip(CircleShape).background(palette.fill).then(modifier).heightIn(min = themeShape.chip.height)
        .padding(horizontal = Tokens.sp3),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp2),
    content = content
)
