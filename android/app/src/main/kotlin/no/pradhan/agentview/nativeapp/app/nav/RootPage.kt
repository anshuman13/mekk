package no.pradhan.agentview.nativeapp.app.nav

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import no.pradhan.agentview.nativeapp.app.Part
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.TALK_ROUTE
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.chat.composer.AddFiles
import no.pradhan.agentview.nativeapp.chat.composer.BoxAsk
import no.pradhan.agentview.nativeapp.chat.composer.BoxPill
import no.pradhan.agentview.nativeapp.chat.composer.NEW_BOX
import no.pradhan.agentview.nativeapp.chat.composer.rememberPicker
import no.pradhan.agentview.nativeapp.codex.overview.askByVoice
import no.pradhan.agentview.nativeapp.codex.overview.rememberAskFiles

// A tab of a part: its header and tabs, its list, and the box that asks Mordin or starts a session.
@Composable
internal fun RootPage(
    hub: Hub,
    tab: Tab,
    menu: (@Composable ColumnScope.(close: () -> Unit) -> Unit)? = null,
    content: @Composable () -> Unit
) = Framed(PageFrame({ RootHeader(hub, tab, menu = it) }, { RootBox(hub, tab.part) }), menu, content)

@Composable
internal fun RootBox(hub: Hub, part: Part) = when (part) {
    Part.Mordin -> MordinPill(hub)
    Part.Code -> SessionPill(hub, "New session")
}

private fun Hub.talk(ask: BoxAsk) {
    shell.boxAsk.value = ask
    go(Place(TALK_ROUTE))
}

@Composable
private fun MordinPill(hub: Hub) {
    val draft by hub.codexDraft.collectAsStateWithLifecycle()
    val attach = rememberAskFiles(hub) { hub.talk(BoxAsk.Type) }
    // Words that were not sent stay in sight.
    BoxPill(
        draft.ifBlank { "Ask Mordin" },
        { hub.talk(BoxAsk.Type) },
        { hub.talk(BoxAsk.Speak) }
    ) { AddFiles(attach, listOf(askByVoice(hub))) }
}

// project: the folder it starts in, null for the one you worked in last.
@Composable
internal fun SessionPill(hub: Hub, words: String, project: String? = null) {
    val attach = rememberPicker(hub) {
        hub.boxFiles.add(NEW_BOX, it)
        hub.newSession(BoxAsk.Type, project)
    }
    val fresh by hub.fresh.state.collectAsStateWithLifecycle()
    BoxPill(
        fresh.text.ifBlank { words },
        { hub.newSession(BoxAsk.Type, project) },
        { hub.newSession(BoxAsk.Speak, project) }
    ) {
        AddFiles(attach)
    }
}

private fun Hub.newSession(ask: BoxAsk, project: String?) {
    shell.boxAsk.value = ask
    openNew(project)
}
