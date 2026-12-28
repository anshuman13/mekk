package no.pradhan.agentview.nativeapp.workspace

import android.graphics.Bitmap
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.chatFiles
import no.pradhan.agentview.nativeapp.app.hub.gitStatus
import no.pradhan.agentview.nativeapp.app.hub.image
import no.pradhan.agentview.nativeapp.app.hub.readDir
import no.pradhan.agentview.nativeapp.app.hub.readFile
import no.pradhan.agentview.nativeapp.app.hub.searchFiles
import no.pradhan.agentview.nativeapp.app.hub.track
import no.pradhan.agentview.nativeapp.app.nav.Framed
import no.pradhan.agentview.nativeapp.app.nav.PageFrame
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.composer.unsentWait
import no.pradhan.agentview.nativeapp.chat.work.unsentOn
import no.pradhan.agentview.nativeapp.folders.rememberFolder
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RoundMenu
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.ZoomPicture
import no.pradhan.agentview.nativeapp.ui.codeWrap
import no.pradhan.agentview.nativeapp.ui.decodeSharp
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.ui.shownRows
import kotlin.coroutines.cancellation.CancellationException

private const val SEARCH_DEBOUNCE_MS = 250L
private const val MAX_INDENT_DEPTH = 6

// The folders of the chat's project that were listed, those that are open, and what git says has changed.
@Stable
private class FileTree(private val hub: Hub) {
    val dirs = mutableStateMapOf<String, List<DirEntry>>()
    var changed by mutableStateOf<List<GitFile>?>(null)
        private set
    var error by mutableStateOf("")
        private set
    private val loading = mutableSetOf<String>()

    suspend fun fetch(paths: List<String>) = coroutineScope {
        for (p in paths.filter { loading.add(it) }) launch {
            try {
                runCatching { hub.readDir(p) }.onSuccess {
                    dirs[p] = it
                    error = ""
                }.onFailure { failed(it, p.isEmpty()) }
            } finally {
                loading -= p
            }
        }
    }

    suspend fun fetchChanged() {
        runCatching { hub.gitStatus() }.onSuccess {
            changed = it.files
            error = ""
        }.onFailure { failed(it, changed == null) }
    }

    private fun failed(why: Throwable, say: Boolean) {
        if (why !is CancellationException && say) error = why.message ?: "Could not list the files"
    }
}

private const val SHOWN_KEY = "files.shown:"

private fun Hub.filesShown(cwd: String) =
    FilesShown.entries.find { it.name == prefs.getString(SHOWN_KEY + cwd, null) } ?: FilesShown.Every

// Files: the repo tree of the chat's folder and a file view, or only the file `start`. frame is what a page that has
// it as a tab puts around the tree.
@Composable
fun FilesScreen(hub: Hub, onBack: () -> Unit, start: String = "", frame: PageFrame? = null) {
    val chat by hub.store.state.select { it.shownId }
    var open by rememberSaveable(chat) { mutableStateOf(start.ifEmpty { null }) }
    var openLine by rememberSaveable(chat) { mutableStateOf<Int?>(null) }
    var query by rememberSaveable(chat) { mutableStateOf("") }
    // Look for the words in the text of files, not in their names.
    var inText by rememberSaveable(chat) { mutableStateOf(false) }
    var expanded by rememberSaveable(chat) { mutableStateOf(listOf<String>()) }
    val cwd by hub.store.state.select { st -> shownCwd(st).orEmpty() }
    var shown by remember(cwd) { mutableStateOf(hub.filesShown(cwd)) }
    val tree = remember(chat) { FileTree(hub) }
    var refresh by remember { mutableIntStateOf(0) }
    val (rows, missing) = if (shown == FilesShown.Changed) {
        changedRows(tree.changed.orEmpty()) to emptyList()
    } else {
        treeRows(tree.dirs, expanded.toSet(), shown == FilesShown.Ignored)
    }
    LaunchedEffect(missing.joinToString("\n"), chat) { tree.fetch(missing) }
    LaunchedEffect(shown, chat, refresh) { if (shown == FilesShown.Changed) tree.fetchChanged() }
    LaunchedEffect(refresh) { if (refresh > 0) tree.fetch(tree.dirs.keys.ifEmpty { setOf("") }.toList()) }

    val o = open
    TellPage {
        pageText("Files", o?.substringAfterLast('/')) {
            fact("Folder", cwd)
            fact("Open file", o)
            fact("Line", openLine)
            fact("Search", query)
            if (o == null) list("Open folders", expanded)
        }
    }
    if (o != null) {
        val close = {
            open = null
            openLine = null
        }
        FileScreen(hub, o, onBack = if (start.isNotEmpty()) onBack else close, line = openLine)
        return
    }
    val show = { s: FilesShown ->
        shown = s
        hub.prefs.edit().putString(SHOWN_KEY + cwd, s.name).apply()
    }
    val own = PageFrame({ menu ->
        FolderHeader(rememberFolder(hub), onBack) { menu?.let { RoundMenu("filter", "Which files", it) } }
        LargeTitle("Files")
    }, {})
    Framed(frame ?: own, { close -> FilesMenu(shown, show, { expanded = emptyList() }, { refresh++ }, close) }) {
        PageBody {
            Column {
                SearchField(query, {
                    query = it
                    if (it.isBlank()) inText = false
                }, "Find a file", Modifier.padding(top = Tokens.sp4))
                when {
                    query.isBlank() -> TreeList(TreeView(tree, rows, shown, expanded, cwd), show, { refresh++ }) { r ->
                        when {
                            !r.dir -> open = r.path
                            r.path in expanded -> expanded -= r.path
                            else -> expanded += r.path
                        }
                    }
                    inText -> TextHits(hub, chat, query) { h ->
                        openLine = h.line
                        open = h.path
                    }
                    else -> NamedFiles(hub, chat, query, { query = "" }, { inText = true }) { open = it }
                }
            }
        }
    }
}

@Composable
private fun FilesMenu(
    shown: FilesShown,
    onShow: (FilesShown) -> Unit,
    onCollapse: () -> Unit,
    onRefresh: () -> Unit,
    close: () -> Unit
) {
    FilesShown.entries.forEach { s ->
        MenuItem(s.label, "", {
            close()
            onShow(s)
        }, checked = s == shown)
    }
    MenuSeparator()
    MenuItem("Collapse folders", "collapse-all", {
        close()
        onCollapse()
    })
    MenuItem("Refresh", "refresh", {
        close()
        onRefresh()
    })
}

private class TreeView(
    val tree: FileTree,
    val rows: List<TreeRow>,
    val shown: FilesShown,
    val expanded: List<String>,
    val cwd: String
)

private fun fileNote(r: TreeRow) = "Opens only on the Mac".takeIf { !r.dir && onlyOnMac(r.name) }

@Composable
private fun TreeList(v: TreeView, onShow: (FilesShown) -> Unit, onRetry: () -> Unit, onPress: (TreeRow) -> Unit) {
    LazyColumn(Modifier.fillMaxSize()) {
        if (v.shown != FilesShown.Every) item(key = "shown") { HintLine(v.shown.label) }
        if (v.shown == FilesShown.Changed) {
            changedItems(v, onShow, onRetry, onPress)
        } else {
            treeItems(v, onRetry, onPress)
        }
        item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
    }
}

private fun LazyListScope.waitItem(v: TreeView, onRetry: () -> Unit) =
    item(key = "wait") { LoadState("the files", Loaded<Unit>(error = v.tree.error), onRetry) }

private fun LazyListScope.treeItems(v: TreeView, onRetry: () -> Unit, onPress: (TreeRow) -> Unit) {
    if (v.tree.dirs[""] == null) {
        waitItem(v, onRetry)
    } else if (v.rows.isEmpty()) {
        item(key = "none") { EmptyState("No files", small = false) }
    }
    items(v.rows, key = { it.path }) { r -> TreeLine(r, r.path in v.expanded, v.cwd, fileNote(r)) { onPress(r) } }
}

private fun LazyListScope.changedItems(
    v: TreeView,
    onShow: (FilesShown) -> Unit,
    onRetry: () -> Unit,
    onPress: (TreeRow) -> Unit
) {
    val status = v.tree.changed?.associate { it.path to it.status } ?: return waitItem(v, onRetry)
    if (v.rows.isEmpty()) {
        item(key = "none") {
            EmptyState("Nothing has changed", small = false, action = {
                Button("Show all files", { onShow(FilesShown.Every) })
            })
        }
    }
    items(v.rows, key = { it.path }) { r ->
        TreeLine(r, true, v.cwd, null, status[r.path]) { if (!r.dir) onPress(r) }
    }
}

// The files with the typed letters in their name, and the way to look for them in the text.
@Composable
private fun NamedFiles(
    hub: Hub,
    chat: String,
    query: String,
    onClear: () -> Unit,
    onText: () -> Unit,
    onOpen: (String) -> Unit
) {
    val (load, retry) = rememberLoad(chat) { hub.chatFiles(chat) }
    val files = load.data
    // A big folder has tens of thousands of names. The rows of the letters before stay until the new ones are found.
    val named by produceState<List<String>?>(null, files, query) {
        if (files != null) value = withContext(Dispatchers.Default) { filesNamed(files, query) }
    }
    val found = named.orEmpty()
    val canLook = fileQuery(query) != null
    LazyColumn(Modifier.fillMaxSize()) {
        when {
            files == null || named == null -> item(key = "wait") { LoadState("the files", load, retry) }
            // The keyboard would cover the way to look in the text.
            found.isEmpty() && canLook -> item(key = "none") { HintLine("No file with that name") }
            found.isEmpty() -> item(key = "none") {
                EmptyState("No file with that name", small = false, action = { Button("Clear search", onClear) })
            }
        }
        items(found, key = { it }) { path ->
            val folder = parentOf(path).ifEmpty { null }
            ItemRow(path.substringAfterLast('/'), { onOpen(path) }, RowLead.Icon("file"), line = folder)
        }
        if (canLook) {
            item(key = "text") {
                val words = query.trim()
                ItemRow("Look for \u201c$words\u201d in the text of files", onText, RowLead.Icon("search"))
            }
        }
        item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
    }
}

@Composable
private fun TextHits(hub: Hub, chat: String, query: String, onOpen: (SearchHit) -> Unit) {
    val q = fileQuery(query)
    var found by remember(chat) { mutableStateOf<Pair<String, Result<FileHits>>?>(null) }
    var again by remember { mutableIntStateOf(0) }
    LaunchedEffect(q, chat, again) {
        if (q == null) return@LaunchedEffect
        found = null
        delay(SEARCH_DEBOUNCE_MS)
        val r = runCatching { hub.searchFiles(q) }
        if (r.exceptionOrNull() !is CancellationException) found = q to r
    }
    LazyColumn(Modifier.fillMaxSize()) {
        if (q != null) foundRows(found?.takeIf { it.first == q }?.second, { again++ }, onOpen)
        item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
    }
}

private fun LazyListScope.foundRows(found: Result<FileHits>?, onRetry: () -> Unit, onOpen: (SearchHit) -> Unit) {
    val hits = found?.getOrNull()
    when {
        found == null -> item { HintLine("Searching…") }
        hits == null -> item {
            NotLoaded(
                "Could not search the files",
                small = false,
                raw = found.exceptionOrNull()?.message,
                onRetry = onRetry
            )
        }
        hits.hits.isEmpty() -> item { HintLine("No results") }
        else -> {
            val files = hits.hits.distinctBy { it.path }.size
            item(key = "name") {
                GroupName("In the text of $files ${if (files == 1) "file" else "files"}", first = true)
            }
            items(hits.hits, key = { hitPlace(it) }) { h ->
                val name = h.path.substringAfterLast('/')
                ItemRow(name, { onOpen(h) }, RowLead.Icon("file"), line = h.text.trim(), time = "${h.line}")
            }
        }
    }
    if (hits?.more == true) item { HintLine("First 200 results") }
}

// A file or folder of the tree. A long press copies its path or name.
@Composable
private fun TreeLine(
    r: TreeRow,
    open: Boolean,
    cwd: String,
    note: String?,
    status: String? = null,
    onClick: () -> Unit
) {
    var copying by remember { mutableStateOf(false) }
    val ink = status?.let { if (isNewFile(it)) palette.ok else palette.warn }
    Box {
        ListRow(
            if (ink == null) r.name else AnnotatedString(r.name, SpanStyle(color = ink)),
            note,
            modifier = Modifier.padding(start = Tokens.sp6 * minOf(r.depth, MAX_INDENT_DEPTH)),
            muted = r.hidden,
            leading = {
                TileworkIcon(
                    if (!r.dir) "file" else if (open) "folder-opened" else "folder",
                    null,
                    Tokens.iconMd,
                    tint = palette.fgMuted
                )
            },
            onClick = onClick,
            onLongClick = { copying = true },
        )
        Menu(copying, { copying = false }) { CopyPathItems(r.path, cwd) { copying = false } }
    }
}

// The Copy path, Copy relative path and Copy name items of a menu.
@Composable
fun CopyPathItems(path: String, cwd: String, name: Boolean = true, close: () -> Unit) {
    val copyText = rememberCopyText()
    val copies = pathCopies(path, cwd)
    fun copy(text: String, what: String) {
        close()
        copyText(text, what)
    }
    MenuItem("Copy path", "copy", { copy(copies.absolute, "Path") })
    copies.relative?.let { MenuItem("Copy relative path", "copy", { copy(it, "Relative path") }) }
    if (name) MenuItem("Copy name", "copy", { copy(copies.name, "Name") })
}

@Composable
fun FileScreen(
    hub: Hub,
    path: String,
    onBack: () -> Unit,
    diffFirst: Boolean = true,
    line: Int? = null,
    chat: String = hub.pageChat
) {
    BackHandler(onBack = onBack)
    val (load, reload) = rememberLoad(path, chat) { hub.readFile(path, chat) }
    val file = load.data
    LaunchedEffect(hub, path) { hub.fileChanged.collect { if (it == path) reload() } }
    var mode by rememberSaveable(path, line) { mutableStateOf(if (diffFirst && line == null) "diff" else "file") }
    var preview by rememberSaveable(path, line) { mutableStateOf(line == null) }
    var wrap by rememberSaveable { mutableStateOf(codeWrap) }
    var changes by rememberSaveable { mutableStateOf(true) }
    val canDiff = file != null && file.original.isNotEmpty() && file.original != file.content
    val isDoc = isMarkdown(path)
    val showDoc = preview && isDoc
    val diff = canDiff && mode == "diff" && !showDoc
    val docEdit = remember(path) { DocEditState() }
    val cwd by hub.store.state.select { st -> shownCwd(st).orEmpty() }

    Column(Modifier.fillMaxSize()) {
        FolderHeader(rememberFolder(hub, path), onBack) {
            RoundMore { close ->
                MenuItem("Ask the session", "comment", {
                    close()
                    hub.draftPrompt("@$path ")
                }, enabled = !hub.readOnly)
                if (isDoc) {
                    MenuItem(
                        "Rendered document",
                        "open-preview",
                        {
                            close()
                            preview = !showDoc
                        },
                        checked = showDoc
                    )
                }
                if (canDiff) {
                    MenuItem(
                        "Change against the last commit",
                        "diff",
                        {
                            close()
                            preview = false
                            mode = if (diff) "file" else "diff"
                        },
                        checked = diff
                    )
                }
                if (diff) {
                    MenuItem("Changes only", "fold", {
                        close()
                        changes = !changes
                    }, checked = changes)
                }
                if (!showDoc) {
                    MenuItem("Word wrap", "word-wrap", {
                        close()
                        wrap = !wrap
                    }, checked = wrap)
                }
                CopyPathItems(path, cwd, close = close)
                MenuItem("Reload", "refresh", {
                    close()
                    reload()
                })
            }
        }
        parentOf(path).takeIf { it.isNotEmpty() }?.let { PageLine(it) }
        LargeTitle(path.substringAfterLast('/'), lines = 1)
        Box(Modifier.fillMaxSize()) {
            when {
                file == null -> LoadState("the file", load, reload)
                file.binary || tooLarge(file.error) != null -> CannotShow(path, tooLarge(file.error) ?: file.size)
                file.error != null -> NotLoaded(
                    fileError(file.error),
                    small = false,
                    raw = file.error,
                    onRetry = reload
                )
                file.image -> PictureFile(hub, chat, path)
                showDoc -> {
                    val tasks = remember(
                        path,
                        file.content
                    ) { if (isSpecPath(path)) specTasks(file.content) else emptyList() }
                    val blocks = remember(file.content) { docBlocks(file.content) }
                    LazyColumn(Modifier.fillMaxSize()) {
                        if (tasks.isNotEmpty()) item { SpecTasks(hub, path, tasks) }
                        item { Spacer(Modifier.padding(top = Tokens.sp4)) }
                        docBlockItems(hub, path, file.content, blocks, docEdit, reload)
                        item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
                    }
                    DocAskSheet(hub, path, docEdit)
                }
                diff -> DiffLinesView(
                    remember(
                        file,
                        changes
                    ) { fileDiff(file.original, file.content).let { if (changes) changesOnly(it) else it } },
                    langOf(path),
                    wrap
                )
                else -> CodeView(
                    file.content,
                    langOf(path),
                    wrap,
                    line,
                    onQuote = { a, b, t -> hub.draftPrompt(linesQuote(path, a, b, t)) }
                )
            }
        }
    }
}

// The open tasks of a spec's list: a tap shows one whole, to start it. Its done ones are in the document below.
@Composable
private fun SpecTasks(hub: Hub, path: String, tasks: List<SpecTask>) {
    var all by rememberSaveable(path) { mutableStateOf(false) }
    var shown by remember(path) { mutableStateOf<SpecTask?>(null) }
    val left = tasks.filter { !it.done }
    val few = shownRows(left.size, all)
    // An open build of this spec has comments that are not sent.
    val waits by hub.store.state.select(path) { unsentWait(unsentOn(it.runs, path)) }
    SectionHeader("Tasks · ${specProgress(tasks)}")
    left.take(few).forEach { t ->
        ItemRow(t.text, { shown = t }, RowLead.Ring(if (t.doing) RingState.Working else RingState.Task))
    }
    if (few < left.size) MoreRow("Show ${left.size - few} more", { all = true })
    if (left.isNotEmpty() && !hub.readOnly) BuildAllTasks(hub, path, waits)
    shown?.let { t ->
        val start = {
            hub.track("action:startTask")
            hub.askChat(startTaskPrompt(t, path))
        }
        TaskSheet(t, { shown = null }, start.takeIf { !t.doing && !hub.readOnly }, waits)
    }
}

// waits: why no task can be started now.
@Composable
private fun BuildAllTasks(hub: Hub, path: String, waits: String?) {
    Column(
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
    ) {
        waits?.let { Text(it, style = Type.footnote, color = palette.fgMuted) }
        Button("Build all", {
            hub.track("action:buildAll")
            hub.askChat("/build $path")
        }, enabled = waits == null)
    }
}

@Composable
private fun TaskSheet(t: SpecTask, onDismiss: () -> Unit, onStart: (() -> Unit)?, waits: String?) =
    Sheet(onDismiss, if (t.doing) "Task in progress" else "Task", padded = false, full = false) {
        Text(t.text, Modifier.padding(horizontal = Tokens.listPad), style = Type.body, color = palette.fg)
        if (onStart != null) {
            if (waits != null) {
                val pad = Modifier.padding(horizontal = Tokens.listPad).padding(top = Tokens.sp8)
                Text(waits, pad, style = Type.footnote, color = palette.fgMuted)
            }
            ButtonRow(Modifier.padding(top = Tokens.sp8)) {
                Button("Start", {
                    onDismiss()
                    onStart()
                }, Modifier.weight(1f), variant = ButtonVariant.Filled, enabled = waits == null, fill = true)
            }
        }
    }

private const val HIGHLIGHT_LIMIT = 400_000
private const val FLASH_MS = 1600L

@Composable
fun CodeView(
    text: String,
    lang: Lang,
    wrap: Boolean,
    line: Int? = null,
    onQuote: ((start: Int, end: Int, text: String) -> Unit)? = null
) {
    val lines = remember(text) { text.split('\n') }
    val spans by androidx.compose.runtime.produceState<List<List<SynSpan>>?>(null, text, lang) {
        value = if (text.length > HIGHLIGHT_LIMIT) null else withContext(Dispatchers.Default) { highlight(text, lang) }
    }
    val scroll = rememberScrollState()
    val target = findingScroll(line ?: 0, lines.size)
    val list = rememberLazyListState(initialFirstVisibleItemIndex = target ?: 0)
    var flash by remember(line) { mutableStateOf(target) }
    LaunchedEffect(line) {
        delay(FLASH_MS)
        flash = null
    }
    val haptic = LocalHapticFeedback.current
    var anchor by remember(text) { mutableStateOf<Int?>(null) }
    var pick by remember(text) { mutableStateOf<IntRange?>(null) }
    val clear = {
        anchor = null
        pick = null
    }
    BackHandler(pick != null, clear)
    Column(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.weight(1f).padding(vertical = Tokens.sp4), list) {
            itemsIndexed(lines, key = { i, _ -> i }, contentType = { _, _ -> "line" }) { i, l ->
                val picked = pick?.contains(i) == true
                Box(Modifier.background(if (picked || i == flash) palette.accentSoft else Color.Transparent)) {
                    CodeLine(
                        "${i + 1}",
                        spans?.getOrNull(i)?.let { highlighted(l, it) } ?: AnnotatedString(l),
                        wrap = wrap,
                        scroll = scroll,
                        onLongClick = onQuote?.let { {
                            haptic.performHapticFeedback(
                                HapticFeedbackType.LongPress
                            )
                            anchor = i
                            pick = i..i
                        }
                        },
                        onClick = onQuote?.let { { anchor?.let { a -> pick = minOf(a, i)..maxOf(a, i) } } }
                    )
                }
            }
        }
        pick?.let { p ->
            val which = if (p.first == p.last) "line ${p.first + 1}" else "lines ${p.first + 1} to ${p.last + 1}"
            ButtonsAcross(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)) {
                FootButton("Clear", clear)
                FootButton("Add $which", {
                    onQuote?.invoke(p.first + 1, p.last + 1, lines.slice(p).joinToString("\n"))
                    clear()
                }, filled = true)
            }
        }
    }
}

@Composable
fun DiffLinesView(lines: List<DiffLine>, lang: Lang, wrap: Boolean) {
    val scroll = rememberScrollState()
    if (lines.isEmpty()) {
        EmptyState("No changes", small = false)
        return
    }
    LazyColumn(Modifier.fillMaxSize().padding(vertical = Tokens.sp4)) {
        itemsIndexed(
            lines,
            key = { i, _ -> i },
            contentType = { _, _ -> "line" }
        ) { _, l -> DiffCodeLine(l, lang, wrap, scroll) }
    }
}

// The parts around the lines of a NumberedDiffView: one item over them, one after them, and what stands under a line.
class DiffAround(
    val head: @Composable () -> Unit,
    val foot: @Composable () -> Unit,
    val under: @Composable (DiffRow) -> Unit
)

// A long press on a line is `onComment`, a short one `onPress`.
@Composable
fun NumberedDiffView(
    rows: List<DiffRow>,
    lang: Lang,
    wrap: Boolean,
    list: LazyListState = rememberLazyListState(),
    around: DiffAround? = null,
    onPress: ((DiffRow) -> Unit)? = null,
    onComment: ((DiffRow) -> Unit)? = null
) {
    val scroll = rememberScrollState()
    val haptic = LocalHapticFeedback.current
    if (rows.isEmpty() && around == null) {
        EmptyState("No changes", small = false)
        return
    }
    val digits = remember(rows) { (rows.maxOfOrNull { it.no } ?: 0).toString().length }
    LazyColumn(Modifier.fillMaxSize().padding(vertical = Tokens.sp4), list) {
        around?.let { item(key = "head") { it.head() } }
        itemsIndexed(rows, key = { i, _ -> i }, contentType = { _, _ -> "row" }) { _, r ->
            val line = r.line.mark != '@'
            val long = onComment?.takeIf { line }?.let {
                {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    it(r)
                }
            }
            Column(if (around != null) Modifier.diffCard() else Modifier) {
                if (line) {
                    DiffCodeLine(
                        r.line,
                        lang,
                        wrap,
                        scroll,
                        onLongClick = long,
                        number = r.no.toString().padStart(digits),
                        onClick = onPress?.let { { it(r) } }
                    )
                } else {
                    GapLine(r.line.text, last = r === rows.last())
                }
                around?.under?.invoke(r)
            }
        }
        around?.let {
            item(key = "foot") {
                CardEnd()
                it.foot()
            }
        }
    }
}

@Composable
private fun PictureFile(hub: Hub, chat: String, path: String) {
    var tries by remember { mutableIntStateOf(0) }
    val read by produceState<Result<Bitmap?>?>(null, chat, path, tries) {
        value = null
        value = withContext(Dispatchers.Default) { Result.success(hub.image(chat, path)?.let(::decodeSharp)) }
    }
    val picture = read?.getOrNull()
    when {
        read == null -> Loading("Loading the picture…", small = false)
        picture == null -> NotLoaded("The picture could not be shown", small = false, raw = null, onRetry = { tries++ })
        else -> ZoomPicture(picture, path.substringAfterLast('/'))
    }
}
