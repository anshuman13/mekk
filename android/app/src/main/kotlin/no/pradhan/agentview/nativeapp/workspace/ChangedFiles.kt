package no.pradhan.agentview.nativeapp.workspace

import android.content.SharedPreferences
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.style.TextDecoration
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.conflict
import no.pradhan.agentview.nativeapp.codex.thread.canUndo
import no.pradhan.agentview.nativeapp.ops.OFF
import no.pradhan.agentview.nativeapp.ops.pulls.close
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.select

private val Tick.on get() = if (this == Tick.HALF) null else this == Tick.ON

// The files marked as viewed, kept on this phone until they change.
internal class ViewedFiles(private val prefs: SharedPreferences, private val cwd: String) {
    private val seen = mutableStateOf(decodeViewed(prefs.getString(viewedKey(cwd), null)))

    // The text on disk is what you view.
    private fun key(r: ChangeRow) = rowKey(if (r.half) r.file.copy(staged = false) else r.file)

    fun has(r: ChangeRow, hashes: Map<String, String>) = key(r) in viewedAfter(seen.value, hashes)

    fun toggle(r: ChangeRow, hashes: Map<String, String>): (() -> Unit)? {
        if (hashes[key(r)] == null) return null
        return {
            seen.value = viewedAfter(seen.value, hashes, key(r))
            prefs.edit().putString(viewedKey(cwd), encodeViewed(seen.value)).apply()
        }
    }
}

@Composable
internal fun rememberViewed(hub: Hub): ViewedFiles {
    val cwd by hub.store.state.select { st -> shownCwd(st).orEmpty() }
    return remember(cwd) { ViewedFiles(hub.prefs, cwd) }
}

// A changed file with a tick when it goes in. A press opens its change.
@Composable
internal fun ChangedRow(
    row: ChangeRow,
    c: Committing,
    viewed: ViewedFiles,
    lines: PrFile?,
    onOpen: () -> Unit
) {
    val f = row.file
    val tick = c.tickOf(f.path) ?: Tick.OFF
    val name = f.path.substringAfterLast('/')
    val seen = viewed.has(row, c.status.hashes)
    val word = when {
        f.conflict -> "Mark as solved"
        tick == Tick.ON -> "Leave out"
        else -> "Put in"
    }
    val flip = SwipeAction(word, "check") { c.flip(row) }
    val mark = viewed.toggle(row, c.status.hashes)?.let {
        SwipeAction(if (seen) "Mark as not viewed" else "Mark as viewed", "eye", it)
    }
    ItemRow(
        AnnotatedString(
            name,
            SpanStyle(
                color = if (seen) palette.fgMuted else palette.fg,
                textDecoration = if (f.status == "D") TextDecoration.LineThrough else null
            )
        ),
        onOpen,
        // A tap on a tick must not take a file with a conflict for solved.
        if (f.conflict) RowLead.Icon("diff-modified") else RowLead.Tick(tick.on),
        line = underOf(row, tick, c, name),
        wraps = tick == Tick.HALF,
        onRing = flip.onSwipe.takeIf { !f.conflict },
        ringLabel = "${flip.label}: $name",
        start = flip.takeIf { !f.conflict },
        end = mark,
        trailing = {
            if (f.conflict) {
                Text("Clash", style = Type.subheadline, color = palette.err)
            } else {
                Text(lineCounts(lines?.additions ?: 0, lines?.deletions ?: 0), style = Type.subheadline)
            }
        }
    ) { close -> FileMenu(row, c, listOfNotNull(flip, mark), close) }
}

// Its folder where another file has the same name, and what a half tick means.
private fun underOf(row: ChangeRow, tick: Tick, c: Committing, name: String): String? {
    val twin = c.rows.count { it.file.path.substringAfterLast('/') == name } > 1
    return listOfNotNull(
        parentOf(row.file.path).takeIf { twin && it.isNotEmpty() },
        halfText(row.file.path, c.status).takeIf { tick == Tick.HALF }
    ).joinToString(", ").ifEmpty { null }
}

@Composable
internal fun Chevron() = TileworkIcon("chevron-right", null, Tokens.iconSm, tint = palette.fgMuted)

@Composable
private fun FileMenu(row: ChangeRow, c: Committing, swipes: List<SwipeAction>, close: () -> Unit) {
    val cwd by c.hub.store.state.select { st -> shownCwd(st).orEmpty() }
    swipes.forEach { s ->
        MenuItem(s.label, s.icon.orEmpty(), {
            close()
            s.onSwipe()
        })
    }
    MenuItem("Attach as context", "mention", {
        close()
        c.hub.draftPrompt(mentionOf(row.file.path, cwd) + " ")
    })
    CopyPathItems(row.file.path, cwd, name = false, close)
    if (row in c.canUndo) {
        MenuSeparator()
        MenuItem("Undo changes", "discard", {
            close()
            c.undo(listOf(row))
        })
    }
}
