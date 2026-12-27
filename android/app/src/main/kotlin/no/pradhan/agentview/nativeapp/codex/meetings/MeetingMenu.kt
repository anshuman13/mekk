package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.CopyText
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.codex.meetingAsk
import no.pradhan.agentview.nativeapp.codex.meetings.after.AfterPart

// The More menu of a meeting's page: what is used less often, and what deletes.

@Composable
internal fun ColumnScope.MeetingMenu(c: MeetingCtx, v: MeetingView, onNotes: () -> Unit, close: () -> Unit) {
    val uri = LocalUriHandler.current
    val copyText = rememberCopyText()
    val link = safeHref(c.m.str("calendar_url"))
    val hasNotes = !c.m.str("notes").isNullOrEmpty()
    val calendar = link?.let { MenuEntry("Open calendar", "calendar") { uri.openUri(it) } }
    val copies = copyEntries(c, v, copyText)
    if (c.hub.readOnly) return MenuEntries(listOfNotNull(calendar) + copies, close)
    val delete = MenuEntry("Delete notes", "trash", danger = true) {
        c.actions.change(c.m, mapOf("notes" to ""), "Notes deleted")
        v.notes.rewritten { "" }
    }
    val entries = listOfNotNull(
        MenuEntry(if (hasNotes) "Go to your notes" else "Write notes", "edit", onClick = onNotes),
        MenuEntry("Ask the agent", "sparkle") { c.hub.askCodex(meetingAsk(c.m, v.all, c.now), c.m.profile) },
        calendar
    ) + copies + listOfNotNull(delete.takeIf { hasNotes })
    MenuEntries(entries, close)
}

// The agenda opens as a page, so that you see it before you copy it.
private fun copyEntries(c: MeetingCtx, v: MeetingView, copy: CopyText): List<MenuEntry> {
    val filled = hasContent(c.m, v.all)
    return listOfNotNull(
        v.prep?.let { MenuEntry("Copy agenda", "copy") { c.to.part(c.m, AfterPart.Agenda) } },
        MenuEntry("Copy as Markdown", "copy") { copy(meetingMarkdown(c.m, v.all), "Meeting") }.takeIf { filled }
    )
}
