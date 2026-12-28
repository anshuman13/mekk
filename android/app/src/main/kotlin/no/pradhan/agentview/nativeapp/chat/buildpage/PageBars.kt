package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.chat.composer.BoxFrame
import no.pradhan.agentview.nativeapp.chat.composer.SendCircle

// The bar at the foot of the page. A body has one of these or its own buttons.

private const val BOX_LINES = 5

// Buttons, or whatever else a body needs there.
@Composable
internal fun PageBar(
    page: BuildPage,
    modifier: Modifier = Modifier,
    align: Alignment.Vertical = Alignment.CenterVertically,
    content: @Composable RowScope.() -> Unit
) = Row(
    modifier.aboveSnacks(page.hub.shell.snackFloor).fillMaxWidth()
        .padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
    verticalAlignment = align,
    content = content
)

@Composable
private fun Modifier.messageBox(): Modifier {
    val shape = RoundedCornerShape(Tokens.touch / 2)
    return heightIn(min = Tokens.touch).clip(shape).background(palette.raised)
        .border(BorderStroke(Tokens.hairline, palette.borderCard), shape)
        .padding(horizontal = Tokens.sp8, vertical = Tokens.sp4)
}

// A box that opens the conversation or the session of an agent, where you write.
@Composable
internal fun TalkBar(page: BuildPage, words: String = "Write to the build", onTap: () -> Unit = page::talk) = BoxFrame(
    open = false,
    Modifier.aboveSnacks(page.hub.shell.snackFloor).padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)
) {
    Box(
        Modifier.fillMaxWidth().heightIn(min = Tokens.roundRow)
            .clickable(role = Role.Button, onClickLabel = "Open the session", onClick = onTap)
            .padding(horizontal = Tokens.sp8),
        contentAlignment = Alignment.CenterStart
    ) { OneLine(words, color = palette.fgMuted, inRow = true, popup = false) }
}

// What is typed in a box.
@Stable
internal class Typed(text: String = "") {
    var text by mutableStateOf(text)

    companion object {
        val saver = Saver<Typed, String>({ it.text }, { Typed(it) })
    }
}

// A box to write in. What you typed stays under `key` until onSend says it was taken. alone: it may be sent empty,
// such as when notes go along. typed: what the box holds, for a body that needs it
// too.
@Composable
internal fun WriteBar(
    page: BuildPage,
    key: String,
    hint: String,
    alone: Boolean = false,
    typed: Typed = rememberSaveable(key, saver = Typed.saver) { Typed() },
    onSend: (text: String, done: (Boolean) -> Unit) -> Unit
) {
    var sending by remember(key) { mutableStateOf(false) }
    val canSend = !page.hub.readOnly && !sending && (alone || typed.text.isNotBlank())
    PageBar(page, align = Alignment.Bottom) {
        Box(Modifier.weight(1f).messageBox(), contentAlignment = Alignment.CenterStart) {
            InlineField(
                typed.text,
                { typed.text = it },
                hint,
                Modifier.fillMaxWidth(),
                placeholder = hint,
                maxLines = BOX_LINES
            )
        }
        SendTyped(canSend, sending) {
            sending = true
            onSend(typed.text.trim()) { sent ->
                sending = false
                if (sent) typed.text = ""
            }
        }
    }
}

// Only there when something can go out, or is on its way.
@Composable
private fun SendTyped(canSend: Boolean, sending: Boolean, onSend: () -> Unit) {
    if (!canSend && !sending) return
    SendCircle("Send", canSend, onSend) {
        TileworkIcon("arrow-up", null, Tokens.iconLg, tint = if (canSend) palette.bg else palette.fgMuted)
    }
}
