package no.pradhan.agentview.nativeapp.chat.composer

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.LevelLine
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.notify
import no.pradhan.agentview.nativeapp.chat.voice.Dictation
import no.pradhan.agentview.nativeapp.chat.voice.VoiceControl
import no.pradhan.agentview.nativeapp.chat.voice.rememberVoice

// The box to write in: one shape in one place, on every page that talks to somebody.

// Round while it is one row.
@Composable
internal fun BoxFrame(open: Boolean, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val shape = RoundedCornerShape(if (open) Tokens.radiusRound else Tokens.radiusPill)
    Column(
        modifier.fillMaxWidth().clip(shape).background(palette.raised)
            .border(BorderStroke(Tokens.hairline, palette.borderCard), shape),
        content = content
    )
}

// One row with the controls beside the text, or, when open, the text at full width over them. The field keeps its place
// in the composition, so it keeps the focus when the box opens.
@Composable
internal fun ComposerBox(
    open: Boolean,
    add: @Composable () -> Unit,
    field: @Composable () -> Unit,
    actions: @Composable RowScope.() -> Unit
) {
    Layout({
        Box { add() }
        Box { field() }
        Row(verticalAlignment = Alignment.CenterVertically) { actions() }
    }, Modifier.fillMaxWidth()) { (addBox, fieldBox, actionsBox), limits ->
        val width = limits.maxWidth
        val left = addBox.measure(Constraints())
        val right = actionsBox.measure(Constraints(maxWidth = (width - left.width).coerceAtLeast(0)))
        val controls = maxOf(left.height, right.height)
        val (start, end) = Tokens.sp6.roundToPx().let { if (open) it to it else left.width to right.width }
        val text = fieldBox.measure(Constraints.fixedWidth((width - start - end).coerceAtLeast(0)))
        val top = if (open) text.height else 0
        val height = maxOf(text.height, top + controls)
        layout(width, height) {
            text.placeRelative(start, 0)
            left.placeRelative(0, height - controls)
            right.placeRelative(width - right.width, height - controls)
        }
    }
}

// The box of a page that opens its writing elsewhere: a tap on the words opens it to type, and the mic to speak.
@Composable
internal fun BoxPill(words: String, onType: () -> Unit, onSpeak: () -> Unit, add: @Composable () -> Unit) =
    BoxFrame(open = false, Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = Tokens.roundRow).padding(horizontal = Tokens.gapXs),
            verticalAlignment = Alignment.CenterVertically
        ) {
            add()
            Box(
                Modifier.weight(1f).heightIn(min = Tokens.touch).clickable(role = Role.Button, onClick = onType)
                    .padding(horizontal = Tokens.sp2),
                contentAlignment = Alignment.CenterStart
            ) {
                Text(
                    words,
                    style = Type.body,
                    color = palette.fgMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            IconBtn("mic", "Speak", onSpeak)
        }
    }

// A menu that leaves the keyboard open does not hear Back itself. Back closes the keyboard first, and the menu with it.
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ClosesOnBack(open: Boolean, close: () -> Unit) {
    BackHandler(open, close)
    val shut by rememberUpdatedState(close)
    val ime = WindowInsets.isImeVisible
    LaunchedEffect(ime) { if (!ime) shut() }
}

// The + of a box, with what more a page can add.
@Composable
internal fun AddFiles(attach: Attach, more: List<MenuEntry> = emptyList()) {
    var open by remember { mutableStateOf(false) }
    Box {
        ClosesOnBack(open) { open = false }
        IconBtn("plus", "Add a file", { open = true })
        Menu(open, { open = false }, keepKeyboard = true, round = true) {
            MenuEntries(
                listOf(
                    MenuEntry("Camera", "device-camera", onClick = attach.takePhoto),
                    MenuEntry("Photos", "file-media", onClick = attach.choosePhoto),
                    MenuEntry("Files", "file", onClick = attach.chooseFile)
                ) + more,
                { open = false }
            )
        }
    }
}

// Dictation into a field that is a plain text.
@Stable
internal class FieldDictation(
    val voice: VoiceControl,
    private val words: Dictation,
    private val read: () -> String,
    private val write: (String) -> Unit,
    private val start: () -> Unit
) {
    fun begin() {
        words.begin(read())
        start()
    }

    fun typed(text: String) = words.typed(text, text.length)

    fun cancel() {
        voice.cancel()
        write(words.undo(read(), read().length).first)
    }
}

@Composable
internal fun rememberFieldDictation(hub: Hub, text: String, onText: (String) -> Unit): FieldDictation {
    val latest by rememberUpdatedState(text)
    val put by rememberUpdatedState(onText)
    val words = remember { Dictation() }
    val (voice, start) = rememberVoice(Unit, { spoken, final ->
        words.apply(latest, latest.length, spoken, final)?.let { put(it.first) }
    }, { hub.notify(it) })
    val begin by rememberUpdatedState(start)
    return remember(voice) { FieldDictation(voice, words, { latest }, { put(it) }, { begin() }) }
}

// While it listens: how loud, Stop, and Send, which ends it first.
@Composable
internal fun RowScope.ListeningControls(
    voice: VoiceControl,
    ready: Boolean,
    onStop: (() -> Unit)?,
    onSend: () -> Unit
) {
    LevelLine({ voice.levels }, Modifier.weight(1f).padding(horizontal = Tokens.sp4))
    if (onStop != null) IconBtn("debug-stop", "Stop dictation", onStop)
    SendArrow("Send", ready, onSend)
}

@Composable
internal fun SendArrow(label: String, ready: Boolean, onSend: () -> Unit) = SendCircle(label, ready, onSend) {
    TileworkIcon("arrow-up", null, Tokens.iconLg, tint = if (ready) palette.bg else palette.fgFaint)
}

// What a box that was opened elsewhere does at once.
enum class BoxAsk { Type, Speak }

// Takes what the page before asked of this box: the keyboard or the microphone.
@Composable
internal fun TakeBoxAsk(hub: Hub, focus: FocusRequester, onSpeak: () -> Unit) {
    val asked by hub.shell.boxAsk.collectAsStateWithLifecycle()
    val window = LocalWindowInfo.current
    val keyboard = LocalSoftwareKeyboardController.current
    val speak by rememberUpdatedState(onSpeak)
    LaunchedEffect(asked) {
        val ask = asked ?: return@LaunchedEffect
        // The keyboard only comes for a window that has the focus.
        snapshotFlow { window.isWindowFocused }.first { it }
        hub.shell.boxAsk.value = null
        if (ask == BoxAsk.Speak) return@LaunchedEffect speak()
        focus.requestFocus()
        keyboard?.show()
    }
}
