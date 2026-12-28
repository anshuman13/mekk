package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Sheet
import kotlinx.serialization.json.JsonObject
import no.pradhan.agentview.nativeapp.app.SpecLink
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.chat.ChatMenuItems
import no.pradhan.agentview.nativeapp.chat.chats.titleSwipe
import no.pradhan.agentview.nativeapp.chat.work.OverLine
import no.pradhan.agentview.nativeapp.net.BuildActs
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ops.pulls.close
import no.pradhan.agentview.nativeapp.sessions.folderKey
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// Back closes what is open on the page first, then leaves the chat. The name of the open page stands on the page
// itself, so the header has what it belongs to: the folder, or the page it was opened from.
@Composable
internal fun PageTop(page: BuildPage, chat: PageChat, onBack: (() -> Unit)?) {
    val place = page.place
    if (page.asksNight) return WhereHeader(null, "Build overnight", { page.night(false) })
    val opened = place.copy(opened = place.opened.filter { it.body != Body.Picture })
    val way = wayTo(page.plan, page.build, opened)
    Over(chat)
    Box(Modifier.titleSwipe(chat.facts.onStep)) {
        if (way.size > 1) {
            WhereHeader(null, way[way.lastIndex - 1].label, page::back) { PageMenu(page, chat) }
        } else {
            FolderHeader(folderOf(page, chat), onBack) { PageMenu(page, chat) }
        }
    }
}

@Composable
private fun folderOf(page: BuildPage, chat: PageChat): String {
    val ws by page.hub.workspace.collectAsStateWithLifecycle()
    return remember(chat.cwd, ws) { folderName(folderKey(chat.cwd, ws.repos, ws.trees)) }
}

// Over the conversation: the page it belongs to.
@Composable
internal fun TalkTop(page: BuildPage, chat: PageChat, onClose: () -> Unit) {
    val title = wayTo(page.plan, page.build, page.place).firstOrNull()?.label ?: chat.title
    Over(chat)
    Box(Modifier.titleSwipe(chat.facts.onStep)) { WhereHeader(null, title, onClose) { PageMenu(page, chat) } }
}

@Composable
private fun Over(chat: PageChat) {
    val over = chat.facts.over ?: return
    OverLine(over, "chat", chat.facts.onParent, icon = "arrow-up", onOpen = chat.facts.onSibling)
}

@Composable
private fun PageMenu(page: BuildPage, chat: PageChat) {
    var others by remember { mutableStateOf(false) }
    var history by remember { mutableStateOf(false) }
    var sure by remember { mutableStateOf<TaskAct?>(null) }
    val build = page.build?.takeIf { !page.onPlan }
    val hold = build?.let { holdOn(page, it) }
    RoundMore { close ->
        val then = { step: () -> Unit ->
            {
                close()
                step()
            }
        }
        val enabled = !page.hub.readOnly
        MenuItem("Session", "comment-discussion", then(page::talk))
        if (build != null) TaskItems(page, build, then) { sure = it }
        if (hold != null) MenuItem(hold.label, hold.icon, then { page.tellBuild(hold.act) }, enabled = enabled)
        PlanItems(page, then)
        if (choices(page).size > 1) MenuItem("Other builds", "list-unordered", then { others = true })
        if (build != null) MenuItem("What happened", "history", then { history = true })
        MenuItem("Find in conversation", "search", then { chat.panels.find = true })
        MenuItem("New chat", "edit", then { page.hub.openNew(from = chat.cwd) })
        ChatMenuItems(chat.panels, chat.facts, close)
        MenuSeparator()
        build?.let { BuildItems(page, it, close) }
        MenuItem("Archive", "archive", then { chat.panels.dialog = "archive" }, danger = true, enabled = chat.saved)
    }
    if (history && build != null) HistorySheet(page, build) { history = false }
    if (others) OtherBuilds(page) { others = false }
    sure?.let { act -> SureTask(page, act) { sure = null } }
}

@Composable
private fun PlanItems(page: BuildPage, then: (() -> Unit) -> () -> Unit) {
    if (page.plan?.takeIf { page.onPlan && !it.started }?.check != null) {
        val change = then { page.talkAbout(CHANGE_CHECK) }
        MenuItem("Change the check", "terminal", change, enabled = !page.hub.readOnly)
    }
    val spec = specOf(page) ?: return
    MenuItem("Open the text of the plan", "file", then { page.hub.shell.spec.value = SpecLink(spec, page.chat) })
}

private const val CHANGE_CHECK = "Change the check command: "

// The feature that is open, or the one of the open task, can be paused while nothing of it asks.
@Composable
private fun holdOn(page: BuildPage, build: EngineBuild): Hold? {
    val shown = page.shown
    val part = when (shown?.body) {
        Body.Part -> build.parts.firstOrNull { it.id == shown.id }
        Body.Task, Body.Agent -> shown.id.toIntOrNull()?.let { featureOf(build, homeOf(build, it)) }
        else -> onlyFeature(build)
    } ?: return null
    return holdOf(build, part, asksOf(build, part, rememberAsks(page, build)).isNotEmpty())
}

// What asks first. aside: it is set aside, else a new agent starts it over.
private class TaskAct(val n: Int, val aside: Boolean)

// What can be done with the open task.
@Composable
private fun TaskItems(
    page: BuildPage,
    build: EngineBuild,
    then: (() -> Unit) -> () -> Unit,
    onAct: (TaskAct) -> Unit
) {
    val shown = page.shown?.takeIf { it.body == Body.Task || it.body == Body.Agent } ?: return
    val work = shown.id.toIntOrNull()?.let { workOf(build, agentAt(build, it)) } ?: return
    val n = work.n
    val enabled = !page.hub.readOnly
    if (shown.body == Body.Task && work.hasAgent) {
        MenuItem("Session of this task", "comment-discussion", then { page.open(Body.Agent, "$n") })
    }
    if (canStartOver(build, work)) {
        MenuItem("Start this task over", "refresh", then { onAct(TaskAct(n, aside = false)) }, enabled = enabled)
    }
    if (canSetAside(build, work)) {
        MenuItem("Set this task aside", "archive", then { onAct(TaskAct(n, aside = true)) }, enabled = enabled)
    }
}

@Composable
private fun SureTask(page: BuildPage, act: TaskAct, onDismiss: () -> Unit) = if (act.aside) {
    ConfirmDialog(
        "Set this task aside?",
        "It is not built, and neither is what comes after it. You can start it over later.",
        "Set aside",
        { page.tellBuild(BuildActs.setAside(act.n)) },
        onDismiss = onDismiss
    )
} else {
    ConfirmDialog(
        "Start this task over?",
        "Its agent stops, and a new one begins the task again.",
        "Start over",
        { page.tellBuild(BuildActs.startOver(act.n)) },
        onDismiss = onDismiss
    )
}

private fun specOf(page: BuildPage) =
    (if (page.onPlan) page.plan?.spec else page.build?.spec)?.ifEmpty { null }

@Composable
private fun BuildItems(page: BuildPage, build: EngineBuild, close: () -> Unit) {
    val enabled = !page.hub.readOnly
    val tell = { act: JsonObject ->
        close()
        page.tellBuild(act)
    }
    if (build.state == "running") {
        MenuItem("Pause after this task", "debug-pause", { tell(BuildActs.pause()) }, enabled = enabled)
    }
    if (build.state in GOES_ON) {
        MenuItem("Resume", "debug-continue", { tell(BuildActs.resume()) }, enabled = enabled)
    }
    if (build.state !in ENDED) {
        MenuItem("Stop build", "debug-stop", { tell(BuildActs.stop()) }, danger = true, enabled = enabled)
    }
}

private val GOES_ON = setOf("pausing", "paused")

// id, title and what it is.
private fun choices(page: BuildPage): List<Triple<String, String, String>> {
    val plan = page.plan?.takeIf { !it.started }?.let { Triple(PICK_PLAN, it.title, "Plan") }
    val builds = page.build?.builds.orEmpty().asReversed().map {
        val state = if (it.needsYou) "Needs you" else it.state.replaceFirstChar { c -> c.uppercase() }
        Triple(it.id, it.title, "$state \u00b7 ${it.done} of ${it.total}")
    }
    return listOfNotNull(plan) + builds
}

@Composable
private fun OtherBuilds(page: BuildPage, onDismiss: () -> Unit) = Sheet(
    onDismiss,
    "Builds of this chat",
    padded = false,
    full = false
) {
    val shown = if (page.onPlan) PICK_PLAN else page.build?.id
    Group {
        choices(page).forEachIndexed { i, (id, title, meta) ->
            if (i > 0) Hairline()
            ChoiceRow(title, meta, checked = id == shown, onClick = {
                page.pick(id)
                onDismiss()
            })
        }
    }
}
