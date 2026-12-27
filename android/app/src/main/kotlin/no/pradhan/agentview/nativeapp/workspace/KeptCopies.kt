package no.pradhan.agentview.nativeapp.workspace

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.bringBack
import no.pradhan.agentview.nativeapp.app.hub.copyBack
import no.pradhan.agentview.nativeapp.app.hub.keptCopies
import no.pradhan.agentview.nativeapp.app.hub.keptCopy
import no.pradhan.agentview.nativeapp.app.hub.keptText
import no.pradhan.agentview.nativeapp.app.hub.removeCopy
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.NamedPress
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.rememberLoad

// The banner over the page.
private sealed interface CopySaid {
    // Whether the files are back, or that was undone.
    data class Back(val copy: Undone, val back: Boolean) : CopySaid

    class Refused(val text: String, val retry: (() -> Unit)?) : CopySaid
}

// What the page does. It stays while you go from the list to a copy and its files.
private class CopiesDo(val hub: Hub, val chat: String, val place: CopiesPlace) {
    var said by mutableStateOf<CopySaid?>(null)
    var busy by mutableStateOf(false)
        private set

    fun open(id: String) {
        said = null
        place.show(id)
    }

    private fun start(): Boolean {
        if (busy) return false
        busy = true
        said = null
        return true
    }

    private fun refused(why: String, again: () -> Unit) {
        said = CopySaid.Refused(why, again.takeIf { COPY_GONE !in why })
    }

    // `reload` reads the open copy again.
    fun back(id: String, page: CopyPage, paths: List<String>, over: List<String>, reload: () -> Unit) {
        if (!start()) return
        hub.copyBack(chat, id, paths, over) { reply, why ->
            busy = false
            why?.let { refused(it) { back(id, page, paths, over, reload) } }
            reply.undone?.let {
                said = CopySaid.Back(it, back = true)
                if (place.open.value == id) place.show(if (isSpent(id, page, paths)) "" else id)
            }
            reload()
        }
    }

    // The banner stays until the answer is here, as it is the way to try again.
    fun takeBack(s: CopySaid.Back) {
        if (busy) return
        busy = true
        hub.bringBack(s.copy, chat, s.back) { made, back ->
            busy = false
            if (made != null) said = CopySaid.Back(made, back)
        }
    }

    fun remove(id: String) {
        if (!start()) return
        hub.removeCopy(chat, id) { gone, why ->
            busy = false
            why?.let { refused(it) { remove(id) } }
            if (gone && place.open.value == id) place.show("")
        }
    }

    // Leaves a copy that is not there any more, and a file that came back meanwhile.
    fun follow(load: Loaded<CopyPage>, file: CopyFile?) {
        if (COPY_GONE in load.error) {
            if (said == null) said = CopySaid.Refused("$COPY_GONE.", null)
            place.show("")
        } else if (load.data != null && file == null) {
            place.file.value = null
        }
    }
}

// Kept copies: what was undone in the project, what a pull set aside and what was stashed by hand, newest first. A
// press opens a copy with its files, and a file opens with its change.
@Composable
fun KeptCopiesPage(hub: Hub, chat: String, place: CopiesPlace) {
    val does = remember(chat) { CopiesDo(hub, chat, place) }
    val (load, reload) = rememberLoad(chat) { hub.keptCopies(chat) }
    val scroll = rememberLazyListState()
    val id = place.open.value.orEmpty()
    if (id.isNotEmpty()) return OpenCopy(does, id)
    LaunchedEffect(Unit) { if (!load.busy) reload() }
    KeepFresh(hub, chat, reload)
    CopyList(does, load, reload, scroll)
}

@Composable
private fun CopyFrame(does: CopiesDo, onBack: () -> Unit, content: @Composable () -> Unit) {
    BackHandler(onBack = onBack)
    Column(Modifier.fillMaxSize()) {
        PageHeader("Kept copies", onBack = onBack)
        SaidBanner(does)
        PageBody(content = content)
    }
}

@Composable
private fun SaidBanner(does: CopiesDo) {
    val place = Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)
    when (val s = does.said) {
        null -> Unit
        is CopySaid.Back -> {
            val (text, action) = undoneLine(s.copy.files, s.back)
            Banner(text, place, status = Status.Neutral, action = action, onAction = { does.takeBack(s) })
        }
        is CopySaid.Refused -> Banner(
            s.text,
            place,
            status = Status.Err,
            action = "Retry".takeIf { s.retry != null },
            onAction = { s.retry?.invoke() }
        )
    }
}

@Composable
private fun CopyList(does: CopiesDo, load: Loaded<List<KeptCopy>>, reload: () -> Unit, scroll: LazyListState) =
    CopyFrame(does, { does.place.open.value = null }) {
        val now = System.currentTimeMillis()
        LazyColumn(Modifier.fillMaxSize(), scroll) {
            item { LoadState("the copies", load, reload) }
            if (load.data?.isEmpty() == true) {
                item {
                    EmptyState(
                        "No copies",
                        hint = "What you undo is kept here for 7 days.",
                        icon = "history",
                        small = false
                    )
                }
            }
            items(load.data.orEmpty(), key = { it.id }) { c ->
                ItemRow(
                    c.title,
                    { does.open(c.id) },
                    RowLead.None,
                    line = copyLine(c, now),
                    wraps = true,
                    time = "${c.files} ${if (c.files == 1) "file" else "files"}",
                    trailing = { Chevron() }
                )
            }
            item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
        }
    }

@Composable
private fun OpenCopy(does: CopiesDo, id: String) {
    val (hub, chat, place) = Triple(does.hub, does.chat, does.place)
    val (load, reload) = rememberLoad(chat, id) { hub.keptCopy(chat, id) }
    // The files you chose to keep as they are, until you leave the copy.
    var mine by rememberSaveable(chat, id) { mutableStateOf(listOf<String>()) }
    KeepFresh(hub, chat, reload)
    val page = load.data
    val file = page?.files?.firstOrNull { it.path == place.file.value }
    LaunchedEffect(load, file) { does.follow(load, file) }
    if (page != null && file != null) {
        val back = { over: Boolean ->
            does.back(id, page, listOf(file.path), if (over) listOf(file.path) else emptyList(), reload)
        }
        CopyFilePage(does, id, file, file.path in mine, back) {
            mine = mine + file.path
            place.file.value = null
        }
    } else {
        CopyFrame(does, { does.open("") }) {
            if (page == null) LoadState("the copy", load, reload) else CopyFiles(does, id, page, mine, load, reload)
        }
    }
}

@Composable
private fun CopyFiles(
    does: CopiesDo,
    id: String,
    page: CopyPage,
    mine: List<String>,
    load: Loaded<CopyPage>,
    reload: () -> Unit
) {
    val writes = !does.hub.readOnly
    val head = copyHead(page, mine, System.currentTimeMillis())
    var asks by remember(id) { mutableStateOf(false) }
    val press = { p: CopyPress ->
        NamedPress(p.label) {
            when (p.does) {
                CopyDoes.BACK -> does.back(id, page, copySends(page), emptyList(), reload)
                CopyDoes.COMPARE -> does.place.file.value = unsettled(page, mine).firstOrNull()
                CopyDoes.REMOVE -> asks = true
            }
        }
    }
    val shown = listOfNotNull(head.main, head.second).filter { writes || it.does == CopyDoes.COMPARE }
    val leadsRemove = head.main?.does == CopyDoes.REMOVE
    LazyColumn(Modifier.fillMaxSize()) {
        item { LoadState("the copy", load, reload) }
        item {
            StepWords(
                head.title,
                head.under,
                shown.firstOrNull()?.let(press),
                shown.drop(1).map(press),
                enabled = !does.busy,
                end = if (!writes || leadsRemove) null else ({ CopyMenu(!does.busy) { asks = true } })
            )
        }
        item { SectionHeader("Files") }
        items(page.files, key = { it.path }) { f ->
            ItemRow(
                f.path.substringAfterLast('/'),
                { does.place.file.value = f.path },
                RowLead.None,
                line = listOf(parentOf(f.path), copyEnd(f, f.path in mine)).filter { it.isNotEmpty() }
                    .joinToString(", ").ifEmpty { null },
                trailing = { Chevron() }
            )
        }
        item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
    }
    if (asks) {
        val (title, detail) = removeAsk(page.lost)
        ConfirmDialog(title, detail, "Remove", { does.remove(id) }) { asks = false }
    }
}

@Composable
private fun CopyMenu(enabled: Boolean, onRemove: () -> Unit) = MoreButton { close ->
    MenuItem("Remove", "trash", {
        close()
        onRemove()
    }, danger = true, enabled = enabled)
}

// A file of the copy with its change. `onBack` brings it back, with a yes to replacing other text.
@Composable
private fun CopyFilePage(
    does: CopiesDo,
    id: String,
    f: CopyFile,
    mine: Boolean,
    onBack: (Boolean) -> Unit,
    onKeep: () -> Unit
) = CopyFrame(does, { does.place.file.value = null }) {
    val (hub, chat) = does.hub to does.chat
    val (load, reload) = rememberLoad(chat, id, f) { hub.keptText(chat, id, f.path) }
    KeepFresh(hub, chat, reload)
    val changed = f.state == CopyState.CHANGED
    val others = listOfNotNull(
        NamedPress("Keep mine", run = onKeep).takeIf { changed && !mine },
        NamedPress("Use the copy") { onBack(true) }.takeIf { changed && !hub.readOnly }
    )
    Column(Modifier.fillMaxSize()) {
        StepWords(
            f.path.substringAfterLast('/'),
            if (changed && !f.binary) BOTH_TEXTS else parentOf(f.path).ifEmpty { null },
            NamedPress("Bring back this file") { onBack(false) }.takeIf { f.state == CopyState.READY && !hub.readOnly },
            others,
            enabled = !does.busy
        )
        LoadState("the change", load, reload)
        load.data?.let { CopyChange(f.path, it) }
    }
}

@Composable
private fun CopyChange(path: String, t: CopyText) {
    if (t.binary) return EmptyState("This file has no text to show")
    val rows = remember(t) { diffRows(fileDiffLines(t.old, t.new), true) }
    NumberedDiffView(rows, langOf(path), true)
}
