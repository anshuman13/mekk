package no.pradhan.agentview.nativeapp.ops

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.ErrorState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.Undoable
import no.pradhan.agentview.nativeapp.app.hub.command
import no.pradhan.agentview.nativeapp.app.hub.loginMcp
import no.pradhan.agentview.nativeapp.app.hub.openConnectors
import no.pradhan.agentview.nativeapp.app.hub.quietCommand
import no.pradhan.agentview.nativeapp.app.hub.saveMcpGroup
import no.pradhan.agentview.nativeapp.app.hub.setMcpConnector
import no.pradhan.agentview.nativeapp.chat.can
import no.pradhan.agentview.nativeapp.chat.composer.ACCOUNT_LABEL
import no.pradhan.agentview.nativeapp.chat.composer.useText
import no.pradhan.agentview.nativeapp.chat.transcript.firstLine
import no.pradhan.agentview.nativeapp.net.Capabilities
import no.pradhan.agentview.nativeapp.net.McpTool
import no.pradhan.agentview.nativeapp.sessions.metaLine
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.itemGroup
import no.pradhan.agentview.nativeapp.ui.openLink

private const val LOGIN_POLLS = 120
private const val LOGIN_POLL_MS = 5000L
private const val TOOL_FILTER_MIN = 6

// A server's page: its state, one main button, its details and its tools. The rest is in the More menu.
@Composable
internal fun McpDetail(
    hub: Hub,
    r: McpRow,
    rows: List<McpRow>,
    calls: Pair<Int, Int>?,
    onCheck: () -> Unit,
    recheck: () -> Unit,
    onBack: () -> Unit
) {
    BackHandler(onBack = onBack)
    val caps = hub.store.state.value.session?.capabilities ?: Capabilities()
    val st = mcpDetailState(r, caps.can("mcpEdit"), caps.can("connectors"))
    val use = { tool: String? -> hub.draftPrompt(useText(r.name, tool)) }
    var q by rememberSaveable(r.name) { mutableStateOf("") }
    val open = rememberSaveable(r.name) { mutableStateOf(listOf<String>()) }
    var shown by remember(r.name) { mutableStateOf<McpTool?>(null) }
    val all = r.server.tools.orEmpty()
    val tools = all.filter { toolMatches(it, q) }
    Column(Modifier.fillMaxSize()) {
        PageHeader(mcpShortName(r.name), onBack = onBack) {
            MoreButton { close -> McpDetailMenu(hub, r, st, recheck, close) }
        }
        PageBody {
            LazyColumn(Modifier.fillMaxSize()) {
                item { McpStatus(hub, r, st, onCheck) }
                item { McpActions(hub, r, rows, st, { use(null) }, recheck) }
                item { McpDetails(hub, r, st, calls, caps.can("mcpEdit")) }
                if (all.size > TOOL_FILTER_MIN) item { SearchField(q, { q = it }, "Search the tools") }
                if (tools.isEmpty()) item { NoTools(r, st) }
                mcpTools(tools, open, q.isNotEmpty(), use.takeIf { st.use }) { shown = it }
                item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
            }
        }
    }
    shown?.let { t -> McpToolSheet(t, { use(t.name) }.takeIf { st.use }) { shown = null } }
}

private fun toolMatches(t: McpTool, q: String) =
    listOf(t.name, t.title.orEmpty(), t.description).any { it.contains(q, true) }

@Composable
private fun McpStatus(hub: Hub, r: McpRow, st: McpDetailState, onCheck: () -> Unit) {
    if (!st.showError) {
        SettingsRow("Status", value = mcpState(r).first)
        r.server.error?.takeIf { r.server.blocked != null }?.let { HintLine(it) }
        return
    }
    ErrorState(
        "Could not connect to ${mcpShortName(r.name)}",
        small = true,
        action = if (st.reconnect) "Reconnect" else "Check again",
        onRetry = { if (st.reconnect) hub.command(mcpReconnectCmd(r.name)) else onCheck() }
    )
}

@Composable
private fun NoTools(r: McpRow, st: McpDetailState) = Column {
    val (none, hint) = st.noTools
    if (r.server.tools.isNullOrEmpty()) {
        HintLine(none)
        if (hint != null) HintLine(hint)
    } else {
        HintLine("No results")
    }
}

private fun LazyListScope.mcpTools(
    tools: List<McpTool>,
    open: MutableState<List<String>>,
    searching: Boolean,
    use: ((String) -> Unit)?,
    onOpen: (McpTool) -> Unit
) = mcpToolGroups(tools).forEach { (name, list) ->
    itemGroup(
        name,
        list.withIndex().toList(),
        key = { "$name-${it.index}" },
        open = searching || name in open.value,
        onOpen = { open.value += name },
        start = Tokens.listPad
    ) { (_, t) -> ToolRow(t, use) { onOpen(t) } }
}

@Composable
private fun ToolRow(t: McpTool, use: ((String) -> Unit)?, onOpen: () -> Unit) {
    val add = use?.let { SwipeAction("Add to chat", "comment") { it(t.name) } }
    val menu: @Composable ColumnScope.(() -> Unit) -> Unit = { close ->
        MenuItem("Add to chat", "comment", {
            close()
            add?.onSwipe?.invoke()
        })
    }
    ItemRow(
        t.title ?: t.name,
        onOpen,
        RowLead.None,
        line = firstLine(t.description),
        start = add,
        menu = menu.takeIf { add != null }
    )
}

// One entry of the server's More menu.
private class McpEntry(val text: String, val icon: String, val run: () -> Unit)

@Composable
private fun McpDetailMenu(hub: Hub, r: McpRow, st: McpDetailState, recheck: () -> Unit, close: () -> Unit) {
    val groups by hub.mcpGroups.collectAsStateWithLifecycle()
    val link = openLink()
    val url = r.server.command?.takeIf { it.startsWith("http") }
    val entries = accountEntries(hub, r, st, recheck) + listOfNotNull(
        st.toggle?.let { chatEntry(hub, r, it == "enable") },
        if (r.account == null) moveEntry(hub, r, groups) else null,
        hideEntry(hub, r, mcpHidden(r.name, groups)),
        url?.let { McpEntry("Open URL", "link-external") { link(it) } }
    )
    entries.forEach { e ->
        MenuItem(e.text, e.icon, {
            close()
            e.run()
        })
    }
}

private fun accountEntries(hub: Hub, r: McpRow, st: McpDetailState, recheck: () -> Unit): List<McpEntry> {
    if (hub.readOnly) return emptyList()
    return listOfNotNull(
        r.connector?.let { app ->
            McpEntry(if (app.enabled) "Turn off" else "Turn on", if (app.enabled) "circle-slash" else "play") {
                hub.setMcpConnector(app.id, !app.enabled) { if (it) recheck() }
            }
        },
        if (st.manage) McpEntry("Manage on claude.ai", "key") { hub.openConnectors(r.account) {} } else null
    )
}

private fun chatEntry(hub: Hub, r: McpRow, on: Boolean) =
    McpEntry(if (on) "Enable" else "Disable for this chat", if (on) "play" else "circle-slash") {
        hub.command(mcpToggleCmd(r.name, on))
    }

private fun moveEntry(hub: Hub, r: McpRow, groups: Map<String, String>): McpEntry {
    val to = if (mcpGroup(r, groups) == "work") "personal" else "work"
    return McpEntry("Move to ${to.replaceFirstChar { it.uppercase() }}", "arrow-swap") {
        hub.setMcpGroup(mcpGroupKey(r.name), to)
    }
}

private fun hideEntry(hub: Hub, r: McpRow, hidden: Boolean) =
    McpEntry(if (hidden) "Show it again" else "Hide from the list", if (hidden) "eye" else "eye-closed") {
        hub.hideMcp(r, !hidden)
    }

private fun Hub.hideMcp(r: McpRow, hide: Boolean) {
    setMcpGroup(mcpHideKey(r.name), if (hide) "hidden" else "shown")
    if (!hide) return
    undoable.tryEmit(Undoable("${mcpShortName(r.name)} is hidden. Chats still have it.") { hideMcp(r, false) })
}

private fun Hub.setMcpGroup(service: String, group: String) {
    val before = mcpGroups.value
    mcpGroups.value = before + (service to group)
    saveMcpGroup(service, group) { ok -> if (!ok) mcpGroups.value = before }
}

private fun mcpGroup(r: McpRow, groups: Map<String, String>) = when {
    r.account != null -> if (r.account == "main") "personal" else "work"
    else -> if (mcpPersonal(r.name, groups)) "personal" else "work"
}

// The page's buttons: Connect or Sign in where the server waits for that, else Add to chat, with Reconnect beside.
@Composable
private fun McpActions(
    hub: Hub,
    r: McpRow,
    rows: List<McpRow>,
    st: McpDetailState,
    use: () -> Unit,
    recheck: () -> Unit
) {
    val login = st.login.takeIf { !hub.readOnly }
    if (login != null) return McpLoginButtons(hub, r, rows, st, login, recheck)
    val link = openLink()
    val signIn = r.connector?.signInUrl.takeIf { !hub.readOnly }
    val again = st.reconnect && !st.showError
    when {
        signIn != null -> ActionRow(hub, r, again, "Sign in") { link(signIn) }
        st.use -> ActionRow(hub, r, again, "Add to chat", run = use)
        again -> ActionRow(hub, r, reconnect = true)
    }
}

@Composable
private fun ActionRow(
    hub: Hub,
    r: McpRow,
    reconnect: Boolean,
    main: String? = null,
    enabled: Boolean = true,
    run: () -> Unit = {}
) = ButtonRow(Modifier.padding(vertical = Tokens.sp4)) {
    val each = Modifier.weight(1f)
    if (reconnect) Button("Reconnect", { hub.command(mcpReconnectCmd(r.name)) }, each, fill = true)
    if (main != null) Button(main, run, each, variant = ButtonVariant.Filled, enabled = enabled, fill = true)
}

// A connection of claude.ai is signed in to on this phone. The page of any other one ends on the Mac, so the phone asks
// first whether you are there. Both are looked at every 5 s, for up to 10 min, until the sign-in shows.
@Composable
private fun McpLoginButtons(
    hub: Hub,
    r: McpRow,
    rows: List<McpRow>,
    st: McpDetailState,
    login: McpLogin,
    recheck: () -> Unit
) {
    val claude = login == McpLogin.ClaudeAi
    var opened by remember(r.name, r.account) { mutableStateOf(false) }
    var without by remember(r.name, r.account) { mutableStateOf(emptySet<String>()) }
    var busy by remember(r.name, r.account) { mutableStateOf(false) }
    var asks by remember(r.name) { mutableStateOf(false) }
    val link = openLink()
    val mac = macName(hub)
    WhileStarted(r.name) { hub.setup.readAccounts() }
    if (opened) LookForLogin(r) { if (claude) recheck() else hub.quietCommand(mcpStatusCmd()) }
    val there = {
        busy = true
        hub.loginMcp(r.name, r.live) { ok ->
            busy = false
            opened = opened || ok
        }
    }
    val other = mcpTookOther(r, rows, without)
    val label = if (other != null) "Sign in again" else if (opened) "Open it again" else "Sign in"
    ActionRow(hub, r, st.reconnect && !st.showError, label, enabled = !busy) {
        when {
            claude -> {
                without = mcpWithout(r, rows)
                link(CONNECTORS_URL)
                opened = true
            }
            opened -> there()
            else -> asks = true
        }
    }
    HintLine(
        other?.let { "You signed in with ${whoIs(hub, it)}. This one is for ${whoIs(hub, r.account)}." }
            ?: loginHint(claude, opened, emailOf(hub, r.account), mac)
    )
    if (asks) AskThere(mac, there) { asks = false }
}

@Composable
private fun LookForLogin(r: McpRow, look: () -> Unit) = WhileStarted(r.name, r.account) {
    repeat(LOGIN_POLLS) {
        delay(LOGIN_POLL_MS)
        look()
    }
}

@Composable
private fun AskThere(mac: String, onOpen: () -> Unit, onDismiss: () -> Unit) = ConfirmDialog(
    "Are you at $mac?",
    "The sign-in page opens in Chrome there and can only be finished there.",
    "Open it there",
    onOpen,
    onDismiss = onDismiss
)

private fun macName(hub: Hub) = hub.setup.accounts?.mac?.ifEmpty { null } ?: "the Mac"

private fun emailOf(hub: Hub, account: String?) =
    hub.setup.accounts?.accounts?.firstOrNull { it.id == "claude:${account ?: "main"}" }?.email

private fun whoIs(hub: Hub, account: String?) =
    emailOf(hub, account) ?: ACCOUNT_LABEL[account ?: "main"] ?: "another account"

private fun loginHint(claude: Boolean, opened: Boolean, email: String?, mac: String) =
    if (claude) claudeHint(opened, email) else macHint(opened, mac)

private fun claudeHint(opened: Boolean, email: String?): String {
    val who = email?.let { "Use $it there." } ?: "Use the account of this connection there."
    return if (opened) "$who This page goes on when you are done." else "Opens claude.ai on this phone. $who"
}

private fun macHint(opened: Boolean, mac: String) = if (opened) {
    "Finish in Chrome on $mac. This page goes on when you are done."
} else {
    "The sign-in page opens in Chrome on $mac."
}

@Composable
private fun McpDetails(hub: Hub, r: McpRow, st: McpDetailState, calls: Pair<Int, Int>?, canEdit: Boolean) {
    val groups by hub.mcpGroups.collectAsStateWithLifecycle()
    var open by rememberSaveable(r.name) { mutableStateOf(false) }
    val s = r.server
    val (scope, where) = mcpScope(s.scope)
    val facts = listOf(
        "Error" to s.error.takeIf { st.showError },
        "Version" to s.version,
        (if (s.command?.startsWith("http") == true) "URL" else "Command") to s.command,
        "Env" to s.env?.joinToString("  "),
        "From" to (r.source ?: metaLine(scope, where)),
        "In chat" to st.inChat,
        if (r.account != null) {
            "Account" to (ACCOUNT_LABEL[r.account] ?: r.account)
        } else {
            "Group" to mcpGroup(r, groups).replaceFirstChar { it.uppercase() }
        },
        "Edit" to "~/.codex/config.toml, then Reconnect".takeIf { !canEdit && r.connector == null },
        "Used in this chat" to mcpUsage(r, calls)
    )
    MoreRow(if (open) "Hide details" else "Show details", { open = !open }, start = Tokens.listPad)
    if (open) facts.forEach { (name, value) -> if (!value.isNullOrEmpty()) ListRow(name, value) }
}

// web ToolInputs: the whole description, then each input with its type, whether it is required and its description.
@Composable
private fun McpToolSheet(t: McpTool, onUse: (() -> Unit)?, onDismiss: () -> Unit) {
    val props = (t.inputSchema?.get("properties") as? JsonObject).orEmpty()
    val required = (t.inputSchema?.get("required") as? JsonArray)
        ?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull }.orEmpty()
    Sheet(onDismiss, t.title ?: t.name, padded = false, full = false) {
        if (t.description.isNotBlank()) {
            Text(
                t.description,
                Modifier.padding(start = Tokens.listPad, end = Tokens.listPad, bottom = Tokens.sp4),
                style = Type.body,
                color = palette.fgMuted
            )
        }
        if (props.isNotEmpty()) SectionHeader("Inputs")
        props.forEach { (name, p) -> ToolInput(name, p as? JsonObject, name in required) }
        if (onUse != null) {
            ButtonRow(Modifier.padding(top = Tokens.sp8)) {
                Button("Add to chat", {
                    onDismiss()
                    onUse()
                }, Modifier.weight(1f), variant = ButtonVariant.Filled, fill = true)
            }
        }
    }
}

@Composable
private fun ToolInput(name: String, input: JsonObject?, required: Boolean) {
    val words = { key: String -> (input?.get(key) as? JsonPrimitive)?.contentOrNull }
    Column(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
        ) {
            Text(name, style = Mono, color = palette.fg)
            val type = metaLine(words("type"), if (required) "required" else null)
            if (type.isNotEmpty()) Text(type, style = Type.caption, color = palette.fgMuted)
        }
        words("description")?.let { Text(it, style = Type.footnote, color = palette.fgMuted) }
    }
}
