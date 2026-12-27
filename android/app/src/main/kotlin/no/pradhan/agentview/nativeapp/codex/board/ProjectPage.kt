package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tabs
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.app.rowLink
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.board.look.Look
import no.pradhan.agentview.nativeapp.codex.board.look.LookFilter
import no.pradhan.agentview.nativeapp.codex.board.look.Pass
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.RoundMore

private const val OVERVIEW = "Overview"
private const val TASKS = "Tasks"
private val TABS = listOf(TabItem(OVERVIEW, OVERVIEW), TabItem(TASKS, TASKS))

private val LOOK_SAVER = Saver<Look, String>(
    { protocolJson.encodeToString(Look.serializer(), it) },
    { protocolJson.decodeFromString(Look.serializer(), it) }
)

// What the project is for. It is saved after a pause in the typing and when the page closes, and follows another device
// while nothing is typed.
@Composable
private fun Summary(stored: String, readOnly: Boolean, onSave: (String) -> Unit) {
    var typed by remember { mutableStateOf(stored) }
    var seen by remember { mutableStateOf(stored) }
    val save by rememberUpdatedState { if (typed.trim() != seen.trim()) onSave(typed) }
    LaunchedEffect(stored) {
        if (typed == seen) typed = stored
        seen = stored
    }
    LaunchedEffect(typed) {
        delay(SAVE_AFTER_MS)
        save()
    }
    DisposableEffect(Unit) { onDispose { save() } }
    if (readOnly) {
        if (stored.isNotEmpty()) Text(stored, style = Type.body, color = palette.fg)
        return
    }
    InlineField(
        typed,
        { typed = it },
        "Description",
        Modifier.fillMaxWidth(),
        placeholder = "Add description...",
        style = Type.body,
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences)
    )
}

@Composable
private fun Overview(project: Project, about: String, readOnly: Boolean, onSave: (String) -> Unit) = Column(
    Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp8)
) {
    Summary(about, readOnly, onSave)
    Text(
        "Properties",
        Modifier.padding(top = Tokens.sp12 + Tokens.sp2, bottom = Tokens.sp8).semantics { heading() },
        style = Type.callout.copy(fontWeight = FontWeight.SemiBold),
        color = palette.fgQuiet
    )
    val state = project.progress.state
    Row(
        Modifier.background(palette.containerLow, CircleShape).heightIn(min = Tokens.controlSm)
            .padding(start = Tokens.sp4, end = Tokens.sp4 + Tokens.gapXs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp2)
    ) {
        TileworkIcon(state.mark, null, Tokens.stateIcon, tint = state.tint())
        Text(state.label, style = Type.callout, color = palette.fg)
    }
}

@Composable
private fun ProjectMore(hub: Hub, project: Project, onBuild: (() -> Unit)?, onEdit: () -> Unit, onDelete: () -> Unit) {
    val copy = rememberCopyText()
    RoundMore { close ->
        val line = @Composable { text: String, icon: String, act: () -> Unit ->
            MenuItem(text, icon, {
                close()
                act()
            })
        }
        line("Copy link", "chain") { copy(rowLink("project", project.name), "Link") }
        if (hub.readOnly) return@RoundMore
        MenuSeparator()
        if (onBuild != null) line("Build", "play", onBuild)
        line("Edit project", "pen", onEdit)
        MenuSeparator()
        DeleteItem("Delete project", close, onDelete)
    }
}

// The page of a project: what it is for, and its tasks. Build writes the prompt in a new chat and leaves sending it to
// you.
@Composable
internal fun ProjectPage(hub: Hub, st: CodexState, name: String, to: ProjectLinks) {
    val act = remember(hub) { ProjectActions(hub.codex, hub::notify) }
    val rows = hub.board.rows(st.items)
    val project = rows.list.firstOrNull { it.name == name }
    if (project == null) {
        Column(Modifier.fillMaxSize()) {
            ItemHeader(to.back)
            EmptyState("This project is gone", small = false)
        }
        return
    }
    var renaming by remember { mutableStateOf(false) }
    var filtering by remember { mutableStateOf(false) }
    var tab by rememberSaveable { mutableStateOf(OVERVIEW) }
    var look by rememberSaveable(stateSaver = LOOK_SAVER) { mutableStateOf(Look()) }
    val list = rememberLazyListState()
    val open = rows.tasksOf(name)
    Column(Modifier.fillMaxSize()) {
        ItemHeader(to.back, list::scrolled, { ProjectName(name, large = false) }) {
            if (!hub.readOnly) RoundAction("compose", "New task", { to.add(name) })
            val build = { hub.openNew { buildText(name, open) } }
            ProjectMore(hub, project, build.takeIf { open.isNotEmpty() }, { renaming = true }) {
                to.back()
                act.remove(name)
            }
        }
        val tabs = @Composable {
            val filter = { filtering = true }.takeIf { tab == TASKS }
            Tabs(
                TABS,
                tab,
                { tab = it },
                pills = true,
                filtered = look.filters > 0,
                filters = look.filters,
                onFilter = filter
            )
        }
        val groups = remember(rows, look, name) {
            rows.groups(look.copy(projects = Pass(values = listOf(name))), System.currentTimeMillis())
        }
        TitledList(list, { ProjectName(name, large = true) }, tabs) {
            if (tab == OVERVIEW) {
                item(key = "overview") {
                    val about = rows.rowOf(project)?.text.orEmpty()
                    Overview(project, about, hub.readOnly) { act.summary(name, it) }
                }
                return@TitledList
            }
            if (groups.isEmpty()) {
                val clear = { look = Look() }
                val add = { to.add(name) }.takeUnless { hub.readOnly }
                item(key = "none") { NoTasks(clear.takeIf { look.filters > 0 }, add) }
            }
            taskGroups(groups, look, { null }, { look = it }, to.open)
        }
    }
    if (filtering) LookFilter(look, null, { look = it }) { filtering = false }
    if (renaming) {
        TextDialog("Edit project", name, "Save", { typed ->
            renaming = false
            act.rename(name, typed)?.let(to.renamed)
        }, { renaming = false })
    }
}

@Composable
private fun ProjectName(name: String, large: Boolean) = Row(
    if (large) Modifier.padding(horizontal = Tokens.headPad) else Modifier,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
    verticalAlignment = Alignment.CenterVertically
) {
    TileworkIcon(PROJECT_ICON, null, Tokens.icon, tint = palette.markPlain)
    if (large) {
        Text(name, Modifier.semantics { heading() }, style = Type.pageTitle, color = palette.fgStrong)
    } else {
        SmallTitle(name)
    }
}
