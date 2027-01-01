package no.pradhan.agentview.nativeapp.chat.composer

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.HeldAnswer

// One line over the box: what it says, and at its end what you can do. Every such line looks like this.
@Composable
internal fun LineOverBox(
    text: String,
    modifier: Modifier = Modifier,
    icon: String? = null,
    tint: Color = palette.fgMuted,
    lines: Int = 2,
    action: @Composable RowScope.() -> Unit
) = Row(
    modifier.fillMaxWidth().heightIn(min = Tokens.touch).clip(RoundedCornerShape(Tokens.radiusSheet))
        .background(palette.groupCard).padding(start = Tokens.sp7, end = Tokens.sp4).padding(vertical = Tokens.sp2),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    icon?.let { TileworkIcon(it, null, Tokens.icon, tint = tint) }
    OneLine(text, Modifier.weight(1f), style = Type.subheadline, color = palette.fg, inRow = true, lines = lines)
    action()
}

// As wide as the box.
internal val overBox = Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp2)

// What you answered, in the place of its card. Undo brings the card back.
@Composable
internal fun HeldLine(held: HeldAnswer, onUndo: () -> Unit, modifier: Modifier = Modifier) =
    LineOverBox(held.line, modifier) { if (!held.sent) Button("Undo", onUndo, size = ButtonSize.Sm) }
