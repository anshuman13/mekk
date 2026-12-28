package no.pradhan.agentview.nativeapp.chat

import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.PropPanel
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.away.rememberMacAway
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.jumpTo
import no.pradhan.agentview.nativeapp.app.hub.mute
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.app.hub.pin
import no.pradhan.agentview.nativeapp.chat.chats.titleSwipe
import no.pradhan.agentview.nativeapp.chat.composer.Picker
import no.pradhan.agentview.nativeapp.chat.composer.ROUTER_RUNTIME
import no.pradhan.agentview.nativeapp.chat.composer.modelRow
import no.pradhan.agentview.nativeapp.chat.composer.reviewLabel
import no.pradhan.agentview.nativeapp.chat.composer.shortModel
import no.pradhan.agentview.nativeapp.chat.old.archivedLine
import no.pradhan.agentview.nativeapp.chat.router.idOf
import no.pradhan.agentview.nativeapp.chat.router.modelName
import no.pradhan.agentview.nativeapp.chat.transcript.Item
import no.pradhan.agentview.nativeapp.chat.work.BuildHead
import no.pradhan.agentview.nativeapp.chat.work.BuildPageItems
import no.pradhan.agentview.nativeapp.chat.work.BuildRunItems
import no.pradhan.agentview.nativeapp.chat.work.OverLine
import no.pradhan.agentview.nativeapp.chat.work.ViewSwitch
import no.pradhan.agentview.nativeapp.chat.work.buildStand
import no.pradhan.agentview.nativeapp.chat.work.rememberMinutes
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.SessionInfo
import no.pradhan.agentview.nativeapp.sessions.ChatAct
import no.pradhan.agentview.nativeapp.sessions.chatMenu
import no.pradhan.agentview.nativeapp.sessions.folderKey
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.sessions.rowId
import no.pradhan.agentview.nativeapp.sessions.rowsById
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.UNTITLED
import no.pradhan.agentview.nativeapp.ui.select

// True while the reader scrolls down or types: the bars around the conversation then make room for it.
@Composable
internal fun rememberReading(hub: Hub): Boolean {
    val scrolled by hub.shell.reading.collectAsStateWithLifecycle()
    val ime = WindowInsets.ime
    val density = LocalDensity.current
    val typing by remember(ime, density) { derivedStateOf { ime.getBottom(density) > 0 } }
    return scrolled || typing
}

// While the reader scrolls down or types, one low line with the prompt being read; else the full header.
@Composable
internal fun ChatHeader(
    hub: Hub,
    live: LiveChat,
    session: SessionInfo?,
    panels: ChatPanels,
    cwd: String,
    facts: HeaderFacts,
    onBack: (() -> Unit)?
) {
    val reading = rememberReading(hub)
    Box(Modifier.fillMaxWidth().animateContentSize(tween(Tokens.dur * 2))) {
        if (reading) {
            ReadingLine(hub, live, panels, facts.onStep)
        } else {
            Column { FullHeader(hub, live, session, panels, cwd, facts, onBack) }
        }
    }
}

@Composable
private fun ReadingLine(hub: Hub, live: LiveChat, panels: ChatPanels, onStep: (Boolean) -> Boolean) {
    val prompt = panels.prompt
    OneLine(
        prompt?.let { promptText(it.text) } ?: live.title.ifBlank { UNTITLED },
        Modifier.fillMaxWidth().titleSwipe(onStep)
            .clickable(onClickLabel = if (prompt == null) "Show the title" else TO_PROMPT) {
                if (prompt == null) hub.shell.reading.value = false else hub.toPrompt(live, prompt)
            }
            .padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        style = Type.footnote,
        inRow = true,
        popup = false
    )
}

private const val TO_PROMPT = "Go to this prompt"
private const val PROMPT_MAX = 200
private val MARK = Regex("\\[(Image|File): [^\\]]+]")
private val SPACES = Regex("\\s+")

private fun promptText(text: String): String {
    val words = text.replace(MARK, " ").replace(SPACES, " ").trim()
    return words.ifEmpty { MARK.find(text)?.groupValues?.get(1) ?: "Message" }.take(PROMPT_MAX)
}

private fun Hub.toPrompt(live: LiveChat, prompt: Item.User) {
    shell.reading.value = false
    jumpTo(live.id, prompt.id)
}

// The folder with Back and the menu, the title, and what the chat does with its model.
// Takes the fields it shows, not the ChatView, so a streamed token batch does not redraw the header.
@Composable
private fun FullHeader(
    hub: Hub,
    live: LiveChat,
    session: SessionInfo?,
    panels: ChatPanels,
    cwd: String,
    facts: HeaderFacts,
    onBack: (() -> Unit)?
) {
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val over = facts.over
    if (over != null) OverLine(over, facts.what, facts.onParent, icon = "arrow-up", onOpen = facts.onSibling)
    val folder = remember(cwd, ws) { folderName(folderKey(cwd, ws.repos, ws.trees)) }
    val view = facts.build?.view
    FolderHeader(folder, onBack) { RoundMore { close -> SessionMenu(hub, live, session, panels, facts, close) } }
    if (view != null) {
        Row(
            Modifier.fillMaxWidth().padding(end = Tokens.headPad),
            verticalAlignment = Alignment.CenterVertically
        ) {
            LargeTitle(live.title.ifBlank { UNTITLED }, Modifier.weight(1f).titleSwipe(facts.onStep))
            ViewSwitch(view, facts.build.onView)
        }
    } else {
        LargeTitle(live.title.ifBlank { UNTITLED }, Modifier.titleSwipe(facts.onStep))
    }
    val asks by hub.store.state.select { it.pending.isNotEmpty() }
    val shown = if (asks) live.copy(pending = live.pending.coerceAtLeast(1)) else live
    val archived = session?.archived
    if (archived != null) {
        StandPanel(null, listOf(archivedLine(archived, System.currentTimeMillis())))
    } else {
        Stand(hub, shown, session, facts.build) { panels.composerSheet = Picker.Settings }
    }
}

@Composable
private fun SessionMenu(
    hub: Hub,
    live: LiveChat,
    session: SessionInfo?,
    panels: ChatPanels,
    facts: HeaderFacts,
    close: () -> Unit
) {
    val saved = live.sessionId ?: session?.sessionId
    MenuItem("New session", "edit", {
        close()
        hub.openNew(from = live.cwd)
    }, enabled = !hub.readOnly)
    facts.build?.let { BuildPageItems(hub, it.run, close) }
    MenuItem(if (facts.build?.view == null) "Find in this session" else "Find in transcript", "search", {
        close()
        panels.find = true
    })
    ChatMenuItems(panels, facts, close)
    if (saved != null && !hub.readOnly) {
        MenuSeparator()
        KeepItems(hub, saved, panels, close)
    }
    MenuSeparator()
    facts.build?.let { BuildRunItems(hub, it.run, close) }
    MenuItem("Archive", "archive", {
        close()
        panels.dialog = "archive"
    }, enabled = session?.archived == null && saved != null)
}

// Rename, Pin and Mute, as on the row of the chat.
@Composable
private fun KeepItems(hub: Hub, saved: String, panels: ChatPanels, close: () -> Unit) {
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val muted by hub.muted.collectAsStateWithLifecycle()
    val row = remember(ws.saved, saved) { rowsById(ws.saved).rowId(saved) ?: saved }
    val (pinned, quiet) = (row in ws.pins) to (row in muted)
    chatMenu(pinned, quiet).filter { it != ChatAct.Archive }.forEach { act ->
        MenuItem(act.label, act.icon, {
            close()
            when (act) {
                ChatAct.Pin, ChatAct.Unpin -> hub.pin(row, !pinned)
                ChatAct.Mute, ChatAct.Unmute -> hub.mute(row, !quiet)
                else -> panels.dialog = "rename"
            }
        })
    }
}

private fun modelOf(s: SessionInfo): String? = s.model?.ifEmpty { null }?.let { id ->
    val row = modelRow(s.models, id)
    val name = s.models.firstOrNull { it.value == row }?.displayName?.ifEmpty { null } ?: id
    if (s.runtime == ROUTER_RUNTIME) modelName(idOf(id)) else shortModel(name)
}

// What it does, and its model, which opens the settings of the chat.
// A build has "Working", "6 of 12" and "1h 57m".
@Composable
private fun Stand(hub: Hub, live: LiveChat, session: SessionInfo?, build: BuildHead?, onModel: () -> Unit) {
    val run = build?.takeIf { it.view != null || it.run.state != "done" }?.run
    val rested by hub.store.state.select { restedLine(it.events) }
    val macAway = rememberMacAway(hub)
    val status = if (macAway) {
        StatusLine("No answer", ChatTone.Failed)
    } else if (run != null) {
        buildStand(run, live, session)
    } else {
        statusLine(live, session).let { if (it == IDLE) rested else it }
    }
    val time = rememberMinutes(run?.startedAt, run?.endedAt)
    val rest = if (run == null) emptyList() else listOfNotNull(run.progress, time.ifEmpty { null })
    val model = remember(session?.model, session?.models) { session?.let(::modelOf) }
    StandPanel(status, rest, model, onModel)
}

@Composable
internal fun StandPanel(
    status: StatusLine?,
    rest: List<String> = emptyList(),
    model: String? = null,
    onModel: () -> Unit = {}
) {
    if (status == null && rest.isEmpty() && model == null) return
    PropPanel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp2)) {
        if (status == FINISHED) {
            PropChip(status.text, icon = "mark-done", tint = palette.accent)
        } else if (status != null) {
            PropChip(status.text, icon = status.tone.mark, tint = status.tone.ink())
        }
        rest.forEach { PropChip(it) }
        if (model != null) PropChip(model, onClick = onModel)
    }
}

private val ChatTone.mark get() = when (this) {
    ChatTone.Running -> "mark-working"
    ChatTone.Needs -> "mark-question"
    ChatTone.Failed -> "mark-failed"
    ChatTone.Warn -> "mark-minus"
    ChatTone.Idle -> null
}

@Composable
private fun ChatTone.ink() = when (this) {
    ChatTone.Running, ChatTone.Needs, ChatTone.Warn -> palette.warn
    ChatTone.Failed -> palette.err
    ChatTone.Idle -> palette.fgMuted
}

@Composable
internal fun ChatMenuItems(panels: ChatPanels, facts: HeaderFacts, close: () -> Unit) {
    facts.onReview?.let { review ->
        MenuItem(reviewLabel(running = false, hasChanges = true), "source-control", {
            close()
            review()
        })
    }
    facts.pr?.let { pr ->
        MenuItem("Pull request #${pr.number}", "git-pull-request", {
            close()
            facts.onPr(pr.number)
        })
    }
    facts.onWork?.let { work ->
        MenuItem("Work of this session", "list-tree", {
            close()
            work()
        })
    }
    MenuItem("Session settings", "settings-gear", {
        close()
        panels.composerSheet = Picker.Settings
    })
}
