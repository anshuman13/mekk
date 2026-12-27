package no.pradhan.agentview.nativeapp.ops

// web McpDetail: how a Needs login row logs in. claude.ai connectors on claude.ai for their account, a local server
// through its own OAuth page.
enum class McpLogin { ClaudeAi, OAuth }
fun mcpLogin(
    r: McpRow
): McpLogin? = when {
    r.status != "needs-auth" || r.connector != null -> null
    r.server.type == "claudeai" -> McpLogin.ClaudeAi
    else -> McpLogin.OAuth
}

// The accounts in which this connection does not work yet, before you sign in on claude.ai.
fun mcpWithout(r: McpRow, rows: List<McpRow>): Set<String> =
    rows.filter { it.name == r.name && it.account != r.account && it.status == "needs-auth" }
        .mapNotNull { it.account }.toSet()

// The account you signed in with in place of this one: the connection works there since, and here it does not.
fun mcpTookOther(r: McpRow, rows: List<McpRow>, before: Set<String>): String? =
    if (r.status != "needs-auth") {
        null
    } else {
        rows.firstOrNull { it.name == r.name && it.account in before && it.status == "connected" }?.account
    }

// web McpDetail: Add to chat needs the server loaded and connected in this chat; Manage on claude.ai a signed-in
// connector.
fun mcpCanUse(r: McpRow) = r.live && r.status == "connected"
fun mcpCanManage(r: McpRow) = r.server.type == "claudeai" && r.status != "needs-auth"

// The Tools section's empty line and hint (web McpDetail).
fun mcpNoTools(r: McpRow): Pair<String, String?> = when (r.status) {
    "connected" -> "No tools reported" to null
    "needs-auth" -> "No tools yet" to "Connect to load them"
    else -> "No tools yet" to "They load once the server connects"
}

// What the detail page shows for a server, pinned by shared/fixtures/mcp-detail.json.
// toggle is "enable", "disable" or null; read-only mode is applied by the screen.
data class McpDetailState(
    val login: McpLogin?,
    val reconnect: Boolean,
    val toggle: String?,
    val use: Boolean,
    val manage: Boolean,
    val showError: Boolean,
    val inChat: String,
    val noTools: Pair<String, String?>,
)

fun mcpDetailState(r: McpRow, canEdit: Boolean, connectors: Boolean) = McpDetailState(
    login = if (canEdit) mcpLogin(r) else null,
    reconnect = r.live && (r.status == "failed" || r.status == "needs-auth"),
    toggle = if (canEdit && r.live) (if (r.status == "disabled") "enable" else "disable") else null,
    use = mcpCanUse(r),
    manage = connectors && mcpCanManage(r),
    showError = r.server.error != null && r.server.blocked == null &&
        (r.live || r.status != "needs-auth"),
    inChat = if (r.live) "Loaded" else "Not loaded",
    noTools = mcpNoTools(r),
)
