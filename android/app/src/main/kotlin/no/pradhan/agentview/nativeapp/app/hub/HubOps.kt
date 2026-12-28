package no.pradhan.agentview.nativeapp.app.hub

import kotlinx.coroutines.Deferred
import no.pradhan.agentview.nativeapp.app.hub.pulls.pullChat
import no.pradhan.agentview.nativeapp.chat.findings.noFindings
import no.pradhan.agentview.nativeapp.net.ConnectorGroup
import no.pradhan.agentview.nativeapp.net.Finding
import no.pradhan.agentview.nativeapp.net.McpServer
import no.pradhan.agentview.nativeapp.net.ReviewFindings
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.enc
import no.pradhan.agentview.nativeapp.ops.DeployBranch
import no.pradhan.agentview.nativeapp.ops.DeployStatus
import no.pradhan.agentview.nativeapp.ops.DeployVersion
import no.pradhan.agentview.nativeapp.ops.UsageReport
import no.pradhan.agentview.nativeapp.ops.connectorToggleBody
import no.pradhan.agentview.nativeapp.ops.connectorToggled
import no.pradhan.agentview.nativeapp.ops.deployBody
import no.pradhan.agentview.nativeapp.ops.fixMainBody
import no.pradhan.agentview.nativeapp.ops.mcpAuthUrl
import no.pradhan.agentview.nativeapp.ops.mcpGroupBody
import no.pradhan.agentview.nativeapp.ops.mcpStatusCmd
import no.pradhan.agentview.nativeapp.ops.openConnectorsBody
import no.pradhan.agentview.nativeapp.ops.parseBranches
import no.pradhan.agentview.nativeapp.ops.parseConnectorGroups
import no.pradhan.agentview.nativeapp.ops.parseDeploy
import no.pradhan.agentview.nativeapp.ops.parseDeployVersion
import no.pradhan.agentview.nativeapp.ops.parseMcp
import no.pradhan.agentview.nativeapp.ops.parseUsage
import no.pradhan.agentview.nativeapp.ops.pulls.PullChat
import no.pradhan.agentview.nativeapp.ops.pulls.PullRequest
import no.pradhan.agentview.nativeapp.ops.rollbackBody
import no.pradhan.agentview.nativeapp.ui.loadErrorText
import no.pradhan.agentview.nativeapp.workspace.findingBody
import no.pradhan.agentview.nativeapp.workspace.parseFindings

// The last status of Going live, so that the page of a place starts with what the page before it showed.
class DeployKept {
    var chat = ""
    var app = ""
    var status: DeployStatus? = null
}

suspend fun Hub.deployStatus(app: String): DeployStatus = parseDeploy(
    read("/api/deploy/status" + if (app.isNotEmpty()) "?app=${enc(app)}" else "")
)

// What a deploy of `ref` (main when empty) would send, and what to ask first. `seen` is the main the page shows.
suspend fun Hub.deployVersion(app: String, env: String, ref: String, seen: String): DeployVersion = parseDeployVersion(
    read("/api/deploy/version?app=${enc(app)}&env=${enc(env)}&ref=${enc(ref)}&seen=${enc(seen)}")
)

suspend fun Hub.deployBranches(app: String, query: String): List<DeployBranch> = parseBranches(
    read("/api/deploy/branches?app=${enc(app)}&q=${enc(query)}")
)

// Hands over whether it was sent, and why not when the server or the way there says so.
private fun Hub.sendDeploy(path: String, body: String, done: (sent: Boolean, why: String?) -> Unit) {
    var why: String? = null
    writes.run("Could not start the deploy", {
        attempt { api.post(path, body, pageChat, slow = true) }.onFailure {
            why = loadErrorText(it.message.orEmpty()).ifEmpty { "Could not start the deploy" }
        }
    }) { ok -> done(ok && why == null, why) }
}

fun Hub.runDeploy(app: String, env: String, v: DeployVersion, done: (Boolean, String?) -> Unit) =
    sendDeploy("/api/deploy/run", deployBody(app, env, v), done)

fun Hub.rollbackDeploy(app: String, env: String, sha: String, done: (Boolean, String?) -> Unit) =
    sendDeploy("/api/deploy/rollback", rollbackBody(app, env, sha), done)

// A folder of its own at main's newest commit, and what to ask there about its failed checks.
fun Hub.fixMain(app: String, done: (PullChat?) -> Unit) =
    pullChat("/api/deploy/fix", fixMainBody(app), "The session could not be started", done)

suspend fun Hub.reviewFindings(target: String): ReviewFindings? = parseFindings(
    read("/api/findings?target=${enc(target)}")
)

// The last review a chat did, as it is now.
suspend fun Hub.readChatFindings(chat: String) {
    val last = parseFindings(api.get("/api/findings/chat", chat))
    if (last == null) chatFindings.value -= chat else setFindings(last.repo, last.target, last)
}

private fun Hub.answerFinding(
    chat: String,
    review: ReviewFindings,
    f: Finding?,
    action: String,
    failure: String,
    done: (Boolean) -> Unit
) = writes.run(failure, {
    val now = parseFindings(api.post("/api/findings/$action", findingBody(review.target, f), chat))
    if (now != null) setFindings(review.repo, review.target, now)
}, done)

// Leaves a finding as it is, with Undo, which works from any page: it goes to the chat the finding was left in. One
// that is `kept` is a comment of your review now, so it only does not wait any more.
fun Hub.leaveFinding(
    chat: String,
    review: ReviewFindings,
    f: Finding,
    kept: Boolean = false,
    onBack: () -> Unit = {
    },
    done: (Boolean) -> Unit = {
    }
) = answerFinding(chat, review, f, "dismiss", "The finding could not be left") { ok ->
    if (ok && !kept) {
        notify(if (review.findings.size == 1) noFindings(1) else "Left as it is") {
            answerFinding(chat, review, f, "restore", "The finding could not be brought back") { if (it) onBack() }
        }
    }
    done(ok)
}

// Tells the chat to fix a finding, or all that wait.
fun Hub.fixFinding(chat: String, review: ReviewFindings, f: Finding?, done: (Boolean) -> Unit) =
    answerFinding(chat, review, f, "fix", "The chat could not be told to fix it", done)

// One PR list per folder, shared by the chat's PR strip and the Sessions rows (web usePullRequests); fresh replaces it.
class PullCache {
    var cwd: String? = null
    var at = 0L
    var list: Deferred<Result<List<PullRequest>>>? = null
}

suspend fun Hub.usage(days: Int = 30): UsageReport = parseUsage(read("/api/usage?days=$days"))

suspend fun Hub.mcpConnectors(refresh: Boolean): List<ConnectorGroup> = parseConnectorGroups(
    read("/api/mcp/connectors" + if (refresh) "?refresh=1" else "")
)

fun Hub.setMcpConnector(id: String, enabled: Boolean, done: (Boolean) -> Unit) =
    write(
        "/api/mcp/connectors",
        connectorToggleBody(id, enabled),
        "Could not change the connector",
        ::connectorToggled
    ) {
        if (it == false) notify("This connector cannot be turned on or off here")
        done(it == true)
    }

suspend fun Hub.mcpProbe(refresh: Boolean): List<McpServer> = parseMcp(
    read("/api/mcp/probe" + if (refresh) "?refresh=1" else "")
)

// Both open the login page in a browser on the Mac, where the accounts are signed in.
fun Hub.openConnectors(account: String?, done: (Boolean) -> Unit) =
    writes.run("Could not open claude.ai", { api.post("/api/open", openConnectorsBody(account), pageChat) }, done)

fun Hub.loginMcp(name: String, live: Boolean, done: (Boolean) -> Unit) {
    var opened = false
    writes.run("Could not start the login", {
        if (!live) attempt { api.post("/api/mcp/add?name=${enc(name)}", "", pageChat) }
        opened = mcpAuthUrl(api.post("/api/mcp/login?name=${enc(name)}", "", pageChat)) != null
        if (!opened) quietCommand(mcpStatusCmd())
    }) { ok -> done(ok && opened) }
}

fun Hub.saveMcpGroup(service: String, group: String, done: (Boolean) -> Unit) =
    write("/api/mcp/groups", mcpGroupBody(service, group), "Could not save the group", done)
