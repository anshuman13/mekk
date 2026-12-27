package no.pradhan.agentview.nativeapp.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette

// A mark with a title, a line under it and small buttons, in a box of its own.
@Composable
fun NoteBox(
    icon: String,
    tint: Color,
    title: String,
    modifier: Modifier = Modifier,
    text: String = "",
    buttons: List<NamedPress> = emptyList(),
    enabled: Boolean = true,
    more: @Composable () -> Unit = {}
) = Panel(modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp6)) {
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        TileworkIcon(icon, null, Tokens.icon, Modifier.padding(top = Tokens.sp1), tint = tint)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Tokens.sp2)) {
            Text(title, style = Type.headline, color = palette.fgStrong)
            if (text.isNotEmpty()) Text(text, style = Type.subheadline, color = palette.fgMuted)
            more()
            if (buttons.isNotEmpty()) {
                FlowRow(Modifier.padding(top = Tokens.sp3), horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
                    buttons.forEach { Button(it.label, it.run, size = ButtonSize.Sm, enabled = enabled) }
                }
            }
        }
    }
}
