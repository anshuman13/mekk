package no.pradhan.agentview.nativeapp.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import io.github.anshuman13.tilework.Chevron
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// What the pages of Settings are built from: the page, a card of rows under its name, and a row with a few choices.

@Composable
internal fun SettingsPage(
    title: String,
    onBack: () -> Unit,
    where: String = "Settings",
    actions: (@Composable RowScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit
) = Column(Modifier.fillMaxSize()) {
    WhereHeader(null, where, onBack, actions)
    ScrolledPage(title, content)
}

@Composable
internal fun ColumnScope.ScrolledPage(title: String, content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp16)) {
        LargeTitle(title)
        content()
    }

// Rows in one card, with a line between them. One that is null is left out.
@Composable
internal fun RowGroup(label: String?, vararg rows: (@Composable () -> Unit)?) = RowGroup(label, rows.toList())

@Composable
internal fun RowGroup(label: String?, rows: List<(@Composable () -> Unit)?>) {
    if (label != null) GroupName(label, first = true)
    Group(Modifier.padding(top = Tokens.sp4)) {
        rows.filterNotNull().forEachIndexed { i, row ->
            if (i > 0) Hairline()
            row()
        }
    }
}

// A muted line under a card.
@Composable
internal fun GroupHint(text: String) = Text(
    text,
    Modifier.padding(horizontal = Tokens.headPad).padding(bottom = Tokens.sp4),
    style = Type.meta,
    color = palette.fgMuted
)

// One of a few values, with the dot of a colour before its name.
internal class SettingChoice(val id: String, val label: String, val dot: Color? = null)

// A setting with a few choices: the row shows the current one and a tap opens them all in a menu. `under` is a short
// line in the row, and `off` a choice that can't be picked.
@Composable
internal fun ChoiceSetting(
    label: String,
    choices: List<Pair<String, String>>,
    current: String,
    under: String? = null,
    off: String? = null,
    onPick: (String) -> Unit
) {
    var open by remember { mutableStateOf(false) }
    Box {
        val value = choices.firstOrNull { it.first == current }?.second.orEmpty()
        SettingsRow(label, hint = under, value = value, onClick = { open = true })
        Box(Modifier.align(Alignment.BottomEnd).padding(end = Tokens.listPad)) {
            Menu(open, { open = false }) {
                choices.forEach { (value, text) ->
                    MenuItem(text, "", {
                        open = false
                        onPick(value)
                    }, enabled = value != off, checked = value == current)
                }
            }
        }
    }
}

// The same for colours, each with its dot.
@Composable
internal fun ColourSetting(label: String, choices: List<SettingChoice>, current: String, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val now = choices.firstOrNull { it.id == current }
    Box {
        ListRow(label, trailing = {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
                verticalAlignment = Alignment.CenterVertically
            ) {
                now?.dot?.let { Dot(it) }
                Chevron(count = now?.label)
            }
        }, onClick = { open = true })
        Box(Modifier.align(Alignment.BottomEnd).padding(end = Tokens.listPad)) {
            Menu(open, { open = false }) {
                choices.forEach { c ->
                    ColourItem(c, c.id == current) {
                        open = false
                        onPick(c.id)
                    }
                }
            }
        }
    }
}

@Composable
private fun Dot(color: Color) = Box(Modifier.size(Tokens.dot).background(color, CircleShape))

@Composable
private fun ColourItem(c: SettingChoice, on: Boolean, onPick: () -> Unit) = Row(
    Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onPick).semantics { selected = on }
        .heightIn(min = Tokens.touch).padding(horizontal = Tokens.sp8),
    Arrangement.spacedBy(Tokens.sp6),
    Alignment.CenterVertically
) {
    c.dot?.let { Dot(it) }
    Text(c.label, Modifier.weight(1f), style = Type.body, color = palette.fg)
    if (on) TileworkIcon("check", null, Tokens.iconSm, tint = palette.fg)
}
