package no.pradhan.agentview.nativeapp.chat.start

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Divider
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.lastModel
import no.pradhan.agentview.nativeapp.app.hub.modelsOf
import no.pradhan.agentview.nativeapp.app.hub.projects
import no.pradhan.agentview.nativeapp.app.hub.readNewInfo
import no.pradhan.agentview.nativeapp.app.hub.refreshWorkspace
import no.pradhan.agentview.nativeapp.app.hub.startNew
import no.pradhan.agentview.nativeapp.chat.ChatTone
import no.pradhan.agentview.nativeapp.chat.StandPanel
import no.pradhan.agentview.nativeapp.chat.StatusLine
import no.pradhan.agentview.nativeapp.chat.account.AccountBanner
import no.pradhan.agentview.nativeapp.chat.composer.AddFiles
import no.pradhan.agentview.nativeapp.chat.composer.Attach
import no.pradhan.agentview.nativeapp.chat.composer.BoxAsk
import no.pradhan.agentview.nativeapp.chat.composer.BoxFrame
import no.pradhan.agentview.nativeapp.chat.composer.ClosesOnBack
import no.pradhan.agentview.nativeapp.chat.composer.FieldDictation
import no.pradhan.agentview.nativeapp.chat.composer.FileList
import no.pradhan.agentview.nativeapp.chat.composer.KeyboardImages
import no.pradhan.agentview.nativeapp.chat.composer.LineOverBox
import no.pradhan.agentview.nativeapp.chat.composer.ListeningControls
import no.pradhan.agentview.nativeapp.chat.composer.NEW_BOX
import no.pradhan.agentview.nativeapp.chat.composer.NEXT_BOX
import no.pradhan.agentview.nativeapp.chat.composer.SendArrow
import no.pradhan.agentview.nativeapp.chat.composer.SendCircle
import no.pradhan.agentview.nativeapp.chat.composer.StopGlyph
import no.pradhan.agentview.nativeapp.chat.composer.TakeBoxAsk
import no.pradhan.agentview.nativeapp.chat.composer.composerPlaceholder
import no.pradhan.agentview.nativeapp.chat.composer.holds
import no.pradhan.agentview.nativeapp.chat.composer.markLabel
import no.pradhan.agentview.nativeapp.chat.composer.modelRow
import no.pradhan.agentview.nativeapp.chat.composer.overBox
import no.pradhan.agentview.nativeapp.chat.composer.rememberFieldDictation
import no.pradhan.agentview.nativeapp.chat.composer.rememberPicker
import no.pradhan.agentview.nativeapp.chat.composer.shortModel
import no.pradhan.agentview.nativeapp.chat.composer.splitMarks
import no.pradhan.agentview.nativeapp.chat.modelGroup
import no.pradhan.agentview.nativeapp.chat.transcript.UserBubble
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.net.ModelInfo
import no.pradhan.agentview.nativeapp.net.StartHow
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhileStarted

// The page behind it goes into the ground of the box, from this strong at the top to all of it.
private const val DIM = 0.7f
private const val DIM_TO = 0.55f

internal enum class StartSheet { Project, Model, Place, Way, Account, More }

// A new session, written in the box that grows over the page it was opened on, with its folder and its model on top.
// Nothing is made before Start, and what is in the box stays when it closes.
@Composable
internal fun NewSession(hub: Hub, onBack: () -> Unit) {
    val f by hub.fresh.state.collectAsStateWithLifecycle()
    var sheet by rememberSaveable { mutableStateOf<StartSheet?>(null) }
    ProjectFacts(hub, f.cwd)
    var all by rememberSaveable { mutableStateOf(false) }
    // What it was asked to do is not for the next box.
    DisposableEffect(Unit) { onDispose { hub.shell.boxAsk.value = null } }
    Box(Modifier.fillMaxSize()) {
        val dim = Brush.verticalGradient(0f to palette.bg.copy(alpha = DIM), DIM_TO to palette.bg)
        Box(
            Modifier.fillMaxSize().background(dim).clickable(
                interactionSource = null,
                indication = null,
                onClickLabel = "Cancel",
                onClick = onBack
            )
        )
        Column(
            Modifier.align(Alignment.BottomCenter).widthIn(max = Tokens.pageMax).fillMaxWidth()
                .statusBarsPadding()
        ) {
            f.failed?.let { NotStarted(it, hub::startNew) }
            StartAccount(hub, f)
            Pickers(hub, f, { all = true }) { sheet = it }
            StartBox(hub, f, onBack)
        }
    }
    if (all) AllChoices(hub, f, { all = false }) { sheet = it }
    sheet?.let { StartSheets(hub, f, it) { sheet = null } }
}

// Reads what the last chat of the project was like, again once connected: the app icon opens the page before that.
@Composable
private fun ProjectFacts(hub: Hub, cwd: String?) {
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val connected by hub.connected.collectAsStateWithLifecycle()
    LaunchedEffect(connected) { hub.refreshWorkspace() }
    LaunchedEffect(cwd, ws) {
        if (cwd == null) hub.projects().firstOrNull()?.let { hub.fresh.pick(it.cwd) }
    }
    // Its account can get full, or room again, while the page stands open.
    WhileStarted(cwd, connected) {
        while (cwd != null) {
            hub.readNewInfo(cwd)
            delay(MINUTE_MS)
        }
    }
}

// Where it works and which model it is, and the way to all choices.
@Composable
private fun Pickers(hub: Hub, f: Fresh, onAll: () -> Unit, onSheet: (StartSheet) -> Unit) = Row(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp2)
) {
    Text("New session in", style = Type.callout, color = palette.fgStrong, maxLines = 1)
    FolderPicker(hub, f, { onSheet(StartSheet.Project) }, Modifier.weight(1f, fill = false))
    ModelPicker(hub, f, onSheet)
    IconBtn("settings", "All choices", onAll)
}

@Composable
private fun PickerChip(text: String, icon: String?, onClick: () -> Unit) =
    Button(text, onClick, variant = ButtonVariant.Raised, size = ButtonSize.Sm, icon = icon, opens = true)

@Composable
private fun FolderPicker(hub: Hub, f: Fresh, onOther: () -> Unit, modifier: Modifier = Modifier) = Box(modifier) {
    var open by remember { mutableStateOf(false) }
    ClosesOnBack(open) { open = false }
    PickerChip(f.cwd?.let(::folderName) ?: "Folder", "folder") { open = true }
    Menu(open, { open = false }, keepKeyboard = true, round = true) {
        foundProjects(hub.projects(), "").forEach { r ->
            MenuItem(r.name, "", {
                open = false
                hub.fresh.pick(r.cwd)
            }, checked = r.cwd == f.cwd)
        }
        MenuItem("Another folder", "", {
            open = false
            onOther()
        })
    }
}

@Composable
private fun ModelPicker(hub: Hub, f: Fresh, onSheet: (StartSheet) -> Unit) = Box {
    val at = rememberStartModel(hub, f)
    val (group, models, on) = at
    var open by remember { mutableStateOf(false) }
    ClosesOnBack(open) { open = false }
    PickerChip(at.name, null) { open = true }
    val pick = { sheet: StartSheet ->
        open = false
        onSheet(sheet)
    }
    Menu(open, { open = false }, keepKeyboard = true, round = true) {
        // The whole catalogue of OpenRouter does not fit in a menu.
        if (group == ROUTER_GROUP) {
            MenuItem("Other model", "", { pick(StartSheet.Model) })
        } else {
            models.forEach { m ->
                MenuItem(shortModel(m.displayName.ifEmpty { m.value }), "", {
                    open = false
                    hub.fresh.choose(StartHow(model = m.value))
                }, checked = m.value == on)
            }
        }
    }
}

@Composable
private fun StartBox(hub: Hub, f: Fresh, onCancel: () -> Unit) {
    val asked by hub.fresh.asked.collectAsStateWithLifecycle()
    val held by hub.boxFiles.held.collectAsStateWithLifecycle()
    val files = hub.boxFiles.rows(NEW_BOX, f.marks, held)
    val attach = rememberPicker(hub) { hub.boxFiles.add(NEW_BOX, it) }
    val dictation = rememberFieldDictation(hub, f.text, hub.fresh::type)
    val focus = remember { FocusRequester() }
    // Opened by a link or the app's icon it asks for the keyboard too, but not over the choices after a start that
    // failed.
    LaunchedEffect(asked) {
        if (f.failed == null && hub.shell.boxAsk.value == null) hub.shell.boxAsk.value = BoxAsk.Type
    }
    TakeBoxAsk(hub, focus, dictation::begin)
    val ready = f.text.isNotBlank() && !holds(files)
    BoxFrame(open = true, Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        if (files.isNotEmpty()) {
            FileList(hub.boxFiles, NEW_BOX, files, Modifier.padding(start = Tokens.sp6))
            Divider()
        }
        KeyboardImages(attach.image) {
            InlineField(
                f.text,
                {
                    dictation.typed(it)
                    hub.fresh.type(it)
                },
                WORDS,
                Modifier.fillMaxWidth().padding(
                    start = Tokens.sp8,
                    top = Tokens.sp2,
                    end = Tokens.sp8
                ).focusRequester(focus),
                placeholder = WORDS,
                maxLines = MAX_LINES,
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences)
            )
        }
        StartControls(hub, dictation, attach, ready, onCancel)
    }
}

@Composable
private fun StartControls(
    hub: Hub,
    dictation: FieldDictation,
    attach: Attach,
    ready: Boolean,
    onCancel: () -> Unit
) = Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
    if (dictation.voice.listening) {
        IconBtn("close", "Cancel", {
            dictation.cancel()
            if (hub.fresh.state.value.words.isEmpty()) onCancel()
        })
        val start = { dictation.voice.stop { hub.startNew() } }
        ListeningControls(dictation.voice, ready, dictation.voice::stop, start)
    } else {
        AddFiles(attach)
        Spacer(Modifier.weight(1f))
        IconBtn("mic", "Speak", dictation::begin)
        if (ready) SendArrow("Start", true, hub::startNew)
    }
}

internal const val WORDS = "What would you like to work on?"
private const val MAX_LINES = 8
internal const val ROUTER_GROUP = "openrouter"

// The models a new session can have, and the one it gets.
internal data class StartModel(val group: String, val models: List<ModelInfo>, val on: String?, val name: String)

@Composable
internal fun rememberStartModel(hub: Hub, f: Fresh): StartModel {
    val info by hub.fresh.info.collectAsStateWithLifecycle()
    val providers by hub.providers.collectAsStateWithLifecycle()
    val default by hub.defaultProvider.collectAsStateWithLifecycle()
    val group = modelGroup(info?.provider ?: default, providers)
    val models by remember(group) { hub.modelsOf(group) }.collectAsStateWithLifecycle()
    val model = f.picked.over(info?.how ?: StartHow()).model ?: hub.lastModel(group)
    val on = modelRow(models, model)
    val name = models.firstOrNull { it.value == on }?.displayName?.ifEmpty { null } ?: model ?: "Model"
    return StartModel(group, models, on, shortModel(name))
}

@Composable
internal fun NotStarted(why: String, onRetry: () -> Unit) =
    LineOverBox("Not started: $why. Your words are kept.", overBox, icon = "mark-failed", tint = palette.err) {
        Button("Retry", onRetry, size = ButtonSize.Sm)
    }

// It stands over Start, so the words keep their place.
@Composable
private fun StartAccount(hub: Hub, f: Fresh) {
    val info by hub.fresh.info.collectAsStateWithLifecycle()
    val on = f.onAccount(info) ?: return
    AccountBanner(hub, f.cwd, on, begins = true, enabled = true, onMove = hub.fresh::chooseAccount)
}

// The chat with its first message, until the server has made it.
@Composable
internal fun StartingChat(hub: Hub, words: String, onBack: () -> Unit) {
    val f by hub.fresh.state.collectAsStateWithLifecycle()
    val said = remember(words) { splitMarks(words) }
    val place = f.cwd?.let(::folderName)
    Column(Modifier.fillMaxSize()) {
        FolderHeader(place.orEmpty(), onBack)
        LargeTitle(said.body.lineSequence().first())
        StandPanel(StatusLine("Working", ChatTone.Running))
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState())
                .padding(start = Tokens.listPad, end = Tokens.listPad, top = Tokens.sp6),
            verticalArrangement = Arrangement.spacedBy(Tokens.sp8)
        ) {
            UserBubble {
                Text(said.body, style = Type.body)
                said.marks.forEach { Text(markLabel(it), style = Type.meta, color = palette.fgMuted) }
            }
            Text("Starting", style = Type.body, color = palette.fgMuted)
        }
        NextWords(hub)
    }
}

// What you write and add here is in the chat's box once it is there.
@Composable
private fun NextWords(hub: Hub) {
    val typed by hub.fresh.typed.collectAsStateWithLifecycle()
    val added by hub.fresh.added.collectAsStateWithLifecycle()
    val held by hub.boxFiles.held.collectAsStateWithLifecycle()
    val files = hub.boxFiles.rows(NEXT_BOX, added, held)
    val attach = rememberPicker(hub) { hub.boxFiles.add(NEXT_BOX, it) }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) { hub.fresh.covered.value = true }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { hub.fresh.covered.value = false }
    DisposableEffect(Unit) { onDispose { hub.fresh.covered.value = false } }
    BoxFrame(
        typed.isNotEmpty() || files.isNotEmpty(),
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)
    ) {
        if (files.isNotEmpty()) {
            FileList(hub.boxFiles, NEXT_BOX, files, Modifier.padding(start = Tokens.sp6))
            Divider()
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            AddFiles(attach)
            Box(Modifier.weight(1f)) {
                KeyboardImages(attach.image) {
                    InlineField(
                        typed,
                        { hub.fresh.typed.value = it },
                        "Message",
                        Modifier.fillMaxWidth(),
                        placeholder = composerPlaceholder("idle"),
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences)
                    )
                }
            }
            StopStart(hub)
        }
    }
}

@Composable
private fun StopStart(hub: Hub) {
    var stopped by remember { mutableStateOf(false) }
    SendCircle("Stop", !stopped, {
        stopped = true
        hub.fresh.stop()
    }) {
        StopGlyph()
    }
}
