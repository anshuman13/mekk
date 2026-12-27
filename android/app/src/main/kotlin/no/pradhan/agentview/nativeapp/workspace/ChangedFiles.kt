package no.pradhan.agentview.nativeapp.workspace

import android.content.SharedPreferences
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.style.TextDecoration
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.TriStateCheckbox
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.select

// The files of the commit, each with a tick when it goes in. A press on a file opens its change.
@Composable
fun ChangedFilesPage(
    c: Committing,
    lines: Map<String, PrFile>,
    onOpen: (ChangeRow) -> Unit,
    menu: @Composable () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier
) {
    BackHandler(onBack = onBack)
    val cwd by c.hub.store.state.select { st -> shownCwd(st).orEmpty() }
    val viewed = remember(cwd) { ViewedFiles(c.hub.prefs, cwd) }
    Column(modifier.fillMaxSize()) {
        PageHeader("Source control", onBack = onBack) { menu() }
        PageBody {
            LazyColumn(Modifier.fillMaxSize()) {
                item {
                    TriStateCheckbox(
                        headingTick(c.ticks).on,
                        c::flipAll,
                        "${c.count} of ${c.rows.size} ${if (c.rows.size == 1) "file goes" else "files go"} in",
                        Modifier.padding(horizontal = Tokens.listPad),
                        enabled = c.idle
                    )
                }
                items(c.rows.zip(c.ticks), key = { (r, _) -> r.file.path }) { (row, tick) ->
                    FileRow(row, tick, c, viewed, lines[row.file.path]) { onOpen(row) }
                }
                item {
                    ButtonRow(Modifier.padding(vertical = Tokens.sp8)) {
                        Button("Done", onBack, variant = ButtonVariant.Filled)
                    }
                }
            }
        }
    }
}

private val Tick.on get() = if (this == Tick.HALF) null else this == Tick.ON

// The files marked as viewed, kept on this phone until they change.
private class ViewedFiles(private val prefs: SharedPreferences, private val cwd: String) {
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
private fun FileRow(
    row: ChangeRow,
    tick: Tick,
    c: Committing,
    viewed: ViewedFiles,
    lines: PrFile?,
    onOpen: () -> Unit
) {
    val f = row.file
    val name = f.path.substringAfterLast('/')
    val seen = viewed.has(row, c.status.hashes)
    val flip = SwipeAction(if (tick == Tick.ON) "Leave out" else "Put in", "check") { c.flip(row) }
    val mark = viewed.toggle(row, c.status.hashes)?.let {
        SwipeAction(if (seen) "Mark as not viewed" else "Mark as viewed", "eye", it)
    }
    val says = if (tick == Tick.HALF) halfText(f.path, c.status) else rowEnd(f, lines)
    ItemRow(
        AnnotatedString(
            name,
            SpanStyle(
                color = if (seen) palette.fgMuted else palette.fg,
                textDecoration = if (f.status == "D") TextDecoration.LineThrough else null
            )
        ),
        onOpen,
        RowLead.Tick(tick.on),
        line = listOf(parentOf(f.path), says, if (seen) "Viewed" else "").filter { it.isNotEmpty() }.joinToString(", "),
        wraps = tick == Tick.HALF,
        onRing = flip.onSwipe,
        ringLabel = "${flip.label}: $name",
        start = flip,
        end = mark,
        trailing = { Chevron() }
    ) { close -> FileMenu(row, c, listOfNotNull(flip, mark), close) }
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
