package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.FormSheet
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetingAsk
import no.pradhan.agentview.nativeapp.codex.meetingAskText
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.SUMMARY_TEMPLATES
import no.pradhan.agentview.nativeapp.codex.meetings.meetingMarkdown
import no.pradhan.agentview.nativeapp.codex.meetings.roomLeftOpen
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.codex.meetings.seriesKeyOf
import no.pradhan.agentview.nativeapp.codex.meetings.seriesMeetings
import no.pradhan.agentview.nativeapp.codex.meetings.seriesOf
import no.pradhan.agentview.nativeapp.codex.meetings.seriesTitle
import no.pradhan.agentview.nativeapp.codex.meetings.templateFor

// The menu of a meeting that is over: its series, what is copied, and what the summary is made from.
@Composable
internal fun AfterMenu(c: MeetingCtx, v: AfterView, onAsk: () -> Unit, close: () -> Unit) {
    var kinds by remember { mutableStateOf(false) }
    if (kinds) return Kinds(c, close)
    val uri = LocalUriHandler.current
    val copyText = rememberCopyText()
    val act = !c.hub.readOnly
    val calendar = safeHref(c.m.str("calendar_url"))
    val first = listOfNotNull(
        MenuEntry("Add a task", "add") { c.to.part(c.m, AfterPart.Mine) }.takeIf { act },
        MenuEntry("Ask the agent", "sparkle") { c.hub.askCodex(meetingAsk(c.m, v.all, c.now), c.m.profile) }
            .takeIf { act },
        MenuEntry("Ask about this meeting", "question") { onAsk() }.takeIf { act }
    )
    val rest = listOfNotNull(
        calendar?.let { MenuEntry("Open calendar", "calendar") { uri.openUri(it) } },
        MenuEntry("Copy as Markdown", "copy") { copyText(meetingMarkdown(c.m, v.all), "Meeting") }
    )
    val summary = if (act) summaryEntries(c, v) { kinds = true } else emptyList()
    MenuEntries(first + seriesEntries(c) + rest + summary, close)
}

@Composable
private fun seriesEntries(c: MeetingCtx): List<MenuEntry> {
    val held = remember(c.st.meetings, c.m.key, c.now / MINUTE_MS) {
        seriesMeetings(c.st.meetings, c.m.profile, seriesTitle(c.m.title), c.now).size
    }
    if (held < 2) return emptyList()
    val key = seriesKeyOf(c.m)
    return listOf(
        MenuEntry("The whole series", "history") { c.to.series(key) },
        MenuEntry("Earlier meetings", "list-unordered") { c.to.earlier(key) }
    )
}

// While one runs there is no other. For a week the page itself asks about the room.
private fun summaryEntries(c: MeetingCtx, v: AfterView, onKinds: () -> Unit): List<MenuEntry> {
    val rests = v.look == null
    val summed = hasSummary(c.m) && rests
    val room = roomLeftOpen(c.m, c.now) && !asksRoom(c.m, c.now)
    return listOfNotNull(
        MenuEntry("Kind of summary", "list-unordered", stays = true, onClick = onKinds).takeIf { summed },
        MenuEntry("Look again", "sync") { c.hub.after.look(c.m, Look.Recording) }.takeIf { summed },
        MenuEntry("I was on the room's microphone", "mic") { answerRoom(c, me = true) }.takeIf { room && rests },
        MenuEntry("I was not on it", "circle-slash") { answerRoom(c, me = false) }.takeIf { room }
    )
}

// The one it has, or else the one that is suggested, is ticked.
@Composable
private fun Kinds(c: MeetingCtx, close: () -> Unit) {
    val now = remember(c.m, c.st.meetings) { templateFor(c.m, seriesOf(c.st.meetings, c.m)) }
    SUMMARY_TEMPLATES.forEach { (key, t) ->
        MenuItem(t.label, "", {
            close()
            c.hub.after.look(c.m, Look.Kind(t.label), key)
        }, checked = key == now)
    }
}

@Composable
internal fun AskSheet(c: MeetingCtx, all: List<Row>, onDismiss: () -> Unit) {
    var q by rememberSaveable(c.m.key) { mutableStateOf("") }
    val asked = q.trim()
    FormSheet("Ask about this meeting", "Ask", asked.isNotEmpty(), asked.isNotEmpty(), {
        if (c.hub.askCodex(meetingAskText(asked, c.m, all), c.m.profile)) onDismiss()
    }, onDismiss) {
        TextField(
            q,
            { q = it },
            Modifier.padding(horizontal = Tokens.listPad),
            minLines = 2,
            placeholder = "What do you want to know?"
        )
    }
}
