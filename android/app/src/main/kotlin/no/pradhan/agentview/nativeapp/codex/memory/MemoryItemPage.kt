package no.pradhan.agentview.nativeapp.codex.memory

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.codex.wiki.chatOf
import no.pradhan.agentview.nativeapp.codex.wiki.contestOf
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.codex.Row as Fact

private enum class Stands { Waits, Retired, Told }

private fun standsOf(f: Fact) = when (f.str("state")) {
    "proposed" -> Stands.Waits
    "retired" -> Stands.Retired
    else -> Stands.Told
}

// One memory: its words, where it came from and which sessions are told it, with Edit and Forget. A forgotten one can
// come back.
@Composable
internal fun ColumnScope.OnePage(v: MemoryView, onBack: () -> Unit) {
    val f = v.page.about.firstOrNull()?.let(v::find)?.takeIf { it.str("state") != "rejected" }
    val stands = f?.let(::standsOf)
    WhereHeader("lightbulb", "Memory", onBack) { if (f != null && stands == Stands.Told) OneMenu(v, f) }
    if (!v.st.loaded) return Loading("Loading memories…")
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        NotSynced(v, Modifier.padding(horizontal = Tokens.headPad))
        if (f == null) {
            PageLine("This memory is gone.")
        } else {
            MemoryText(v, f)
            SaidText(if (stands == Stands.Retired) forgottenLine(f, v.now) else toldLine(f, v.st.facts))
        }
    }
    if (f != null && !v.hub.readOnly) OneButtons(v, f)
}

private fun forgottenLine(f: Fact, now: Long) = retiredLine(f, now).replaceFirst("Retired", "Forgotten")

// "Every new work session is told this, in all folders.", or why none is.
private fun toldLine(f: Fact, facts: List<Fact>): String {
    val told = toldTo(f, facts)
    if (!told.startsWith("Every")) return told.replaceFirst("No new chat", "No new session")
    return "Every new ${f.profile} session is told this, in all folders."
}

// What is typed waits for the Mac, so Edit works without it.
@Composable
private fun OneButtons(v: MemoryView, f: Fact) {
    var asks by remember(f.key) { mutableStateOf(false) }
    val then = { run: () -> Unit ->
        v.page.list()
        run()
    }
    when (standsOf(f)) {
        Stands.Waits -> if (v.answers) {
            FootButtons(v.hub.shell.snackFloor) {
                FootButton("No", { then { v.ops.reject(f) } })
                FootButton("Yes", { then { v.ops.approve(f) } }, filled = true)
            }
        }

        Stands.Retired -> if (v.answers) {
            FootButtons(v.hub.shell.snackFloor) { FootButton("Bring it back", { then { v.ops.restore(f) } }) }
        }

        Stands.Told -> FootButtons(v.hub.shell.snackFloor) {
            if (v.answers) FootButton("Forget", { asks = true })
            FootButton("Edit", { v.page.edit(f.key) })
        }
    }
    if (asks) {
        ConfirmDialog("Forget this?", "You can bring it back from the search.", "Forget", {
            then { v.ops.retire(f) }
        }) { asks = false }
    }
}

@Composable
private fun OneMenu(v: MemoryView, f: Fact) {
    val copyText = rememberCopyText()
    val openChat = rememberOpenChat(v.hub)
    val pin = when {
        !v.answers -> null
        isPinned(f) -> MenuEntry("Take it from the top", "pinned") { v.ops.unpin(f) }
        else -> MenuEntry("Keep it on top", "pin") { v.ops.pin(f) }
    }
    val chat = chatOf(f)?.let { id -> MenuEntry("Open its session", "comment") { openChat(id) } }
    val copy = MenuEntry("Copy", "copy") { copyText(f.str("text").orEmpty(), "Memory") }
    val right = MenuEntry("It is right", "check") { v.ops.resolve(f) }
        .takeIf { v.answers && contestOf(f) != null }
    RoundMore { MenuEntries(listOfNotNull(right, pin, chat, copy), it) }
}
