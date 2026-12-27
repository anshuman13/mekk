package no.pradhan.agentview.nativeapp.workspace.changes

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.RadioMark
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.conflict
import no.pradhan.agentview.nativeapp.app.hub.conflicts
import no.pradhan.agentview.nativeapp.app.hub.notify
import no.pradhan.agentview.nativeapp.app.hub.pickSide
import no.pradhan.agentview.nativeapp.folders.rememberFolder
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ops.kind
import no.pradhan.agentview.nativeapp.ops.pulls.close
import no.pradhan.agentview.nativeapp.ui.Big
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.FootRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.codeWrap
import no.pradhan.agentview.nativeapp.ui.loadErrorText
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.workspace.Committing
import no.pradhan.agentview.nativeapp.workspace.DiffCodeLine
import no.pradhan.agentview.nativeapp.workspace.Lang
import no.pradhan.agentview.nativeapp.workspace.StepDoes
import no.pradhan.agentview.nativeapp.workspace.langOf

// The places of a stopped merge, one after the other, each with your lines, theirs or both. The choices are kept on the
// server, and nothing is written before the merge is finished.
@Composable
internal fun ClashPage(c: Committing, onAbort: () -> Unit, onFile: (String) -> Unit, onBack: () -> Unit) {
    val hub = c.hub
    val (load, reload) = rememberLoad(c.chat, c.status.hashes) { hub.conflicts(c.chat) }
    val steps = load.data?.let(::clashSteps).orEmpty()
    var at by rememberSaveable(c.chat) { mutableIntStateOf(0) }
    val n = at.coerceIn(0, maxOf(0, steps.lastIndex))
    val step = steps.getOrNull(n)
    val back = { if (n == 0) onBack() else at = n - 1 }
    BackHandler(onBack = back)
    val (read, readAgain) = rememberLoad(c.chat, step?.path, load.data) { step?.let { hub.conflict(c.chat, it.path) } }
    var chosen by remember(read.data) { mutableStateOf(read.data) }
    val pick = rememberPick(c, chosen, step, { chosen = it }, reload)
    Column(Modifier.fillMaxSize()) {
        FolderHeader(rememberFolder(hub), back) {
            RoundMore { close -> ClashMenu(c, step?.path, onFile, onAbort, close) }
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            LargeTitle("Which lines stay?")
            LoadState("the conflicts", load, reload)
            if (step != null) {
                Text(
                    "${step.path.substringAfterLast('/')} \u00b7 ${n + 1} of ${steps.size}",
                    Modifier.padding(horizontal = Tokens.headPad),
                    style = Type.callout,
                    color = palette.fgQuiet
                )
                LoadState("the file", read, readAgain)
                chosen?.let { Question(it, step.place, pick) }
            }
        }
        val done = load.data != null && (step == null || chosen?.pickAt(step.place) != null)
        val on = done && c.idle && !hub.readOnly
        FootRow {
            if (n < steps.lastIndex) {
                Big("Next", { at = n + 1 }, on = on)
            } else {
                Big("Finish the merge", { c.end("continue", places = true) }, on = on)
            }
        }
    }
}

// Sends a choice and takes the file as it is then. A file that changed meanwhile is read again.
@Composable
private fun rememberPick(
    c: Committing,
    file: ConflictFile?,
    step: ClashStep?,
    onChange: (ConflictFile) -> Unit,
    onRefuse: () -> Unit
): (String) -> Unit {
    val scope = rememberCoroutineScope()
    return pick@{ side ->
        if (file == null) return@pick
        val place = step?.place?.takeIf { file.kind == "places" }
        scope.launch {
            attempt { c.hub.pickSide(c.chat, file, place, side) }
                .onSuccess(onChange)
                .onFailure {
                    c.hub.notify("Not chosen. ${loadErrorText(it.message.orEmpty())}")
                    onRefuse()
                }
        }
    }
}

@Composable
private fun ClashMenu(
    c: Committing,
    path: String?,
    onFile: (String) -> Unit,
    onAbort: () -> Unit,
    close: () -> Unit
) {
    val item = @Composable { text: String, icon: String, run: () -> Unit ->
        MenuItem(text, icon, {
            close()
            run()
        }, enabled = c.idle)
    }
    item("Solve in the session", "comment") { c.act(StepDoes.SOLVE) }
    if (path != null) item("Open the file", "file") { onFile(path) }
    MenuSeparator()
    item("Stop the merge", "close", onAbort)
}

@Composable
private fun Question(file: ConflictFile, n: Int, onPick: (String) -> Unit) = Column {
    val pick = file.pickAt(n)
    val lang = langOf(file.path)
    val place = file.placeAt(n)
    if (place == null) {
        HintLine(wholeText(file))
        if (file.kind != "whole") return@Column
    }
    val lines = @Composable { all: List<String>, tint: Color -> Lines(all, place?.part?.at ?: 1, lang, tint) }
    place?.let { Around(it.before, lang) }
    Side("Yours", file.ours, pick == "ours", { onPick("ours") }) {
        place?.let { lines(it.part.ours, palette.diffAdd) }
    }
    Side("Theirs", file.theirs, pick == "theirs", { onPick("theirs") }) {
        place?.let { lines(it.part.theirs, palette.primary) }
    }
    if (place != null) {
        Side("Both, yours first", "", pick == "both", { onPick("both") })
        Around(place.after, lang)
    }
}

// Why one side of the file is kept whole.
private fun wholeText(file: ConflictFile) = when {
    file.kind == "odd" -> "The places in this file cannot be told apart here. Open it to solve it."
    file.gone == "ours" -> "You removed this file, and ${file.theirs} changed it."
    file.gone != null -> "You changed this file, and ${file.theirs} removed it."
    else -> "This file has no lines to show, so one side is kept."
}

// One answer: whose lines, the branch they are from, and the lines.
@Composable
private fun Side(
    title: String,
    from: String,
    on: Boolean,
    onPick: () -> Unit,
    lines: @Composable () -> Unit = {}
) {
    val shape = RoundedCornerShape(Tokens.radiusLg)
    val ring = if (on) Modifier.border(Tokens.hairline * 2, palette.primary, shape) else Modifier
    Column(
        Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp2).fillMaxWidth().clip(shape)
            .background(palette.groupCard).then(ring).selectable(on, role = Role.RadioButton, onClick = onPick)
            .padding(vertical = Tokens.sp4)
    ) {
        Row(
            Modifier.padding(horizontal = Tokens.sp7).heightIn(min = Tokens.sp16),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
        ) {
            Text(title, style = Type.headline, color = palette.fg)
            OneLine(from, Modifier.weight(1f), style = Type.subheadline, color = palette.fgQuiet)
            RadioMark(on)
        }
        lines()
    }
}

@Composable
private fun Lines(lines: List<String>, at: Int, lang: Lang, tint: Color) {
    if (lines.isEmpty()) return HintLine("No lines here")
    val scroll = rememberScrollState()
    Column(Modifier.fillMaxWidth().padding(top = Tokens.sp2).background(tint.copy(alpha = SIDE_TINT))) {
        lines.forEachIndexed { i, l ->
            DiffCodeLine(DiffLine(' ', l.trimEnd('\r')), lang, codeWrap, scroll, number = "${at + i}")
        }
    }
}

@Composable
private fun Around(lines: List<Pair<Int, String>>, lang: Lang) {
    val scroll = rememberScrollState()
    Column(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        lines.forEach { (no, l) -> DiffCodeLine(DiffLine(' ', l), lang, codeWrap, scroll, number = "$no") }
    }
}

private const val SIDE_TINT = 0.16f
