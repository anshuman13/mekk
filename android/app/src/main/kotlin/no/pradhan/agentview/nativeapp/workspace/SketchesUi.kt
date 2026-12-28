package no.pradhan.agentview.nativeapp.workspace

import android.annotation.SuppressLint
import android.content.Context
import android.net.Uri
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterExitState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.ThemeMode
import io.github.anshuman13.tilework.TileworkTheme
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.motionOff
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.pushTransition
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import no.pradhan.agentview.nativeapp.app.DeepLink
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.deleteSketch
import no.pradhan.agentview.nativeapp.app.hub.readFile
import no.pradhan.agentview.nativeapp.app.hub.renameSketch
import no.pradhan.agentview.nativeapp.app.hub.restoreSketch
import no.pradhan.agentview.nativeapp.app.hub.sketches
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.folders.rememberFolder
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.PicturePages
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.RowPicture
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.ui.themeOf
import no.pradhan.agentview.sketch.Screen
import no.pradhan.agentview.sketch.SketchScreen
import kotlin.math.abs

private const val MOVED = "It may have moved or been deleted"

internal fun parseSketches(body: String): List<SketchFile> = protocolJson.decodeFromString(
    ListSerializer(SketchFile.serializer()),
    body
)

// Sketches: the mockups the agent wrote with /sketch, and a frame that shows one.
@Composable
fun SketchesScreen(hub: Hub, direct: String, onBack: () -> Unit) {
    // A sketch opened from a chat shows by its path, without the list, and Back returns to that chat.
    if (direct.isNotEmpty()) {
        return SketchView(hub, SketchFile(sketchName(direct), direct), ready = true, onBack = onBack)
    }
    val chat by hub.store.state.select { it.shownId }
    val (load, reload) = rememberLoad(chat) { hub.sketches() }
    var open by rememberSaveable(chat) { mutableStateOf<String?>(null) }
    var want by remember { mutableStateOf<String?>(null) }
    val slug by hub.sketchSlug.collectAsStateWithLifecycle()
    LaunchedEffect(slug) {
        slug?.let {
            want = it
            hub.sketchSlug.value = null
        }
    }
    val sketches = load.data
    LaunchedEffect(want, load.busy) {
        val w = want ?: return@LaunchedEffect
        if (!load.busy) {
            open = w.takeIf { sketchOpenable(it, sketches.orEmpty().map { s -> s.name }) }
            want = null
        }
    }
    val file = sketches?.firstOrNull { it.name == open }
    TellPage {
        pageText("Sketches", file?.name) {
            fact("Open sketch", file?.path)
            if (file == null) list("Sketches", sketches.orEmpty().map { it.name })
        }
    }
    val still = motionOff()
    // Zoom in on open and out on back, instant at animator scale 0.
    Box(Modifier.fillMaxSize()) {
        Box(if (file != null) Modifier.fillMaxSize().clearAndSetSemantics {} else Modifier.fillMaxSize()) {
            SketchList(hub, load, reload, onBack) { open = it }
        }
        AnimatedContent(
            file,
            Modifier.fillMaxSize(),
            transitionSpec = { pushTransition(still, zoom = true) },
            label = "sketch"
        ) { shown ->
            if (shown != null) {
                Box(
                    Modifier.fillMaxSize().background(
                        palette.bg
                    ).clickable(indication = null, interactionSource = null) {}
                ) {
                    // A WebView ignores the Compose fade and scale, so the frame joins once the zoom has settled.
                    SketchView(
                        hub,
                        shown,
                        ready = transition.currentState == EnterExitState.Visible,
                        onBack = { open = null }
                    )
                }
            }
        }
    }
}

@Composable
private fun SketchList(
    hub: Hub,
    load: Loaded<List<SketchFile>>,
    reload: () -> Unit,
    onBack: () -> Unit,
    onOpen: (String) -> Unit
) {
    val chat by hub.store.state.select { it.shownId }
    var query by rememberSaveable(chat) { mutableStateOf("") }
    val sketches = load.data
    Column(Modifier.fillMaxSize()) {
        FolderHeader(rememberFolder(hub), onBack) {
            RoundMore { close ->
                MenuItem("New sketch", "add", {
                    close()
                    newSketch(hub)
                })
                MenuItem("Refresh", "refresh", {
                    close()
                    reload()
                })
            }
        }
        LargeTitle("Sketches")
        Box(Modifier.weight(1f)) {
            PageBody {
                when {
                    sketches == null -> LoadState("the sketches", load, reload)
                    sketches.isEmpty() -> EmptyState(
                        "No sketches yet",
                        hint = "Ask a session to draw a screen with /sketch. It shows here.",
                        icon = "sketch",
                        small = false
                    )
                    else -> Column {
                        LoadState("the sketches", load, reload)
                        SearchField(query, { query = it }, "Search sketches")
                        SketchRows(hub, sketches, query, reload, onOpen)
                    }
                }
            }
        }
        if (sketches?.isEmpty() == true) {
            FootButtons(hub.shell.snackFloor) { FootButton("New sketch", { newSketch(hub) }, filled = true) }
        }
    }
}

@Composable
private fun SketchRows(
    hub: Hub,
    sketches: List<SketchFile>,
    query: String,
    reload: () -> Unit,
    onOpen: (String) -> Unit
) {
    var renaming by remember { mutableStateOf<SketchFile?>(null) }
    var deleting by remember { mutableStateOf<SketchFile?>(null) }
    val download = rememberSketchDownload(hub)
    val matching = if (query.isBlank()) sketches else sketches.filter { sketchMatches(it.name, query) }
    val now = System.currentTimeMillis()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        if (matching.isEmpty()) item(key = "none") { HintLine("No results") }
        items(matching, key = { it.path }) { s ->
            val open = { onOpen(s.name) }
            val time = agoShort(s.mtime.toLong(), now)
            ItemRow(sketchTitle(s.name), open, RowLead.Icon("sketch"), time = time, menu = { close ->
                SketchMenu(close, open, { renaming = s }, { download(s) }) { deleting = s }
            })
        }
    }
    renaming?.let { s ->
        TextDialog(
            "Rename sketch",
            sketchTitle(s.name),
            "Rename",
            { rename(hub, s, it, reload) },
            { renaming = null },
            maxLength = 120,
            detail = "The sketch file gets the new name."
        )
    }
    deleting?.let { s ->
        ConfirmDialog(
            "Delete ${sketchTitle(s.name)}?",
            "",
            "Delete",
            { delete(hub, s, reload) },
            onDismiss = { deleting = null }
        )
    }
}

private fun delete(hub: Hub, s: SketchFile, reload: () -> Unit) = hub.deleteSketch(s.name) { ok ->
    if (ok) {
        reload()
        hub.notify("${sketchTitle(s.name)} deleted") { hub.restoreSketch(s.name) { if (it) reload() } }
    }
}

private fun rename(hub: Hub, s: SketchFile, to: String, reload: () -> Unit) = when (sketchRename(to, s.name)) {
    null -> hub.notify("Not a valid sketch name")
    s.name -> Unit
    else -> hub.renameSketch(s.name, to) { if (it) reload() }
}

@Composable
private fun SketchMenu(
    close: () -> Unit,
    onOpen: () -> Unit,
    onRename: () -> Unit,
    onDownload: () -> Unit,
    onDelete: () -> Unit
) {
    MenuItem("Open", "sketch", {
        close()
        onOpen()
    })
    MenuItem("Rename", "edit", {
        close()
        onRename()
    })
    MenuItem("Download", "desktop-download", {
        close()
        onDownload()
    })
    MenuSeparator()
    MenuItem("Delete", "trash", {
        close()
        onDelete()
    }, danger = true)
}

// Whether the app shows dark, which a sketch starts in too.
@Composable
private fun appIsDark(hub: Hub): Boolean = when (hub.theme.collectAsStateWithLifecycle().value) {
    "dark" -> true
    "light" -> false
    else -> isSystemInDarkTheme()
}

@Composable
private fun rememberSketchDownload(hub: Hub): (SketchFile) -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf<SketchFile?>(null) }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri: Uri? ->
        val file = pending ?: return@rememberLauncherForActivityResult
        pending = null
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val ok = runCatching {
                val f = hub.readFile(file.path)
                check(!f.binary && f.error == null) { f.error ?: "not text" }
                withContext(Dispatchers.IO) {
                    context.contentResolver.openOutputStream(uri)?.use { it.write(f.content.toByteArray()) }
                        ?: error("no file")
                }
            }.isSuccess
            hub.notify(if (ok) "Saved ${file.name}" else "Not downloaded")
        }
    }
    return { file ->
        pending = file
        save.launch(file.name)
    }
}

private fun newSketch(hub: Hub) {
    if (hub.readOnly) {
        hub.notify(READ_ONLY_SENT)
        return
    }
    hub.setDraft(hub.pageChat, "/sketch ")
    hub.link.value = DeepLink(chat = hub.pageChat)
}

private const val FIRST_STATE = "data-state=\"filled\""

@Composable
private fun SketchView(hub: Hub, file: SketchFile, ready: Boolean, onBack: () -> Unit) {
    BackHandler(onBack = onBack)
    val cwd by hub.store.state.select { st -> shownCwd(st).orEmpty() }
    val (load, reload) = rememberLoad(file.path, hub.pageChat) { hub.readSketch(file.path) }
    var desktop by rememberSaveable { mutableStateOf(false) }
    var dark by rememberSaveable { mutableStateOf<Boolean?>(null) }
    val isDark = dark ?: appIsDark(hub)
    Column(Modifier.fillMaxSize()) {
        SketchHeader(file, cwd, onBack, desktop to { desktop = !desktop }, isDark to { dark = !isDark })
        val f = load.data
        when {
            f == null -> LoadState("the sketch", load, reload)
            f.problem != null -> SketchProblem(if (f.problem == "large") "Too large to show" else MOVED)
            !ready -> Unit
            f.screen != null -> DrawnSketch(hub, f, f.screen, isDark, Modifier.weight(1f))
            else -> SketchPreview(f.page, isDark, desktop)
        }
    }
}

@Composable
private fun SketchHeader(
    file: SketchFile,
    cwd: String,
    onBack: () -> Unit,
    desktop: Pair<Boolean, () -> Unit>,
    dark: Pair<Boolean, () -> Unit>
) {
    WhereHeader("sketch", "Sketches", onBack) {
        RoundMore { close ->
            MenuItem(if (dark.first) "Light" else "Dark", "color-mode", {
                close()
                dark.second()
            })
            if (!isDrawn(file.name)) {
                MenuItem("Desktop width", "vm", {
                    close()
                    desktop.second()
                }, checked = desktop.first)
            }
            MenuSeparator()
            CopyPathItems(file.path, cwd) { close() }
        }
    }
    LargeTitle(sketchTitle(file.name), lines = 1)
}

// Its states beside each other, to swipe. One for the phone is drawn here, one for the desktop is a picture to zoom in.
@Composable
private fun DrawnSketch(hub: Hub, sketch: ReadSketch, screen: Screen, dark: Boolean, modifier: Modifier = Modifier) {
    val look by hub.look.collectAsStateWithLifecycle()
    val mode = if (dark) ThemeMode.Dark else ThemeMode.Light
    val states = screen.names.mapIndexed { i, name ->
        RowPicture("$i", name) {
            if (sketch.forPhone) {
                TileworkTheme(themeOf(look), mode) { SketchScreen(screen, i) }
            } else {
                val page = remember(sketch, dark, i) {
                    val shown = sketch.page.replaceFirst(FIRST_STATE, "data-state=\"${stateSlug(name)}\"")
                    sketchPage(shown, if (dark) "dark" else "light", true)
                }
                SketchFrame(page, true, swiped = true)
            }
        }
    }
    PicturePages(states, modifier.padding(vertical = Tokens.sp4))
}

@Composable
internal fun SketchPreview(html: String, dark: Boolean, desktop: Boolean, modifier: Modifier = Modifier.fillMaxSize()) {
    if (html.length > MAX_SKETCH) {
        Box(modifier) { SketchProblem("Too large to show") }
    } else {
        SketchFrame(
            remember(html, dark, desktop) { sketchPage(html, if (dark) "dark" else "light", desktop) },
            desktop,
            modifier
        )
    }
}

@Composable
private fun SketchProblem(hint: String) = EmptyState("Could not show the sketch", hint = hint, small = false)

// Compose lets a view be as tall as its content, and a web view then counts every length in vh of its page as zero.
internal fun WebView.fillFrame() {
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
}

internal fun WebSettings.asSketch() = object : SketchSettings {
    override var javaScript by this@asSketch::javaScriptEnabled
    override var blockNetwork by this@asSketch::blockNetworkLoads
    override var fileAccess by this@asSketch::allowFileAccess
    override var contentAccess by this@asSketch::allowContentAccess
}

// Inside a scrolling sheet a drag scrolls the sketch where the page has room that way, else the sheet.
@SuppressLint("ClickableViewAccessibility")
private fun WebView.dragsInSheet() {
    var downX = 0f
    var downY = 0f
    setOnTouchListener { v, e ->
        if (e.actionMasked == MotionEvent.ACTION_DOWN) {
            downX = e.x
            downY = e.y
        }
        if (e.actionMasked == MotionEvent.ACTION_MOVE && v.hasRoom(e.x - downX, e.y - downY)) {
            v.parent?.requestDisallowInterceptTouchEvent(true)
        }
        false
    }
}

private fun View.hasRoom(dx: Float, dy: Float) =
    if (abs(dy) >= abs(dx)) canScrollVertically(if (dy < 0) 1 else -1) else canScrollHorizontally(if (dx < 0) 1 else -1)

private const val ZOOMED = 1.05f

// A web view holds on to every drag. Among pictures to swipe (`swiped`) the swipe is theirs until the page is zoomed in.
private class SketchHolder(context: Context, private val web: WebView, private val swiped: Boolean) :
    FrameLayout(context) {
    // The scale at which all of the page shows, which is the smallest it has.
    private var whole = Float.MAX_VALUE
    private var now = 0f

    init {
        addView(web)
    }

    fun scaled(to: Float) {
        whole = minOf(whole, to)
        now = to
    }

    override fun requestDisallowInterceptTouchEvent(disallow: Boolean) =
        super.requestDisallowInterceptTouchEvent(disallow && (!swiped || now > whole * ZOOMED))
}

@Composable
internal fun SketchFrame(
    page: String,
    desktop: Boolean,
    modifier: Modifier = Modifier.fillMaxSize(),
    // It is one of the pictures to swipe, and a pinch zooms it.
    swiped: Boolean = false
) {
    AndroidView(
        modifier = modifier,
        factory = { ctx ->
            val made = WebView(ctx).apply {
                fillFrame()
                lockSketch(settings.asSketch())
                settings.setSupportZoom(swiped)
                settings.builtInZoomControls = swiped
                settings.displayZoomControls = false
                visibility = View.INVISIBLE
                webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true
                    override fun onPageFinished(
                        view: WebView,
                        url: String?
                    ) { view.visibility = View.VISIBLE }
                    override fun onScaleChanged(view: WebView, oldScale: Float, newScale: Float) {
                        (view.parent as? SketchHolder)?.scaled(newScale)
                    }
                }
                dragsInSheet()
            }
            SketchHolder(ctx, made, swiped)
        },
        update = { frame ->
            val web = frame.getChildAt(0) as WebView
            val key = desktop to page
            if (web.tag != key) {
                web.tag = key
                web.settings.useWideViewPort = desktop
                web.settings.loadWithOverviewMode = desktop
                web.loadDataWithBaseURL(null, page, "text/html", "utf-8", null)
            }
        },
        onRelease = { (it.getChildAt(0) as WebView).destroy() },
    )
}
