package no.pradhan.agentview.nativeapp.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.SnackFloor
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette

// What the pages of one thing have in common: their header, the text under it and the buttons at the foot.

// The top of a page: where it belongs, with an icon.
@Composable
internal fun WhereHeader(
    icon: String?,
    where: String,
    onBack: () -> Unit,
    actions: (@Composable RowScope.() -> Unit)? = null
) = FloatingHeader(
    onBack = onBack,
    shown = { 1f },
    title = {
        if (icon != null) TileworkIcon(icon, null, Tokens.icon, tint = palette.fgMuted)
        OneLine(where, Modifier.weight(1f, fill = false), style = Type.headline, color = palette.fgStrong)
    },
    actions = actions
)

// The muted line under the large title of a page.
@Composable
internal fun PageLine(text: String, modifier: Modifier = Modifier) = Text(
    text,
    modifier.fillMaxWidth().padding(horizontal = Tokens.headPad),
    style = Type.subheadline,
    color = palette.fgMuted
)

@Composable
internal fun SaidText(text: String, modifier: Modifier = Modifier) =
    Markdown(text, modifier.fillMaxWidth().padding(horizontal = Tokens.headPad, vertical = Tokens.sp5))

// The buttons at the bottom of a page.
@Composable
internal fun FootButtons(floor: SnackFloor, content: @Composable () -> Unit) = ButtonsAcross(
    Modifier.aboveSnacks(floor).padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
    content
)

@Composable
internal fun FootButton(label: String, onClick: () -> Unit, filled: Boolean = false, enabled: Boolean = true) = Button(
    label,
    onClick,
    variant = if (filled) ButtonVariant.Filled else ButtonVariant.Raised,
    size = ButtonSize.Lg,
    enabled = enabled
)

// Words of a person or for one, under who and where: "Reply  written by Mordin".
@Composable
internal fun WordsBox(
    who: String,
    note: String,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit
) = Panel(modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4), verticalAlignment = Alignment.CenterVertically) {
        Text(who, style = Type.subheadline.copy(fontWeight = FontWeight.SemiBold), color = palette.fg)
        if (note.isNotEmpty()) OneLine(note, style = Type.subheadline, color = palette.fgMuted)
    }
    content()
}

// What just happened, in place of the buttons it had.
@Composable
internal fun SaysLine(text: String, icon: String = "check", wrong: Boolean = false) = Row(
    Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }
        .padding(horizontal = Tokens.headPad, vertical = Tokens.sp8),
    Arrangement.spacedBy(Tokens.sp6),
    Alignment.CenterVertically
) {
    val ink = if (wrong) palette.err else palette.ok
    TileworkIcon(if (wrong) "error" else icon, null, Tokens.icon, tint = ink)
    Text(text, Modifier.weight(1f), style = Type.body, color = palette.fgMuted)
}
